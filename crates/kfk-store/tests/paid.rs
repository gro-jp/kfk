mod common;
use common::*;
use kfk_store::{Allowed, Paid, Run, Stand, Store};

/// A store with a subscription in slot 0, an API key in slot 1, and a task.
fn with_a_key() -> (Store, i64) {
    let s = temp();
    s.put_account(0, "a@b", "").unwrap();
    s.put_key(1, "the key", "").unwrap();
    let id = s.add_task(&t("x", None)).unwrap();
    (s, id)
}

/// an attempt as the store keeps it: on a slot, how it stands, what it cost, its input tokens, and what it had at work
fn ran(s: &Store, task: i64, slot: i64, status: &str, cost: f64, tokens: i64, work: Option<&str>) -> Run {
    s.c.execute("insert into runs(task,attempt,slot,model,effort,status,started,cost,in_tok,work) values(?1,1,?2,'m','e',?3,1,?4,?5,?6)", rusqlite::params![task, slot, status, cost, tokens, work]).unwrap();
    s.run(s.c.last_insert_rowid()).unwrap()
}

fn paid(s: &Store) -> Option<Paid> {
    s.account(1).unwrap().unwrap().paid
}

/// how the yes to the key in slot 1 stands
fn stand(s: &Store) -> Stand {
    s.stand(&s.account(1).unwrap().unwrap()).unwrap()
}
fn spent(s: &Store) -> f64 {
    stand(s).spent
}

/// A yes is for one key, up to an amount, and what is spent counts from the run it was given at.
#[test]
fn a_yes_is_for_one_key_up_to_an_amount_and_counts_from_the_run_it_was_given_at() {
    let (s, id) = with_a_key();
    let before = ran(&s, id, 1, "pass", 9.0, 0, None);
    assert_eq!((paid(&s), spent(&s)), (None, 0.0));
    assert!(s.pay(1, 20.0, "https://api.anthropic.com").unwrap());
    assert_eq!(paid(&s), Some(Paid { after: before.id, usd: 20.0, to: "https://api.anthropic.com".into() }));
    ran(&s, id, 1, "pass", 1.5, 0, None);
    ran(&s, id, 0, "pass", 4.0, 0, None);
    assert_eq!(spent(&s), 1.5);
    // given again, the amount begins anew
    assert!(s.pay(1, 5.0, "https://gate.example.com").unwrap());
    assert_eq!((paid(&s).map(|p| (p.usd, p.to)), spent(&s)), (Some((5.0, "https://gate.example.com".to_string())), 0.0));
    // taken back by its owner; a subscription, a slot without an account and the saved login take none
    assert!(s.set_off(1, true).unwrap());
    assert_eq!((paid(&s), spent(&s), s.account(1).unwrap().unwrap().unpaid.as_str()), (None, 0.0, ""));
    for slot in [0, 5, kfk_usage::LOGIN] {
        assert!(!s.pay(slot, 5.0, "https://api.anthropic.com").unwrap() && !s.unpay(slot).unwrap(), "{slot}");
    }
    assert_eq!(s.account(0).unwrap().unwrap().paid, None);
    for usd in [0.0, 0.009, -1.0, f64::NAN, f64::INFINITY] {
        assert_eq!(s.pay(1, usd, "https://api.anthropic.com").unwrap_err().to_string(), "an amount in US dollars is needed, of 0.01 at the least");
    }
    for to in ["", "api.anthropic.com", "https://user:secret@gate.example.com", "https://gate.example.com/?token=x", "https://gate.example.com/#x", "https://gate.example.com /x"] {
        assert_eq!(s.pay(1, 5.0, to).unwrap_err().to_string(), "the address that a key is sent to is http(s)://<host>, with no user, password or query in it", "{to}");
    }
    assert!(s.pay(1, 5.0, "http://localhost:4000/anthropic").unwrap());
}

