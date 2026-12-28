mod common;
use common::*;

#[test]
fn accounts_and_windows() {
    let s = temp();
    assert!(s.pool().unwrap().is_empty());
    assert_eq!(s.account(LOGIN).unwrap().unwrap().label, "saved-login");
    s.put_account(2, "a@b", "2026-11-22").unwrap();
    s.record_windows(2, &win(40.0), "opus").unwrap();
    s.record_windows(2, &Wins::new(), "opus").unwrap();
    s.record_windows(77, &win(1.0), "opus").unwrap(); // unknown slot: ignored
    let a = s.account(2).unwrap().unwrap();
    assert_eq!((a.label.as_str(), a.minted.as_str(), a.off), ("a@b", "2026-11-22", false));
    assert_eq!(a.wins["seven_day"].util, Some(40.0));
    assert!(a.asof.is_some());
    assert!(s.set_off(2, true).unwrap() && !s.set_off(9, true).unwrap() && !s.set_off(LOGIN, true).unwrap());
    assert!(s.account(2).unwrap().unwrap().off);
    s.put_account(2, "c@d", "2026-11-23").unwrap(); // a re-mint resets the windows
    assert!(s.account(2).unwrap().unwrap().wins.is_empty());
    assert!(s.del_account(2).unwrap() && !s.del_account(2).unwrap() && !s.del_account(LOGIN).unwrap());
    assert!(s.account(5).unwrap().is_none());
}

#[test]
fn another_label_for_an_account_changes_its_label_and_nothing_else() {
    let s = temp();
    s.put_account(2, "a.a@b", "2026-11-22").unwrap();
    s.put_account(3, "c@d", "2026-11-23").unwrap();
    s.record_windows(2, &win(40.0), "opus").unwrap();
    assert!(s.set_off(2, true).unwrap());
    let before = s.account(2).unwrap().unwrap();
    assert!(s.set_label(2, "a@b").unwrap());
    let a = s.account(2).unwrap().unwrap();
    assert_eq!(a.label, "a@b");
    // the day it was signed in, what is known of its usage and when that was learned, and that it is off
    assert_eq!((a.minted.as_str(), a.off, a.wins["seven_day"].util, a.asof), ("2026-11-22", true, Some(40.0), before.asof));
    assert!(before.asof.is_some());
    // the account beside it is not touched
    assert_eq!(s.account(3).unwrap().unwrap().label, "c@d");
    // a slot without an account has no label to change, and none is made for it; the saved login keeps its name
    assert!(!s.set_label(9, "e@f").unwrap() && !s.set_label(LOGIN, "e@f").unwrap());
    assert!(s.account(9).unwrap().is_none());
    assert_eq!(s.account(LOGIN).unwrap().unwrap().label, "saved-login");
    assert_eq!(s.pool().unwrap().len(), 2);
}

/// the lowest slot that holds no account
fn lowest(taken: &[i64]) -> anyhow::Result<i64> {
    Ok((0..).find(|n| !taken.contains(n)).unwrap())
}

#[test]
fn an_account_that_is_added_takes_the_slot_that_is_picked_for_it() {
    let s = temp();
    s.put_account(0, "a@b", "").unwrap();
    let stored = std::cell::RefCell::new(vec![]);
    let slot = s.add_account("sub", "c@d", "2026-12-05", &lowest, &|n| {
        stored.borrow_mut().push(n);
        Ok(())
    });
    assert_eq!((slot.unwrap(), stored.into_inner()), (1, vec![1]));
    let a = s.account(1).unwrap().unwrap();
    assert_eq!((a.label.as_str(), a.minted.as_str()), ("c@d", "2026-12-05"));
    // through another handle on the same data home, the next one finds that slot taken
    let other = Store::open(&s.kh).unwrap();
    assert_eq!(other.add_account("sub", "e@f", "", &lowest, &|_| Ok(())).unwrap(), 2);
}

