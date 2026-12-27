mod common;
use common::*;
use kfk_store::{Paid, Run, Store};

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

/// A yes is for one key, up to an amount, and what is spent counts from the run it was given at.
#[test]
fn a_yes_is_for_one_key_up_to_an_amount_and_counts_from_the_run_it_was_given_at() {
    let (s, id) = with_a_key();
    let before = ran(&s, id, 1, "pass", 9.0, 0, None);
    assert_eq!((paid(&s), s.spent(1).unwrap()), (None, 0.0));
    assert!(s.pay(1, 20.0, "https://api.anthropic.com").unwrap());
    assert_eq!(paid(&s), Some(Paid { after: before.id, usd: 20.0, to: "https://api.anthropic.com".into() }));
    ran(&s, id, 1, "pass", 1.5, 0, None);
    ran(&s, id, 0, "pass", 4.0, 0, None);
    assert_eq!(s.spent(1).unwrap(), 1.5);
    // given again, the amount begins anew
    assert!(s.pay(1, 5.0, "https://gate.example.com").unwrap());
    assert_eq!((paid(&s).map(|p| (p.usd, p.to)), s.spent(1).unwrap()), (Some((5.0, "https://gate.example.com".to_string())), 0.0));
    // taken back by its owner; a subscription, a slot without an account and the saved login take none
    assert!(s.set_off(1, true).unwrap());
    assert_eq!((paid(&s), s.spent(1).unwrap(), s.account(1).unwrap().unwrap().unpaid.as_str()), (None, 0.0, ""));
    for slot in [0, 5, kfk_usage::LOGIN] {
        assert!(!s.pay(slot, 5.0, "https://api.anthropic.com").unwrap() && !s.unpay(slot).unwrap(), "{slot}");
    }
    assert_eq!(s.account(0).unwrap().unwrap().paid, None);
    for usd in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert_eq!(s.pay(1, usd, "https://api.anthropic.com").unwrap_err().to_string(), "an amount in US dollars above 0 is needed");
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
/// model; and a dollar for one of which nothing is known, at work now or cut off before it said anything. An attempt
/// that was refused, or that started no agent, cost nothing.
#[test]
fn what_a_yes_has_cost_counts_results_cut_off_attempts_those_at_work_and_those_whose_runner_died() {
    let (s, id) = with_a_key();
    s.pay(1, 20.0, "https://api.anthropic.com").unwrap();
    for (status, cost, tokens, work, counts) in [
        ("pass", 0.25, 1000, Some("7:7"), 0.25),
        ("fail", 0.0, 250_000, Some("7:7"), 2.5),
        ("lost", 0.0, 250_000, Some("7:7"), 2.5),
        ("paused", 0.0, 250_000, Some("7:7"), 2.5),
        ("error", 0.0, 250_000, Some("7:7"), 2.5),
        ("limit", 0.0, 250_000, Some("7:7"), 2.5),
        ("running", 0.0, 0, None, 1.0),
        ("running", 0.0, 0, Some("7:7"), 1.0),
        ("lost", 0.0, 0, Some("7:7"), 1.0),
        ("paused", 0.0, 0, Some("7:7"), 1.0),
        ("error", 0.0, 0, Some("7:7"), 1.0),
        ("lost", 0.5, 0, Some("7:7"), 0.5),
        ("error", 0.0, 0, None, 0.0),
        ("lost", 0.0, 0, None, 0.0),
        ("fail", 0.0, 0, Some("7:7"), 1.0),
        ("limit", 0.0, 0, Some("7:7"), 0.0),
    ] {
        let had = s.spent(1).unwrap();
        ran(&s, id, 1, status, cost, tokens, work);
        assert!((s.spent(1).unwrap() - had - counts).abs() < 1e-9, "{status} {cost} {tokens} {work:?}: {}", s.spent(1).unwrap() - had);
    }
}

const API: &str = "https://api.anthropic.com";
/// where an attempt of a new task goes as things are: its slot, or the word for why it is not begun
fn goes(s: &Store, exclude: &[i64]) -> Result<i64, &'static str> {
    let id = s.add_task(&t("another", None)).unwrap();
    s.claim(id, me()).unwrap();
    match s.begin_run(id, me(), 1, "sonnet", "medium", exclude).unwrap() {
        Gate::Started { slot, .. } => Ok(slot),
        Gate::Full => Err("full"),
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

/// No more begin at once on a key than its amount has dollars left. The next waits for a place: what is at work has
/// spent nothing that is known yet, so the yes stands. Once the amount is spent, the yes is over, and says why.
#[test]
fn an_amount_bounds_what_begins_at_once_and_ends_the_yes_once_it_is_spent() {
    let (s, _) = with_a_key();
    s.set_off(0, true).unwrap();
    s.pay(1, 3.0, API).unwrap();
    assert_eq!(format!("{:.2}", s.spent(1).unwrap()), "0.00", "nothing yet, and no minus before it");
    let next = || goes(&s, &[LOGIN]);
    assert_eq!([next(), next(), next(), next()], [Ok(1), Ok(1), Ok(1), Err("full")]);
    assert_eq!((s.spent(1).unwrap(), paid(&s).is_some()), (3.0, true));
    all_end(&s, 0.5);
    assert_eq!((next(), next(), next()), (Ok(1), Ok(1), Err("full")), "1.50 are spent, and two more at a dollar");
    all_end(&s, 1.0);
    assert_eq!((next(), paid(&s)), (Err("no account"), None));
    assert_eq!(s.account(1).unwrap().unwrap().unpaid, "the $3 of its owner's yes are spent");
    let said: Vec<String> = s.events(None, &["off"], 9).unwrap().into_iter().map(|e| e.3).collect();
    assert_eq!(said, ["slot 1, an API key, by kfk: the $3 of its owner's yes are spent"]);
    // given again, it begins anew
    s.pay(1, 0.5, API).unwrap();
    assert_eq!((next(), next()), (Ok(1), Err("full")), "below a dollar, one at a time");
}

/// Of two keys the first is used up before the second is touched.
#[test]
fn a_second_key_follows_the_first() {
    let (s, _) = with_a_key();
    s.set_off(0, true).unwrap();
    s.put_key(2, "the other key", "").unwrap();
    s.pay(1, 1.0, API).unwrap();
    s.pay(2, 1.5, API).unwrap();
    let next = || goes(&s, &[LOGIN]);
    assert_eq!([next(), next(), next()], [Ok(1), Ok(2), Ok(2)]);
    assert_eq!(next(), Err("full"));
    all_end(&s, 1.0);
    assert_eq!(next(), Err("no account"));
    assert!(s.pool().unwrap().iter().all(|a| a.paid.is_none()));
}

/// A message is on record as it begins, with next to nothing of what it said: an attempt that was cut off is counted a
/// thousand output tokens for each.
#[test]
fn an_attempt_that_was_cut_off_is_counted_on_the_high_side() {
    let (s, id) = with_a_key();
    s.pay(1, 20.0, "https://api.anthropic.com").unwrap();
    let run = ran(&s, id, 1, "fail", 0.0, 100_000, Some("7:7"));
    s.c.execute("update runs set turns=30 where id=?1", [run.id]).unwrap();
    assert!((s.spent(1).unwrap() - (1.0 + 30.0 * 0.05)).abs() < 1e-9, "{}", s.spent(1).unwrap());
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