/// An account on a key stays off for everything that is not an agent's, with a yes and without: by its row as this kfk
/// reads it, and by the column that an earlier one goes by. It is not turned on as a subscription is.
#[test]
fn an_account_on_a_key_is_off_for_everything_else_with_and_without_a_yes() {
    let (s, _) = with_a_key();
    let off = || (s.account(1).unwrap().unwrap().off, s.c.query_row("select off from accounts where slot=1", [], |r| r.get::<_, i64>(0)).unwrap());
    let choice = || s.pick_slot("opus", &[0], 97.0, &Default::default()).unwrap();
    assert_eq!((off(), choice()), ((true, 1), None));
    s.pay(1, 20.0, "https://api.anthropic.com").unwrap();
    assert_eq!((off(), choice()), ((true, 1), None));
    assert_eq!(s.set_off(1, false).unwrap_err().to_string(), "slot 1 holds an API key, which is turned on with the amount that it may cost");
    assert!(paid(&s).is_some());
    s.unpay(1).unwrap();
    assert_eq!((off(), choice()), ((true, 1), None));
}

/// kfk takes a yes back at an attempt that found the key unfit, and keeps why. An attempt that began before its owner
/// gave the yes, or gave it again, takes nothing back.
#[test]
fn an_attempt_from_before_the_yes_cannot_take_it_back() {
    let (s, id) = with_a_key();
    let old = ran(&s, id, 1, "limit", 0.0, 0, None);
    assert!(!s.stop_paying(&old, "no yes was given").unwrap());
    s.pay(1, 20.0, "https://api.anthropic.com").unwrap();
    assert!(!s.stop_paying(&old, "it was refused").unwrap() && paid(&s).is_some());
    let now = ran(&s, id, 1, "running", 0.0, 0, None);
    assert!(s.stop_paying(&now, "it was refused").unwrap());
    assert_eq!((paid(&s), s.account(1).unwrap().unwrap().unpaid.as_str()), (None, "it was refused"));
    // said once, on the task whose attempt found it
    assert!(!s.stop_paying(&now, "it was refused again").unwrap());
    let said: Vec<String> = s.events(Some(id), &["off"], 9).unwrap().into_iter().map(|e| e.3).collect();
    assert_eq!(said, ["slot 1, an API key, by kfk: it was refused"]);
    // a yes that is given again takes the reason with it, and so does its owner's no
    s.pay(1, 20.0, "https://api.anthropic.com").unwrap();
    assert_eq!(s.account(1).unwrap().unwrap().unpaid, "");
    let next = ran(&s, id, 1, "running", 0.0, 0, None);
    s.stop_paying(&next, "no credit").unwrap();
    s.unpay(1).unwrap();
    assert_eq!(s.account(1).unwrap().unwrap().unpaid, "");
}

/// The yes was for the key that was there, and not for the next one in its slot.
#[test]
fn another_key_in_the_slot_starts_without_a_yes() {
    let (s, id) = with_a_key();
    s.pay(1, 20.0, "https://api.anthropic.com").unwrap();
    s.put_key(1, "the next key", "").unwrap();
    assert_eq!(paid(&s), None);
    s.pay(1, 20.0, "https://api.anthropic.com").unwrap();
    s.stop_paying(&ran(&s, id, 1, "running", 0.0, 0, None), "it was refused").unwrap();
    s.put_key(1, "the one after", "").unwrap();
    assert_eq!(s.account(1).unwrap().unwrap().unpaid, "");
    s.pay(1, 20.0, "https://api.anthropic.com").unwrap();
    s.del_account(1).unwrap();
    s.put_key(1, "a new account", "").unwrap();
    assert_eq!(paid(&s), None);
    // (columns that are filled for a subscription, which kfk does not do, are no yes)
    s.c.execute("update accounts set paid_after=0, paid_usd=5, paid_to='x' where slot=0", []).unwrap();
    assert_eq!(s.account(0).unwrap().unwrap().paid, None);
}