#[test]
fn an_account_that_cannot_be_added_is_not_left_behind_and_none_is_written_over() {
    let s = temp();
    s.put_account(0, "a@b", "2026-11-22").unwrap();
    let slots = |s: &Store| s.pool().unwrap().iter().map(|a| a.slot).collect::<Vec<_>>();
    // no slot for it
    assert!(s.add_account("sub", "c@d", "", &|_| anyhow::bail!("none is free"), &|_| Ok(())).is_err());
    // its token cannot be stored: the account that was written for it is taken back
    let e = s.add_account("sub", "c@d", "", &lowest, &|n| anyhow::bail!("slot {n} did not read back")).unwrap_err();
    assert_eq!((e.to_string().as_str(), slots(&s)), ("slot 1 did not read back", vec![0]));
    // a slot that holds an account is not one to add into, and its token is not asked for
    let e = s.add_account("sub", "c@d", "", &|_| Ok(0), &|_| panic!("the token of an account that is not added")).unwrap_err();
    assert_eq!(e.to_string(), "slot 0 holds an account");
    let a = s.account(0).unwrap().unwrap();
    assert_eq!((a.label.as_str(), a.minted.as_str(), slots(&s)), ("a@b", "2026-11-22", vec![0]));
    // and the store is written to again afterwards
    assert_eq!(s.add_account("sub", "c@d", "", &lowest, &|_| Ok(())).unwrap(), 1);
}

#[test]
fn of_two_accounts_that_are_added_at_once_the_second_waits_and_takes_another_slot() {
    let s = temp();
    let (kh, kh2) = (s.kh.clone(), s.kh.clone());
    let (in_store, is_in_store) = std::sync::mpsc::channel();
    let (go_on, may_go_on) = std::sync::mpsc::channel::<()>();
    // the first is held while its token is stored
    let first = std::thread::spawn(move || {
        Store::open(&kh).unwrap().add_account("sub", "a@b", "", &lowest, &|_| {
            in_store.send(()).unwrap();
            may_go_on.recv().unwrap();
            Ok(())
        })
    });
    is_in_store.recv().unwrap();
    let (done, is_done) = std::sync::mpsc::channel();
    let second = std::thread::spawn(move || {
        let slot = Store::open(&kh2).unwrap().add_account("sub", "c@d", "", &lowest, &|_| Ok(()));
        done.send(()).unwrap();
        slot
    });
    // the second has not been given a slot while the first is not through
    assert!(is_done.recv_timeout(std::time::Duration::from_millis(300)).is_err());
    assert!(s.pool().unwrap().is_empty());
    go_on.send(()).unwrap();
    assert_eq!((first.join().unwrap().unwrap(), second.join().unwrap().unwrap()), (0, 1));
}

/// With no account in the pool that is on, an agent goes to the login that Claude Code has saved, whatever is on
/// record for it; unless whoever asks leaves it out, as a task does whose attempt was just refused there.
#[test]
fn with_no_account_on_the_saved_login_is_the_choice_unless_it_is_left_out() {
    let s = temp();
    let none = HashMap::new();
    assert_eq!((s.pick_slot("opus", &[], 97.0, &none).unwrap(), s.pick_slot("opus", &[LOGIN], 97.0, &none).unwrap()), (Some(LOGIN), None));
    // what is on record for it keeps no agent from it
    let full: Wins = [("five_hour".to_string(), Win { util: Some(100.0), reset: Some(kfk_util::now() + 600.0), status: Some("rejected".into()) })].into_iter().collect();
    s.record_windows(LOGIN, &full, "opus").unwrap();
    assert_eq!(s.pick_slot("opus", &[], 97.0, &none).unwrap(), Some(LOGIN));
    // with an account in the pool it is no choice; with that account turned off, it is again
    s.put_account(0, "a@b", "").unwrap();
    assert_eq!((s.pick_slot("opus", &[], 97.0, &none).unwrap(), s.pick_slot("opus", &[0], 97.0, &none).unwrap()), (Some(0), None));
    s.set_off(0, true).unwrap();
    assert_eq!((s.pick_slot("opus", &[0], 97.0, &none).unwrap(), s.pick_slot("opus", &[LOGIN], 97.0, &none).unwrap()), (Some(LOGIN), None));
}

