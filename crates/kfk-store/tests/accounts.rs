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
    let slot = s.add_account("c@d", "2026-12-05", &lowest, &|n| {
        stored.borrow_mut().push(n);
        Ok(())
    });
    assert_eq!((slot.unwrap(), stored.into_inner()), (1, vec![1]));
    let a = s.account(1).unwrap().unwrap();
    assert_eq!((a.label.as_str(), a.minted.as_str()), ("c@d", "2026-12-05"));
    // through another handle on the same data home, the next one finds that slot taken
    let other = Store::open(&s.kh).unwrap();
    assert_eq!(other.add_account("e@f", "", &lowest, &|_| Ok(())).unwrap(), 2);
}

#[test]
fn an_account_that_cannot_be_added_is_not_left_behind_and_none_is_written_over() {
    let s = temp();
    s.put_account(0, "a@b", "2026-11-22").unwrap();
    let slots = |s: &Store| s.pool().unwrap().iter().map(|a| a.slot).collect::<Vec<_>>();
    // no slot for it
    assert!(s.add_account("c@d", "", &|_| anyhow::bail!("none is free"), &|_| Ok(())).is_err());
    // its token cannot be stored: the account that was written for it is taken back
    let e = s.add_account("c@d", "", &lowest, &|n| anyhow::bail!("slot {n} did not read back")).unwrap_err();
    assert_eq!((e.to_string().as_str(), slots(&s)), ("slot 1 did not read back", vec![0]));
    // a slot that holds an account is not one to add into, and its token is not asked for
    let e = s.add_account("c@d", "", &|_| Ok(0), &|_| panic!("the token of an account that is not added")).unwrap_err();
    assert_eq!(e.to_string(), "slot 0 holds an account");
    let a = s.account(0).unwrap().unwrap();
    assert_eq!((a.label.as_str(), a.minted.as_str(), slots(&s)), ("a@b", "2026-11-22", vec![0]));
    // and the store is written to again afterwards
    assert_eq!(s.add_account("c@d", "", &lowest, &|_| Ok(())).unwrap(), 1);
}

#[test]
fn of_two_accounts_that_are_added_at_once_the_second_waits_and_takes_another_slot() {
    let s = temp();
    let (kh, kh2) = (s.kh.clone(), s.kh.clone());
    let (in_store, is_in_store) = std::sync::mpsc::channel();
    let (go_on, may_go_on) = std::sync::mpsc::channel::<()>();
    // the first is held while its token is stored
    let first = std::thread::spawn(move || {
        Store::open(&kh).unwrap().add_account("a@b", "", &lowest, &|_| {
            in_store.send(()).unwrap();
            may_go_on.recv().unwrap();
            Ok(())
        })
    });
    is_in_store.recv().unwrap();
    let (done, is_done) = std::sync::mpsc::channel();
    let second = std::thread::spawn(move || {
        let slot = Store::open(&kh2).unwrap().add_account("c@d", "", &lowest, &|_| Ok(()));
        done.send(()).unwrap();
        slot
    });
    // the second has not been given a slot while the first is not through
    assert!(is_done.recv_timeout(std::time::Duration::from_millis(300)).is_err());
    assert!(s.pool().unwrap().is_empty());
    go_on.send(()).unwrap();
    assert_eq!((first.join().unwrap().unwrap(), second.join().unwrap().unwrap()), (0, 1));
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