/// What a yes has cost: what Claude Code gave as the cost of an attempt; else its tokens, at the price of the dearest
/// model; and a dollar for one that was cut off before it said anything. An attempt that was refused, or that started no
/// agent, cost nothing. For one whose cost nobody knows yet as much is set aside as it may cost: one at work, and one that
/// was stopped a moment ago, as what it used is read once its agent has gone.
#[test]
fn what_a_yes_has_cost_and_what_is_set_aside_for_what_is_not_known_yet() {
    let (s, id) = with_a_key();
    s.set_cfg("key_run_usd", "7").unwrap();
    s.pay(1, 90.0, "https://api.anthropic.com").unwrap();
    let (long_ago, just_now) = (Some(kfk_util::now() - 100.0), Some(kfk_util::now() - 5.0));
    for (status, cost, tokens, work, ended, counts, aside) in [
        ("pass", 0.25, 1000, Some("7:7"), just_now, 0.25, 0.0),
        ("fail", 0.0, 250_000, Some("7:7"), just_now, 2.5, 0.0),
        ("lost", 0.0, 250_000, Some("7:7"), long_ago, 2.5, 0.0),
        ("paused", 0.0, 250_000, Some("7:7"), just_now, 2.5, 0.0),
        ("error", 0.0, 250_000, Some("7:7"), long_ago, 2.5, 0.0),
        ("limit", 0.0, 250_000, Some("7:7"), just_now, 2.5, 0.0),
        ("running", 0.0, 0, None, None, 0.0, 7.0),
        ("running", 0.0, 0, Some("7:7"), None, 0.0, 7.0),
        ("running", 0.5, 0, Some("7:7"), None, 0.5, 0.0),
        ("paused", 0.0, 0, Some("7:7"), just_now, 0.0, 7.0),
        ("lost", 0.0, 0, Some("7:7"), long_ago, 1.0, 0.0),
        ("paused", 0.0, 0, Some("7:7"), long_ago, 1.0, 0.0),
        ("error", 0.0, 0, Some("7:7"), None, 1.0, 0.0),
        ("lost", 0.5, 0, Some("7:7"), just_now, 0.5, 0.0),
        ("error", 0.0, 0, None, just_now, 0.0, 0.0),
        ("lost", 0.0, 0, None, just_now, 0.0, 0.0),
        ("fail", 0.0, 0, Some("7:7"), long_ago, 1.0, 0.0),
        ("limit", 0.0, 0, Some("7:7"), just_now, 0.0, 0.0),
    ] {
        let had = stand(&s);
        let run = ran(&s, id, 1, status, cost, tokens, work);
        s.c.execute("update runs set ended=?1 where id=?2", rusqlite::params![ended, run.id]).unwrap();
        let has = stand(&s);
        assert!((has.spent - had.spent - counts).abs() < 1e-9, "{status} {cost} {tokens} {work:?}: {}", has.spent - had.spent);
        assert_eq!((has.aside - had.aside, has.at_work - had.at_work), (aside, (aside / 7.0) as usize), "{status} {cost} {tokens} {work:?}");
    }
    // (a yes that is not there has nothing)
    assert_eq!(s.stand(&s.account(0).unwrap().unwrap()).unwrap(), Stand { spent: 0.0, at_work: 0, aside: 0.0, used_up: false });
}

const API: &str = "https://api.anthropic.com";
/// where an attempt of a new task goes as things are: its slot, or the word for why it is not begun
fn goes(s: &Store, exclude: &[i64]) -> Result<i64, &'static str> {
    let id = s.add_task(&t("another", None)).unwrap();
    s.claim(id, me()).unwrap();
    match s.begin_run(id, me(), 1, "sonnet", "medium", exclude).unwrap() {
        Gate::Started { slot, .. } => Ok(slot),
        Gate::Spoken(slot) => Err(["", "spoken for", "the second is spoken for"][slot as usize]),
        Gate::NoAccount => Err("no account"),
        _ => panic!("the task is its runner's, and is not held"),
    }
}
/// every attempt at work has ended, and cost this much
fn all_end(s: &Store, cost: f64) {
    s.c.execute("update runs set status='pass', ended=1, cost=?1 where status='running'", [cost]).unwrap();
}