/// Where the last attempt of a task was refused for a limit, of its attempts after a run.
#[test]
fn where_a_task_was_refused_for_a_limit_after_a_run() {
    let s = temp();
    let id = s.add_task(&t("x", None)).unwrap();
    let other = s.add_task(&t("y", None)).unwrap();
    s.c.execute_batch(&format!(
        "insert into runs(task,attempt,slot,model,effort,status,started,ended,note) values
           ({id},1,3,'m','e','limit',0,100,'first'), ({id},1,3,'m','e','limit',0,200,'second'), ({id},1,4,'m','e','limit',0,50,'old'),
           ({id},1,5,'m','e','fail',0,200,'failed'), ({id},1,6,'m','e','running',0,null,null), ({id},1,8,'m','e','limit',0,300,null),
           ({other},1,7,'m','e','limit',0,200,'another')"
    ))
    .unwrap();
    // (the runs have the ids 1 to 7, in the order they are written above)
    let of = |tid: i64, after: i64| s.limited_after(tid, after).unwrap();
    let run = |slot: i64, ended: f64, note: &str, judged: bool| (slot, ended, note.to_string(), judged);
    // (the attempt on slot 5 was judged after the refusals on the slots 3 and 4, and before the one on slot 8)
    assert_eq!(of(id, 0), [run(4, 50.0, "old", true), run(3, 200.0, "second", true), run(8, 300.0, "", false)]);
    // After a run, whenever the others ended: the attempt on slot 4 ended before every other and began after the
    // first, and counts; the first on slot 3 does not, so the second is that slot's, as it was.
    assert_eq!(of(id, 1), [run(4, 50.0, "old", true), run(3, 200.0, "second", true), run(8, 300.0, "", false)]);
    assert_eq!(of(id, 2), [run(4, 50.0, "old", true), run(8, 300.0, "", false)]);
    assert_eq!(of(id, 3), [run(8, 300.0, "", false)]);
    assert_eq!((of(id, 6), of(other, 0), of(other, 7)), (vec![], vec![run(7, 200.0, "another", false)], vec![]));
    // the run that was begun last, of any task
    assert_eq!(s.last_run().unwrap(), 7);
    assert_eq!(temp().last_run().unwrap(), 0);
    // A slot that has served an attempt of the task since is not among them: the refusal is not the last thing
    // that happened there. And a later refusal on a slot is that slot's, whenever it ended.
    s.c.execute_batch(&format!("insert into runs(task,attempt,slot,model,effort,status,started,ended,note) values ({id},2,3,'m','e','fail',0,400,'served'), ({id},2,4,'m','e','limit',0,20,'again')")).unwrap();
    assert_eq!(of(id, 0), [run(4, 20.0, "again", false), run(8, 300.0, "", true)]);
    assert_eq!(of(id, 2), [run(4, 20.0, "again", false), run(8, 300.0, "", true)]);
    // (what another task's attempts came to judges nothing here)
    assert_eq!(of(other, 0), [run(7, 200.0, "another", false)]);
    // Only an attempt that failed its check was judged: not one that was lost, paused, or could not begin.
    s.c.execute_batch(&format!("insert into runs(task,attempt,slot,model,effort,status,started,ended) values ({id},3,5,'m','e','lost',0,500), ({id},3,5,'m','e','paused',0,500), ({id},3,5,'m','e','error',0,500)")).unwrap();
    assert_eq!(of(id, 0), [run(4, 20.0, "again", false), run(8, 300.0, "", true)]);
}

#[test]
fn pick_counts_live_load() {
    let s = temp();
    let none = HashMap::new();
    assert_eq!(s.pick_slot("opus", &[], 97.0, &none).unwrap(), Some(LOGIN));
    s.put_account(0, "a@b", "").unwrap();
    s.put_account(1, "c@d", "").unwrap();
    s.record_windows(0, &win(10.0), "opus").unwrap();
    s.record_windows(1, &win(12.0), "opus").unwrap();
    assert_eq!(s.pick_slot("opus", &[], 97.0, &none).unwrap(), Some(0));
    s.put_seat("cos", "cos", "fable", "high").unwrap();
    s.seat_slot("cos", 0).unwrap();
    s.seat_started("cos", "sid", 1).unwrap();
    assert_eq!(s.pick_slot("opus", &[], 97.0, &none).unwrap(), Some(1));
    let id = s.add_task(&t("x", None)).unwrap();
    assert!(s.claim(id, me()).unwrap());
    assert_eq!(s.begin_run(id, me(), 1, "opus", "high", &[]).unwrap(), Gate::Started { run: 1, slot: 1 });
    let next = s.add_task(&t("y", None)).unwrap(); // (one attempt at a time on a task: the second is another task's)
    assert!(s.claim(next, me()).unwrap());
    assert_eq!(s.begin_run(next, me(), 1, "opus", "high", &[]).unwrap(), Gate::Started { run: 2, slot: 0 });
    let spread: HashMap<i64, f64> = [(1, 100.0)].into_iter().collect();
    assert_eq!(s.pick_slot("opus", &[], 97.0, &spread).unwrap(), Some(0));
}