/// A key takes work only where no subscription has room: one that is nearly full goes first, and once one has room again
/// the work goes back to it. A key without a yes takes none at all.
#[test]
fn a_key_takes_work_only_where_no_subscription_has_room() {
    let (s, _) = with_a_key();
    s.set_cfg("agent_max_util", "95").unwrap();
    s.set_cfg("key_run_usd", "1").unwrap();
    s.record_windows(0, &win(96.0), "sonnet").unwrap();
    assert_eq!(goes(&s, &[]), Err("no account"));
    s.pay(1, 20.0, API).unwrap();
    assert_eq!(goes(&s, &[]), Ok(1));
    s.record_windows(0, &win(94.0), "sonnet").unwrap();
    assert_eq!(goes(&s, &[]), Ok(0));
    // (one that refused this task's last attempt has no room for it either)
    assert_eq!((goes(&s, &[0]), goes(&s, &[0, 1])), (Ok(1), Err("no account")));
    // a mark on the key keeps it out as it does any account, for the models it is for
    let mark = [("blocked".to_string(), Win { util: Some(100.0), status: Some("rejected".into()), reset: Some(kfk_util::now() + 600.0) })].into_iter().collect();
    s.record_windows(1, &mark, "opus").unwrap();
    assert_eq!(goes(&s, &[0]), Ok(1));
    s.record_windows(1, &mark, "sonnet").unwrap();
    assert_eq!(goes(&s, &[0]), Err("no account"));
    assert!(paid(&s).is_some());
}

/// With no subscription on, the login that Claude Code has saved goes first, as it does without a key; the key follows
/// where that login refused the task.
#[test]
fn with_no_subscription_on_the_saved_login_goes_before_the_key() {
    let (s, _) = with_a_key();
    s.set_off(0, true).unwrap();
    s.pay(1, 20.0, API).unwrap();
    assert_eq!((goes(&s, &[]), goes(&s, &[LOGIN])), (Ok(LOGIN), Ok(1)));
    let agents: Vec<i64> = for_agents(s.pool().unwrap()).iter().map(|a| a.slot).collect();
    assert_eq!(agents, [1]);
    s.set_off(0, false).unwrap();
    s.unpay(1).unwrap();
    assert_eq!(for_agents(s.pool().unwrap()).iter().map(|a| a.slot).collect::<Vec<_>>(), [0]);
}

/// For each attempt at work as much of the amount is set aside as it was given to spend, and it is ended there: so what is
/// at work together does not come to more than the amount. The next waits, as what is at work may cost less. The last of
/// the amount, where it is less than an attempt is given otherwise, goes to one that is alone at work. Once the amount is
/// used, the yes is over, and says why.
#[test]
fn an_amount_bounds_what_begins_at_once_and_ends_the_yes_once_it_is_used() {
    let (s, _) = with_a_key();
    s.set_off(0, true).unwrap();
    s.set_cfg("key_run_usd", "2").unwrap();
    s.pay(1, 5.0, API).unwrap();
    assert_eq!(format!("{:.2}", spent(&s)), "0.00", "nothing yet, and no minus before it");
    let next = || goes(&s, &[LOGIN]);
    let allowed = || s.allowed(&s.run(s.last_run().unwrap()).unwrap());
    assert_eq!((next(), allowed()), (Ok(1), Allowed { usd: 2.0, rest: false }));
    assert_eq!((next(), allowed()), (Ok(1), Allowed { usd: 2.0, rest: false }));
    assert_eq!((next(), stand(&s), paid(&s).is_some()), (Err("spoken for"), Stand { spent: 0.0, at_work: 2, aside: 4.0, used_up: false }, true), "1 is left, and the two may leave more");
    all_end(&s, 0.5);
    assert_eq!((next(), next(), next()), (Ok(1), Ok(1), Err("spoken for")), "1 is spent, and 4 set aside");
    all_end(&s, 1.25);
    assert_eq!((next(), allowed(), stand(&s).aside), (Ok(1), Allowed { usd: 1.5, rest: true }, 1.5), "the last of it");
    assert_eq!(next(), Err("spoken for"));
    all_end(&s, 1.5);
    assert_eq!((next(), paid(&s)), (Err("no account"), None));
    assert_eq!(s.account(1).unwrap().unwrap().unpaid, "the $5 that its owner said yes to are used up");
    let said: Vec<String> = s.events(None, &["off"], 9).unwrap().into_iter().map(|e| e.3).collect();
    assert_eq!(said, ["slot 1, an API key, by kfk: the $5 that its owner said yes to are used up"]);
    // given again, it begins anew; an amount below what one may cost is for one at a time, up to that
    s.pay(1, 0.5, API).unwrap();
    assert_eq!((next(), allowed(), next(), stand(&s).aside), (Ok(1), Allowed { usd: 0.5, rest: true }, Err("spoken for"), 0.5));
    // an attempt on a subscription has no such limit
    s.set_off(0, false).unwrap();
    assert_eq!((goes(&s, &[]), s.run(s.last_run().unwrap()).unwrap().allowed), (Ok(0), None));
}

/// An agent keeps the limit that it was started with. So a lower setting frees nothing of what is at work, and a higher one
/// takes nothing from it: it is for those that begin from then on.
#[test]
fn what_one_may_cost_is_changed_for_the_next_and_not_for_those_at_work() {
    let (s, _) = with_a_key();
    s.set_off(0, true).unwrap();
    s.pay(1, 20.0, API).unwrap();
    let next = || goes(&s, &[LOGIN]);
    assert_eq!((next(), next(), next()), (Ok(1), Ok(1), Err("spoken for")));
    let first = s.run(s.last_run().unwrap()).unwrap();
    s.set_cfg("key_run_usd", "1").unwrap();
    assert_eq!((next(), stand(&s).aside), (Err("spoken for"), 20.0));
    assert_eq!(s.allowed(&first), Allowed { usd: 10.0, rest: false });
    // one ends, and what it did not use is given out by the setting as it is now
    s.c.execute("update runs set status='pass', ended=1, cost=7.5 where id=?1", [first.id]).unwrap();
    assert_eq!((next(), next(), next(), stand(&s).aside), (Ok(1), Ok(1), Err("spoken for"), 12.0));
    s.set_cfg("key_run_usd", "100").unwrap();
    assert_eq!(stand(&s).aside, 12.0);
}

/// The yes ends where an attempt has used up its amount, and not only once another task asks for the key. One that its
/// owner has given anew meanwhile is another yes.
#[test]
fn a_yes_whose_amount_is_used_ends_at_once() {
    let (s, id) = with_a_key();
    assert!(!s.settle(1, id).unwrap() && !s.settle(9, id).unwrap(), "there is none");
    s.pay(1, 5.0, API).unwrap();
    ran(&s, id, 1, "pass", 4.99, 0, None);
    assert!(!s.settle(1, id).unwrap() && paid(&s).is_some());
    assert!(!stand(&s).used_up);
    ran(&s, id, 1, "pass", 0.006, 0, None);
    assert!(stand(&s).used_up, "less than half a cent is nothing to spend, also before that is noticed");
    assert!(s.settle(1, id).unwrap() && paid(&s).is_none() && !stand(&s).used_up);
    s.pay(1, 5.0, API).unwrap();
    assert!(!s.settle(1, id).unwrap() && paid(&s).is_some());
}

/// A subscription that refused the task, where that is over, is gone back to before the task costs money on a key, and
/// also where the key's amount is spoken for: the runner that leaves it alone says so. Without a key nothing changes: then
/// it is its runner that decides when it goes back.
#[test]
fn a_subscription_whose_refusal_is_over_goes_before_a_key() {
    let (s, _) = with_a_key();
    let goes = |rested: &[i64]| {
        let id = s.add_task(&t("another", None)).unwrap();
        s.claim(id, me()).unwrap();
        match s.begin_run_or(id, me(), 1, "sonnet", "medium", &[0], rested).unwrap() {
            Gate::Started { slot, .. } => slot,
            Gate::Spoken(slot) => -10 - slot,
            Gate::NoAccount => -9,
            _ => panic!("the task is its runner's, and is not held"),
        }
    };
    assert_eq!((goes(&[]), goes(&[0])), (-9, -9));
    s.pay(1, 5.0, API).unwrap();
    assert_eq!((goes(&[0]), goes(&[])), (0, 1)); // (the 5 dollars, which are less than one may cost, are for one)
    assert_eq!((goes(&[]), goes(&[0])), (-11, 0));
    // (one that is full by now is no place to go back to)
    s.record_windows(0, &win(99.0), "sonnet").unwrap();
    assert_eq!(goes(&[0]), -11);
}