/// An account on an API key is off, whatever its column says: that keeps it out of every choice. What an earlier kfk
/// writes to its row, which knows no kinds, leaves it one. No sign-in goes into its slot.
#[test]
fn an_account_on_an_api_key_is_off_and_no_choice_and_its_slot_takes_no_sign_in() {
    let s = temp();
    s.put_account(0, "a@b", "").unwrap();
    s.put_account(1, "the key", "2026-12-28").unwrap();
    let is = |slot: i64| s.account(slot).unwrap().map(|a| (a.kind.clone(), a.is_key(), a.off)).unwrap();
    assert_eq!((is(0), is(1)), (("sub".into(), false, false), ("sub".into(), false, false)));
    s.del_account(1).unwrap();
    assert_eq!(s.add_account("key", "the key", "2026-12-28", &lowest, &|_| Ok(())).unwrap(), 1);
    assert_eq!(s.c.query_row("select off from accounts where slot=1", [], |r| r.get::<_, i64>(0)).unwrap(), 1);
    assert_eq!((is(1), s.pool().unwrap()[1].off), (("key".into(), true, true), true));
    // turned on by its column, it is off all the same; it is not chosen beside a full account, and with that one off
    // nothing is on
    s.c.execute("update accounts set off=0 where slot=1", []).unwrap();
    s.record_windows(0, &win(99.0), "opus").unwrap();
    let pick = || s.pick_slot("opus", &[], 97.0, &HashMap::new()).unwrap();
    assert_eq!((is(1).2, pick()), (true, None));
    s.set_off(0, true).unwrap();
    assert_eq!(pick(), Some(LOGIN));
    assert_eq!(s.put_account(1, "c@d", "").unwrap_err().to_string(), "slot 1 holds an API key, and a slot does not change its kind");
    assert_eq!(s.put_key(0, "a key", "").unwrap_err().to_string(), "slot 0 holds an account that was signed in, and a slot does not change its kind");
    // another key in its place: off by its column too, where a kfk from before the kinds had changed that
    s.put_key(1, "the other key", "2026-12-29").unwrap();
    assert_eq!(s.c.query_row("select off from accounts where slot=1", [], |r| r.get::<_, i64>(0)).unwrap(), 1);
    assert_eq!((is(1), s.account(1).unwrap().unwrap().label.as_str(), is(0).0.as_str()), (("key".into(), true, true), "the other key", "sub"));
    // (the statement of v0.0.44)
    s.c.execute("insert into accounts(slot,label,minted) values(1,'c@d','') on conflict(slot) do update set label=excluded.label, minted=excluded.minted, windows='{}', probed='{}'", []).unwrap();
    assert_eq!(is(1), ("key".into(), true, true));
    // a row without a kind is a subscription's
    s.c.execute("update accounts set kind=null, off=0 where slot=1", []).unwrap();
    assert_eq!(is(1), ("sub".into(), false, false));
}

/// kfk's own mark on the saved login: nobody tells kfk that it was signed in again, so the newest one counts there, and
/// not the one that ends later, as on an account of the pool
#[test]
fn a_new_mark_on_the_saved_login_takes_the_place_of_the_old_one() {
    let s = temp();
    s.put_account(0, "a@b", "").unwrap();
    let mark = |slot: i64, secs: f64, model: &str| {
        let w = Win { util: Some(100.0), status: Some("rejected".into()), reset: Some(secs) };
        s.record_windows(slot, &[("blocked".to_string(), w)].into_iter().collect(), model).unwrap();
        s.account(slot).unwrap().unwrap().wins["blocked@sonnet"].reset
    };
    assert_eq!((mark(LOGIN, 3600.0, "sonnet"), mark(0, 3600.0, "sonnet")), (Some(3600.0), Some(3600.0)));
    assert_eq!((mark(LOGIN, 900.0, "opus"), mark(0, 900.0, "opus")), (Some(3600.0), Some(3600.0)));
    assert_eq!((mark(LOGIN, 900.0, "sonnet"), mark(0, 900.0, "sonnet")), (Some(900.0), Some(3600.0)));
}