/// The tasks that wait for a place on a key are known by what they say.
#[test]
fn the_tasks_that_wait_for_a_place_on_a_key_are_known() {
    let (s, id) = with_a_key();
    s.claim(id, me()).unwrap();
    s.waiting(id, me(), "waiting: something else").unwrap();
    assert_eq!(s.spoken_tasks().unwrap(), Vec::<i64>::new());
    s.waiting(id, me(), &spoken(1)).unwrap();
    // (one that is put back in the queue as it waits, and then works, waits no more)
    s.c.execute("update tasks set result='' where id=?1", [id]).unwrap();
    assert_eq!(s.spoken_tasks().unwrap(), Vec::<i64>::new());
    s.waiting(id, me(), &spoken(1)).unwrap();
    assert_eq!((s.spoken_tasks().unwrap(), s.task(id).unwrap().result), (vec![id], "waiting: what is left of the amount for the API key in slot 1, beside what is set aside for the agents at work on it, is less than one may cost".to_string()));
}

/// A second key takes work as soon as less is free of the first one's amount than one may cost.
/// The task that finds all of them so waits for the first.
#[test]
fn a_second_key_follows_the_first() {
    let (s, _) = with_a_key();
    s.set_off(0, true).unwrap();
    s.set_cfg("key_run_usd", "1").unwrap();
    s.put_key(2, "the other key", "").unwrap();
    s.pay(1, 1.0, API).unwrap();
    s.pay(2, 1.5, API).unwrap();
    let next = || goes(&s, &[LOGIN]);
    assert_eq!([next(), next(), next()], [Ok(1), Ok(2), Err("spoken for")]);
    all_end(&s, 0.75);
    // (0.25 are left of the first and 0.75 of the second: the last of each goes to one that is alone there)
    assert_eq!([next(), next(), next()], [Ok(1), Ok(2), Err("spoken for")]);
    all_end(&s, 0.75);
    assert_eq!(next(), Err("no account"));
    assert!(s.pool().unwrap().iter().all(|a| a.paid.is_none()));
    s.pay(1, 0.5, API).unwrap();
    s.pay(2, 1.0, API).unwrap();
    assert_eq!(next(), Ok(2), "where one may cost all that it may, before the rest of another");
}

/// A message is on record as it begins, with next to nothing of what it said: an attempt that was cut off is counted a
/// thousand output tokens for each.
#[test]
fn an_attempt_that_was_cut_off_is_counted_by_its_tokens_and_its_messages() {
    let (s, id) = with_a_key();
    s.pay(1, 20.0, "https://api.anthropic.com").unwrap();
    let run = ran(&s, id, 1, "fail", 0.0, 100_000, Some("7:7"));
    s.c.execute("update runs set turns=30 where id=?1", [run.id]).unwrap();
    assert!((spent(&s) - (1.0 + 30.0 * 0.05)).abs() < 1e-9, "{}", spent(&s));
    assert_eq!(priced(0, 0), 0.0);
}

/// A yes ends with its key, and with its owner's `off`, also where v0.0.48 does either: it knows keys, and not the yes.
#[test]
fn a_yes_does_not_outlive_its_key_in_the_hands_of_an_earlier_kfk() {
    let (s, _) = with_a_key();
    // (the two statements of v0.0.48, as they are there)
    let another = "insert into accounts(slot,label,minted,kind,off) values(?1,?2,?3,?4,?4='key') on conflict(slot) do update set label=excluded.label, minted=excluded.minted, off=max(off, excluded.off), windows='{}', probed='{}'";
    s.pay(1, 20.0, "https://api.anthropic.com").unwrap();
    assert_eq!(s.c.execute(another, rusqlite::params![1, "the next key", "", "key"]).unwrap(), 1);
    assert_eq!(paid(&s), None);
    // (nor does the reason why the key before it was turned off)
    s.c.execute("update accounts set unpaid='Invalid API key' where slot=1", []).unwrap();
    assert_eq!(s.c.execute(another, rusqlite::params![1, "the next key", "", "key"]).unwrap(), 1);
    assert_eq!(s.account(1).unwrap().unwrap().unpaid, "");
    s.pay(1, 20.0, "https://api.anthropic.com").unwrap();
    assert_eq!(s.c.execute("update accounts set off=?1 where slot=?2 and slot>=0", rusqlite::params![1, 1]).unwrap(), 1);
    assert_eq!(paid(&s), None);
    // (what else is written of the account ends nothing)
    s.pay(1, 20.0, "https://api.anthropic.com").unwrap();
    s.set_label(1, "work").unwrap();
    s.record_windows(1, &win(5.0), "sonnet").unwrap();
    assert!(paid(&s).is_some());
}
