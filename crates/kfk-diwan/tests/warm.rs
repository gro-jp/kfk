mod common;
use common::*;
use kfk_diwan::*;
use kfk_usage::{Said, Tier, Win, LOGIN};
use kfk_token::Vault;
use kfk_util::until;
use std::time::Duration;

/// the questions of one round, as (slot, family) of each account that was asked, in no particular order
fn asked_since(a: &Asking, secs: f64) -> Vec<(i64, String)> {
    let mut out = vec![];
    for acct in a.s.pool().unwrap() {
        for (f, p) in acct.probed {
            if kfk_util::now() - p.at <= secs {
                out.push((acct.slot, f));
            }
        }
    }
    out
}

#[test]
fn every_account_that_is_on_and_holds_a_token_is_asked_once_for_each_family() {
    let a = asking();
    for (slot, tok) in [(0, Some("room")), (1, Some("fable-full")), (2, Some("bad")), (3, Some("old")), (4, Some("room")), (5, None), (6, Some("week-full"))] {
        a.account(slot, tok);
    }
    a.s.set_off(4, true).unwrap();
    // two names of fable are one family: it is asked about once
    let w = warm(&a.s, &a.v, &["fable", "claude-fable-5-2", "opus"], 600.0).unwrap();
    assert_eq!(w.vault, None);
    assert_eq!(
        w.lines(),
        [
            "asked 5 accounts about fable: 1 has room, 2 are full, 1 needs a sign-in, 1 gave no answer (error: unknown option '--tools')",
            "asked 5 accounts about opus: 2 have room, 1 is full, 1 needs a sign-in, 1 gave no answer (error: unknown option '--tools')"
        ]
    );
    // every answer is on record, under its family; an account that is off, or holds no token, is not asked
    let said = |slot, model| a.said(slot, model).map(|x| x.0);
    assert_eq!([0, 1, 2, 3, 6].map(|n| said(n, "fable")), [Some(Said::Ok), Some(Said::Full), Some(Said::Auth), Some(Said::Failed), Some(Said::Full)]);
    assert_eq!([0, 1, 2, 3, 6].map(|n| said(n, "opus")), [Some(Said::Ok), Some(Said::Ok), Some(Said::Auth), Some(Said::Failed), Some(Said::Full)]);
    assert_eq!((said(4, "fable"), said(5, "fable")), (None, None));
    // and so is what the model takes at most on each account that served the question: a node that starts there
    // takes its session up only where it fits. An account that refused it has not said.
    let takes = |slot, model| a.s.window_of(model, slot).unwrap();
    assert_eq!((takes(0, "fable"), takes(0, "opus"), takes(1, "opus"), takes(1, "fable"), takes(2, "opus"), takes(4, "fable")), (Some(1_000_000), Some(200_000), Some(200_000), None, None, None));
    let fable = kfk_usage::fmt_for(&a.s.account(1).unwrap().unwrap().wins, "fable", kfk_util::now());
    assert_eq!(fable, "wk 62%, wk fable FULL");
    // an answer younger than what is asked for is not asked again, whatever it said
    assert_eq!(warm(&a.s, &a.v, &["fable", "opus"], 600.0).unwrap(), Warmed::default());
    assert!(warm(&a.s, &a.v, &["opus"], 600.0).unwrap().lines().is_empty());
    // an older one is
    assert_eq!(warm(&a.s, &a.v, &["opus"], 0.0).unwrap().fams.iter().map(|x| x.asked).collect::<Vec<_>>(), [5]);
    // an account that was served, but is at node_max_util for the family, has no room for a node
    a.s.set_cfg("node_max_util", "30").unwrap();
    let w = warm(&a.s, &a.v, &["fable"], 0.0).unwrap();
    assert_eq!((w.fams[0].room, w.fams[0].full), (0, 3));
    // a token store that cannot be read asks nobody, and says why
    std::fs::write(&a.v.0, "not json").unwrap();
    let w = warm(&a.s, &a.v, &["fable"], 0.0).unwrap();
    assert!(w.fams.is_empty());
    assert_eq!(w.lines(), [format!("no account was asked: the token store cannot be read ({}: cannot be read: expected ident at line 1 column 2)", a.v.0).replace(": cannot be read", " cannot be read")]);
}

#[test]
fn a_seat_leaves_an_account_that_is_full_for_its_family_and_says_where_it_went() {
    let a = asking();
    let (_, later, _) = resets();
    for (slot, tok) in [(0, "fable-full"), (1, "room"), (2, "half")] {
        a.account(slot, Some(tok));
    }
    a.seat("cos", "fable", Some(0), false);
    let p = place(&a.s, &a.v, "cos", None).unwrap();
    let why = format!("cos goes to slot 1 (wk 29%, wk fable 32%); it was on slot 0, which is full for fable until {}", until(Some(later)));
    assert_eq!((p.slot, p.was, p.tier, p.note, p.moved(), p.why.as_str()), (Some(1), Some(0), Some(Tier::Own), true, true, why.as_str()));
    assert!(p.known && p.barred.is_none());
    assert_eq!(a.s.seat("cos").unwrap().unwrap().slot, Some(1));
    assert_eq!(a.s.events(None, &["swap"], 5).unwrap().iter().map(|e| e.3.clone()).collect::<Vec<_>>(), [why]);
    // the answers were fresh: nobody is asked again, and it stays where it suits it best, without a word
    let before = asked_since(&a, 1e9);
    let p = place(&a.s, &a.v, "cos", None).unwrap();
    assert_eq!((p.slot, p.moved(), p.note, p.why.as_str()), (Some(1), false, false, "cos stays on slot 1 (wk 29%, wk fable 32%)"));
    assert_eq!(asked_since(&a, 1e9), before);
    assert_eq!(a.s.events(None, &["swap"], 5).unwrap().len(), 1);
    // An orchestrator on opus: the window of fable's that is full on slot 0 does not bind it, and what its general
    // window has left counts (12 points more elsewhere: it goes). It leaves an account where another node is, for
    // one where none is, though that has less room; and stays where it suits it best.
    a.seat("o1", "opus", Some(0), false);
    a.seat("cos", "fable", Some(1), true);
    let p = place(&a.s, &a.v, "o1", None).unwrap();
    assert_eq!((p.slot, p.tier, p.why.as_str()), (Some(2), Some(Tier::Own), "o1 goes to slot 2 (wk 50%); it was on slot 0 (wk 62%)"));
    a.seat("o1", "opus", Some(1), false);
    let p = place(&a.s, &a.v, "o1", None).unwrap();
    assert_eq!((p.slot, p.why.as_str()), (Some(2), "o1 goes to slot 2 (wk 50%); it was on slot 1 (wk 29%)"));
    assert_eq!(place(&a.s, &a.v, "o1", None).unwrap().why, "o1 stays on slot 2 (wk 50%)");
}

#[test]
fn a_pinned_seat_stays_while_its_account_has_room_and_leaves_it_when_it_is_full() {
    let a = asking();
    let (_, later, _) = resets();
    for (slot, tok) in [(1, "room"), (2, "half")] {
        a.account(slot, Some(tok));
    }
    a.seat("cos", "fable", Some(2), false);
    // not pinned, it would go where there is much more room
    a.s.seat_pin("cos", true).unwrap();
    let p = place(&a.s, &a.v, "cos", None).unwrap();
    assert_eq!((p.slot, p.note, p.why.as_str()), (Some(2), false, "cos stays on slot 2 (wk 50%, wk fable 60%); it is pinned there"));
    // its account becomes full for fable: it leaves, and is pinned no longer
    a.s.set_cfg("probe_fresh_s", "0").unwrap();
    a.v.put(2, "fable-full", "a2@example.com").unwrap();
    let p = place(&a.s, &a.v, "cos", None).unwrap();
    assert_eq!(p.why, format!("cos goes to slot 1 (wk 29%, wk fable 32%); it was on slot 2, which is full for fable until {}; it was pinned there, and is not any more", until(Some(later))));
    let cos = a.s.seat("cos").unwrap().unwrap();
    assert_eq!((cos.slot, cos.pinned), (Some(1), false));
}

#[test]
fn when_no_account_answers_nothing_is_moved_and_kfk_says_why() {
    let a = asking();
    for slot in [0, 1] {
        a.account(slot, Some("old"));
    }
    a.s.record_windows(1, &[("seven_day".to_string(), Win { util: Some(20.0), reset: None, status: None })].into_iter().collect(), "fable").unwrap();
    a.seat("cos", "fable", Some(1), false);
    a.s.seat_pin("cos", true).unwrap();
    let p = place(&a.s, &a.v, "cos", None).unwrap();
    assert_eq!((p.slot, p.tier, p.note, p.why.as_str()), (Some(1), Some(Tier::Unread), true, "no account answered about fable (error: unknown option '--tools'); cos stays on slot 1; it is pinned there"));
    assert!(!p.known && p.barred.is_none());
    assert!(a.s.seat("cos").unwrap().unwrap().pinned);
    // nor one that is not pinned; and a seat without an account gets one by what was known before. The answers are
    // as fresh as they were: nobody was asked this time
    a.s.seat_pin("cos", false).unwrap();
    assert_eq!(place(&a.s, &a.v, "cos", None).unwrap().why, "no account answered about fable when it was last asked; cos stays on slot 1");
    a.seat("cos", "fable", None, false);
    let p = place(&a.s, &a.v, "cos", None).unwrap();
    assert_eq!((p.slot, p.was, p.why.as_str()), (Some(1), None, "no account answered about fable when it was last asked; cos goes to slot 1, by what was known before (wk 20%)"));
    a.s.record_windows(1, &[("seven_day".to_string(), Win { util: Some(90.0), reset: None, status: None })].into_iter().collect(), "fable").unwrap();
    a.seat("cos", "fable", None, false);
    assert_eq!(place(&a.s, &a.v, "cos", None).unwrap().why, "no account answered about fable when it was last asked; cos goes to slot 0, by what was known before (nothing known yet)");
}

#[test]
fn an_account_that_has_not_answered_is_kept_while_no_account_is_known_to_have_room() {
    let a = asking();
    let (_, later, _) = resets();
    a.account(0, Some("fable-full"));
    a.account(1, Some("old"));
    a.seat("cos", "fable", Some(1), false);
    let p = place(&a.s, &a.v, "cos", None).unwrap();
    assert_eq!((p.slot, p.tier, p.note, p.why.as_str()), (Some(1), Some(Tier::Unread), true, "no account is known to have room for fable; cos stays on slot 1, which has not answered about fable"));
    a.s.seat_pin("cos", true).unwrap();
    assert_eq!(place(&a.s, &a.v, "cos", None).unwrap().why, "cos stays on slot 1, which has not answered about fable; it is pinned there");
    a.seat("cos", "fable", Some(0), false);
    let p = place(&a.s, &a.v, "cos", None).unwrap();
    assert_eq!(p.why, format!("no account is known to have room for fable; cos goes to slot 1, which has not answered about fable; it was on slot 0, which is full for fable until {}", until(Some(later))));
    // and an account that has room is better than one that has not answered
    a.v.put(2, "room", "a2@example.com").unwrap();
    a.s.put_account(2, "a2@example.com", "").unwrap();
    let p = place(&a.s, &a.v, "cos", None).unwrap();
    assert_eq!(p.why, "cos goes to slot 2 (wk 29%, wk fable 32%); it was on slot 1, which has not answered about fable");
}

#[test]
fn when_every_account_is_full_the_seat_is_on_the_first_to_reset() {
    let a = asking();
    let (_, later, sooner) = resets();
    a.account(0, Some("fable-full"));
    a.account(1, Some("week-full"));
    a.seat("cos", "fable", Some(0), false);
    let p = place(&a.s, &a.v, "cos", None).unwrap();
    assert_eq!((p.slot, p.tier, p.note), (Some(1), Some(Tier::Full), true));
    assert_eq!(p.why, format!("every account is full for fable; cos goes to slot 1, the first to reset ({}); it was on slot 0, which is full for fable until {}", until(Some(sooner)), until(Some(later))));
    assert_eq!(place(&a.s, &a.v, "cos", None).unwrap().why, format!("every account is full for fable; cos stays on slot 1, the first to reset ({})", until(Some(sooner))));
    // one whose token is refused is not full; it has no room either
    a.account(2, Some("bad"));
    let p = place(&a.s, &a.v, "cos", None).unwrap();
    assert_eq!(p.why, format!("no account has room for fable; cos stays on slot 1, the first to reset ({})", until(Some(sooner))));
    // a seat whose account's token was refused leaves it
    a.account(3, Some("room"));
    a.seat("cos", "fable", Some(2), false);
    assert_eq!(place(&a.s, &a.v, "cos", None).unwrap().why, "cos goes to slot 3 (wk 29%, wk fable 32%); it was on slot 2, whose token was refused (kfk auth 2)");
}

#[test]
fn when_every_token_is_refused_kfk_says_that_a_sign_in_is_missing() {
    let a = asking();
    a.account(0, Some("bad"));
    a.account(1, Some("bad"));
    a.seat("cos", "fable", Some(0), false);
    let p = place(&a.s, &a.v, "cos", None).unwrap();
    assert_eq!((p.slot, p.moved(), p.tier, p.why.as_str()), (Some(0), false, Some(Tier::SignIn), "every account's token was refused (kfk auth <slot>: 0, 1); cos stays on slot 0"));
    a.seat("cos", "fable", None, false);
    assert_eq!(place(&a.s, &a.v, "cos", None).unwrap().why, "every account's token was refused (kfk auth <slot>: 0, 1); cos goes to slot 0, by what was known before (nothing known yet)");
    // one that gave no answer besides: no account answered, and why is said
    a.account(2, Some("old"));
    a.seat("cos", "fable", Some(0), false);
    assert_eq!(place(&a.s, &a.v, "cos", None).unwrap().why, "no account answered about fable (error: unknown option '--tools'); cos stays on slot 0");
}

#[test]
fn a_seat_whose_account_was_removed_is_not_said_to_stay_on_it() {
    let a = asking();
    a.account(0, Some("fable-full"));
    // (as kfk rm leaves it: the seat on a slot that holds no account any more, to be put elsewhere)
    a.seat("cos", "fable", Some(1), true);
    let p = place(&a.s, &a.v, "cos", Some(Tier::Unread)).unwrap();
    assert_eq!((p.slot, p.moved(), p.why.as_str()), (Some(1), false, "no other account is known to have room for fable; cos was on slot 1, which holds no account any more; it gets one as it starts"));
}

#[test]
fn what_is_said_of_the_account_a_seat_leaves() {
    let a = asking();
    a.account(0, Some("room"));
    a.account(3, Some("room"));
    a.s.set_off(3, true).unwrap();
    a.account(4, None);
    let left = |slot: Option<i64>| {
        a.seat("cos", "fable", slot, false);
        place(&a.s, &a.v, "cos", None).unwrap().why
    };
    assert_eq!(left(Some(LOGIN)), "cos goes to slot 0 (wk 29%, wk fable 32%); it was on the saved login");
    assert_eq!(left(Some(9)), "cos goes to slot 0 (wk 29%, wk fable 32%); slot 9, where it was, holds no account any more");
    assert_eq!(left(Some(3)), "cos goes to slot 0 (wk 29%, wk fable 32%); it was on slot 3, which is off");
    assert_eq!(left(Some(4)), "cos goes to slot 0 (wk 29%, wk fable 32%); it was on slot 4, which holds no token");
    assert_eq!(left(None), "cos goes to slot 0 (wk 29%, wk fable 32%)");
}

#[test]
fn a_seat_that_is_to_leave_its_account_goes_to_another_or_stays_where_it_is() {
    let a = asking();
    a.account(0, Some("room"));
    a.account(1, Some("half"));
    a.account(2, Some("fable-full"));
    a.seat("cos", "fable", Some(0), false);
    // away from its account, which has more room than any other
    let p = place(&a.s, &a.v, "cos", Some(Tier::Shared)).unwrap();
    assert_eq!((p.slot, p.why.as_str()), (Some(1), "cos goes to slot 1 (wk 50%, wk fable 60%); it was on slot 0 (wk 29%, wk fable 32%)"));
    // no other account that will do: it stays
    a.v.put(0, "fable-full", "a0@example.com").unwrap();
    a.s.set_cfg("probe_fresh_s", "0").unwrap();
    let p = place(&a.s, &a.v, "cos", Some(Tier::Shared)).unwrap();
    assert_eq!((p.slot, p.moved(), p.note, p.tier, p.why.as_str()), (Some(1), false, true, None, "no other account is known to have room for fable; cos stays on slot 1"));
}

#[test]
fn without_an_account_that_holds_a_token_a_seat_is_placed_only_where_none_is_on() {
    let a = asking();
    // an empty pool: the saved login, which is nothing to tell the owner of
    a.seat("cos", "fable", None, false);
    let p = place(&a.s, &a.v, "cos", None).unwrap();
    assert_eq!((p.slot, p.was, p.tier, p.note, p.why.as_str()), (Some(LOGIN), None, None, false, "no account in the pool is on; cos goes to the saved login"));
    assert_eq!(place(&a.s, &a.v, "cos", None).unwrap().why, "no account in the pool is on; cos stays on the saved login");
    // Accounts, and of those that are on none holds a token: no node is to be started, and nothing is changed. (On
    // slot 0 it would run on the saved login, on record as slot 0's.)
    a.account(0, None);
    a.account(1, Some("room"));
    a.s.set_off(1, true).unwrap();
    let p = place(&a.s, &a.v, "cos", None).unwrap();
    assert_eq!((p.slot, p.note, p.barred.clone(), p.why.as_str()), (Some(LOGIN), true, Some(Barred::NoToken(vec![0])), "no account that is on holds a token (kfk auth 0); cos stays on the saved login"));
    // all of them off: the saved login, which is said
    a.s.set_off(0, true).unwrap();
    let p = place(&a.s, &a.v, "cos", None).unwrap();
    assert_eq!((p.slot, p.note, p.barred, p.why.as_str()), (Some(LOGIN), true, None, "no account in the pool is on; cos stays on the saved login"));
    a.s.set_off(0, false).unwrap();
    // to leave the account it is on, there has to be another; a seat whose account was removed has none to leave
    a.seat("cos", "fable", Some(0), false);
    let p = place(&a.s, &a.v, "cos", Some(Tier::Unread)).unwrap();
    assert_eq!((p.slot, p.why.as_str()), (Some(0), "no other account is on and holds a token; cos stays on slot 0"));
    a.seat("cos", "fable", Some(7), false);
    let p = place(&a.s, &a.v, "cos", Some(Tier::Unread)).unwrap();
    assert!(p.barred.is_some() && p.why.ends_with("; cos was on slot 7, which holds no account any more; it gets one as it starts"), "{p:?}");
}

#[test]
fn a_token_store_that_cannot_be_read_moves_nobody() {
    let a = asking();
    a.account(0, Some("fable-full"));
    a.account(1, Some("room"));
    a.seat("cos", "fable", Some(0), false);
    std::fs::write(&a.v.0, "not json").unwrap();
    let p = place(&a.s, &a.v, "cos", None).unwrap();
    assert!(!p.moved() && p.note && !p.known && p.tier.is_none() && p.why.starts_with("the token store cannot be read (") && p.why.ends_with("); cos stays on slot 0"), "{p:?}");
    assert!(matches!(&p.barred, Some(b @ Barred::Unread(_)) if format!("{b}; cos stays on slot 0") == p.why), "{p:?}");
    a.seat("cos", "fable", None, false);
    assert!(place(&a.s, &a.v, "cos", None).unwrap().why.ends_with("); cos gets an account as it starts"));
    assert!(place(&a.s, &a.v, "nobody", None).unwrap_err().to_string().contains("no seat nobody"));
    assert!(place_asked(&a.s, &a.v, "nobody", None, &Warmed::default()).unwrap_err().to_string().contains("no seat nobody"));
}

#[test]
fn diwan_asks_the_accounts_under_running_nodes_often_and_the_others_now_and_then() {
    let a = asking();
    for slot in 0..10 {
        a.account(slot, Some("room"));
    }
    // nothing is asked while no node is up
    a.seat("cos", "fable", Some(0), false);
    a.seat("o1", "opus", Some(1), false);
    assert_eq!(sweep(&a.s, &a.v).unwrap(), None);
    a.seat("cos", "fable", Some(0), true);
    a.seat("o1", "opus", Some(1), true);
    // ten accounts and two families: eight in a round, the oldest first, until each has been asked
    assert_eq!(sweep(&a.s, &a.v).unwrap().as_deref(), Some("asked 4 accounts about fable: 4 have room; asked 4 accounts about opus: 4 have room"));
    assert_eq!(sweep(&a.s, &a.v).unwrap().as_deref(), Some("asked 4 accounts about fable: 4 have room; asked 4 accounts about opus: 4 have room"));
    assert_eq!(sweep(&a.s, &a.v).unwrap().as_deref(), Some("asked 2 accounts about fable: 2 have room; asked 2 accounts about opus: 2 have room"));
    assert_eq!(sweep(&a.s, &a.v).unwrap(), None);
    assert_eq!(asked_since(&a, 1e9).len(), 20);
    // what is under a node is asked again after probe_fresh_s, the others after probe_every_s (0: never)
    a.s.set_cfg("probe_every_s", "0").unwrap();
    a.age(601.0);
    assert_eq!(sweep(&a.s, &a.v).unwrap().as_deref(), Some("asked 1 account about fable: 1 has room; asked 1 account about opus: 1 has room"));
    assert_eq!(asked_since(&a, 60.0), [(0, "fable".to_string()), (1, "opus".to_string())]);
    a.s.set_cfg("probe_every_s", "1800").unwrap();
    a.age(1201.0);
    let mut said: Vec<String> = sweep(&a.s, &a.v).unwrap().unwrap().split("; ").map(String::from).collect();
    said.sort();
    assert_eq!(said, ["asked 4 accounts about fable: 4 have room", "asked 4 accounts about opus: 4 have room"]);
    // an account that is off is asked only while a node is on it; one that holds no token is not asked
    a.s.set_off(0, true).unwrap();
    a.s.set_off(2, true).unwrap();
    a.v.del(3).unwrap();
    a.age(1e6);
    for _ in 0..3 {
        sweep(&a.s, &a.v).unwrap();
    }
    assert_eq!(a.said(2, "fable").map(|x| x.1 > 1e5), Some(true));
    assert_eq!(a.said(3, "fable").map(|x| x.1 > 1e5), Some(true));
    assert!(a.said(0, "fable").unwrap().1 < 60.0 && a.said(4, "fable").unwrap().1 < 60.0);
    // a token store that cannot be read: said, every round
    a.age(1e6);
    std::fs::write(&a.v.0, "not json").unwrap();
    assert!(sweep(&a.s, &a.v).unwrap().unwrap().starts_with("no account was asked: the token store cannot be read ("));
}

#[test]
fn a_node_that_shows_a_limit_is_moved_on_what_its_account_answers() {
    let a = asking();
    let (_, later, _) = resets();
    a.account(0, Some("room"));
    a.account(1, Some("room"));
    a.seat("cos", "fable", Some(0), true);
    let cos = || a.s.seat("cos").unwrap().unwrap();
    // (what diwan notes of the screen in a round, before it looks at the account: the note of the round before)
    let noted = |limit: bool| a.s.seat_note("cos", if limit { Wait::Limit.note() } else { "" }).unwrap();
    // nothing on the screen, and nothing on record that says the account is full: nobody is asked
    assert_eq!(off_limit(&a.s, &a.v, &cos(), false).unwrap().moved, None);
    assert_eq!(a.said(0, "fable"), None);
    // the screen says it, and the account, asked, says it has room: the node is not moved;
    // what was asked is said, for diwan's log
    let room = OffLimit { said: Some("asked 1 account about fable: 1 has room (for cos, whose screen shows a usage limit)".into()), moved: None };
    assert_eq!(off_limit(&a.s, &a.v, &cos(), true).unwrap(), room);
    assert_eq!(a.said(0, "fable").map(|x| x.0), Some(Said::Ok));
    // A limit that is on the screen for the first time has its account asked, whatever it said before: here it
    // answered a moment ago. In the rounds after, the limit is still there (a question nobody has answered): the
    // account, which said it has room, is not asked again a minute later, only once its answer is older than
    // probe_fresh_s.
    assert_eq!(off_limit(&a.s, &a.v, &cos(), true).unwrap(), room);
    noted(true);
    assert_eq!(off_limit(&a.s, &a.v, &cos(), true).unwrap(), OffLimit::default());
    a.age(61.0);
    assert_eq!(off_limit(&a.s, &a.v, &cos(), true).unwrap(), OffLimit::default());
    a.age(540.0);
    assert_eq!(off_limit(&a.s, &a.v, &cos(), true).unwrap(), room);
    // (a limit that is on the screen for the first time once more is asked about at once again)
    noted(false);
    assert_eq!(off_limit(&a.s, &a.v, &cos(), true).unwrap(), room);
    // So is a limit that came while diwan could not move the node (it restarted it 3 times in the last hour), and
    // was noted in words that say so: in the round that can move it again, its account is asked at once, whatever
    // it said a moment before
    a.s.seat_note("cos", &note_for(Some(Wait::Limit), "", Some(kfk_util::now() + 600.0))).unwrap();
    assert_eq!(off_limit(&a.s, &a.v, &cos(), true).unwrap(), room);
    // An answer that it has room, given a moment before the limit came, is no answer to it. The account is full
    // for fable by now: the round that first sees the limit asks it, and moves the node.
    a.v.put(0, "fable-full", "a0@example.com").unwrap();
    let off = off_limit(&a.s, &a.v, &cos(), true).unwrap();
    // (its own account first; then the others, of which one has room)
    assert_eq!(off.said.as_deref(), Some("asked 1 account about fable: 1 is full; asked 1 account about fable: 1 has room (for cos, whose screen shows a usage limit)"));
    let (why, p) = off.moved.unwrap();
    assert_eq!(why, "its account reached 100% of a usage window for fable");
    assert_eq!((p.slot, p.why), (Some(1), format!("cos goes to slot 1 (wk 29%, wk fable 32%); it was on slot 0, which is full for fable until {}", until(Some(later)))));
    // The account answers that it has room, and then what is on record says it is at the limit (a node's status
    // line). That answer was served below the limit: a minute later the account is asked whether it is at the limit
    // now, and says otherwise; the node stays
    a.seat("cos", "fable", Some(0), true);
    noted(false);
    a.v.put(0, "room", "a0@example.com").unwrap();
    check_model(&a.s, &a.v, &[0], "fable").unwrap();
    a.s.record_windows(0, &[("seven_day".to_string(), Win { util: Some(99.0), reset: None, status: None })].into_iter().collect(), "fable").unwrap();
    a.age(61.0);
    assert_eq!(off_limit(&a.s, &a.v, &cos(), false).unwrap().said.as_deref(), Some("asked 1 account about fable: 1 has room (for cos, whose account is at the limit for nodes by what is on record)"));
    assert_eq!((a.said(0, "fable").map(|x| x.0), cos().slot), (Some(Said::Ok), Some(0)));
    // full, and no other account has room: it stays
    a.v.put(0, "fable-full", "a0@example.com").unwrap();
    a.v.put(1, "fable-full", "a1@example.com").unwrap();
    a.age(1e6);
    assert_eq!(off_limit(&a.s, &a.v, &cos(), false).unwrap().moved, None);
}

#[test]
fn a_node_at_its_limit_with_nowhere_to_go_has_the_accounts_asked_only_now_and_then() {
    let a = asking();
    // slot 0 is served on fable, at 85% of fable's window, which is at the limit for nodes here; the others are full
    a.s.set_cfg("node_max_util", "80").unwrap();
    for (slot, tok) in [(0, "tight"), (1, "fable-full"), (2, "fable-full")] {
        a.account(slot, Some(tok));
    }
    a.seat("cos", "fable", Some(0), true);
    let cos = || a.s.seat("cos").unwrap().unwrap();
    let noted = |limit: bool| a.s.seat_note("cos", if limit { Wait::Limit.note() } else { "" }).unwrap();
    let on_record = |said: &str| Some(format!("{said} (for cos, whose account is at the limit for nodes by what is on record)"));
    check_model(&a.s, &a.v, &[0], "fable").unwrap();
    // every other account is asked for it, and none has room: it stays, and that is kept on the seat
    let off = off_limit(&a.s, &a.v, &cos(), false).unwrap();
    assert_eq!((off.said, off.moved), (on_record("asked 2 accounts about fable: 2 are full"), None));
    let stuck = cos().stuck.unwrap();
    assert!(kfk_util::now() - stuck < 60.0);
    // Its account was served, so a question costs tokens: it is not asked again until its answer is older than
    // probe_fresh_s; nor are the others asked again for it, until probe_every_s has passed
    a.age(61.0);
    assert_eq!(off_limit(&a.s, &a.v, &cos(), false).unwrap(), OffLimit::default());
    assert!(a.said(0, "fable").unwrap().1 > 60.0);
    a.age(540.0);
    assert_eq!(off_limit(&a.s, &a.v, &cos(), false).unwrap().said, on_record("asked 1 account about fable: 1 is full"));
    assert!(a.said(0, "fable").unwrap().1 < 60.0 && a.said(1, "fable").unwrap().1 > 600.0);
    assert_eq!(cos().stuck, Some(stuck));
    // once probe_every_s has passed, they are
    a.s.seat_stuck("cos", Some(stuck - 1800.0)).unwrap();
    assert_eq!(off_limit(&a.s, &a.v, &cos(), false).unwrap().said, on_record("asked 2 accounts about fable: 2 are full"));
    assert!(cos().stuck.unwrap() > stuck);
    // probe_every_s 0: never by this
    a.s.set_cfg("probe_every_s", "0").unwrap();
    a.s.seat_stuck("cos", Some(stuck - 1e6)).unwrap();
    a.age(601.0);
    assert_eq!(off_limit(&a.s, &a.v, &cos(), false).unwrap().said, on_record("asked 1 account about fable: 1 is full"));
    // but a limit that is on its screen for the first time has every account asked whose answer is old
    let off = off_limit(&a.s, &a.v, &cos(), true).unwrap();
    assert_eq!(off.said.as_deref(), Some("asked 1 account about fable: 1 is full; asked 2 accounts about fable: 2 are full (for cos, whose screen shows a usage limit)"));
    // An account that was refused for a limit is asked again a minute later: that costs nothing
    let full = Some("asked 1 account about fable: 1 is full (for cos, whose screen shows a usage limit)");
    a.v.put(0, "fable-full", "a0@example.com").unwrap();
    assert_eq!(off_limit(&a.s, &a.v, &cos(), true).unwrap().said.as_deref(), full);
    noted(true);
    assert_eq!(off_limit(&a.s, &a.v, &cos(), true).unwrap(), OffLimit::default());
    a.age(61.0);
    assert_eq!(off_limit(&a.s, &a.v, &cos(), true).unwrap().said.as_deref(), full);
    // its account answers that it is below the limit: it is not stuck any more, and stays
    a.v.put(0, "room", "a0@example.com").unwrap();
    a.age(61.0);
    assert_eq!(off_limit(&a.s, &a.v, &cos(), true).unwrap().said.as_deref(), Some("asked 1 account about fable: 1 has room (for cos, whose screen shows a usage limit)"));
    assert_eq!((cos().stuck, cos().slot), (None, Some(0)));
    // nor is one whose node is at no limit
    a.s.seat_stuck("cos", Some(stuck)).unwrap();
    assert_eq!(off_limit(&a.s, &a.v, &cos(), false).unwrap(), OffLimit::default());
    assert_eq!(cos().stuck, None);
}

#[test]
fn a_node_at_its_limit_is_not_kept_from_accounts_that_were_not_asked_in_time_or_gave_no_answer() {
    let a = asking();
    // its own account is full; eight give no answer in time, and the turn of the ninth, which has room, never comes
    a.account(0, Some("fable-full"));
    for slot in 1..9 {
        a.account(slot, Some("slow"));
    }
    a.account(9, Some("room"));
    a.seat("cos", "fable", Some(0), true);
    let cos = || a.s.seat("cos").unwrap().unwrap();
    let all = Duration::from_secs(2);
    let off = off_limit_within(&a.s, &a.v, &cos(), true, all).unwrap();
    let late = "no answer before the 2s for all the questions together were over";
    assert_eq!(off.said, Some(format!("asked 1 account about fable: 1 is full; asked 8 accounts about fable: 8 gave no answer ({late}); 1 was not asked (the 2s for all the questions together were over) (for cos, whose screen shows a usage limit)")));
    // It found no place, but not every account was asked: it is not marked. The next round asks the one that was
    // not asked, and only it (the others answered nothing a moment ago), and the node goes there.
    assert_eq!((off.moved, cos().stuck), (None, None));
    a.s.seat_note("cos", Wait::Limit.note()).unwrap();
    let off = off_limit_within(&a.s, &a.v, &cos(), true, all).unwrap();
    assert_eq!(off.said.as_deref(), Some("asked 1 account about fable: 1 has room (for cos, whose screen shows a usage limit)"));
    assert_eq!(off.moved.map(|x| x.1.slot), Some(Some(9)));
    // Nor is it marked when accounts gave no answer: they may have room as well. Once their answer is older than
    // probe_fresh_s they are asked again, and the node goes to one with room then.
    for slot in 4..10 {
        a.s.set_off(slot, true).unwrap();
    }
    for slot in 1..4 {
        a.v.put(slot, "old", &format!("a{slot}@example.com")).unwrap();
    }
    a.seat("cos", "fable", Some(0), true);
    a.s.seat_note("cos", "").unwrap();
    a.age(601.0);
    let off = off_limit(&a.s, &a.v, &cos(), true).unwrap();
    assert_eq!(off.said.as_deref(), Some("asked 1 account about fable: 1 is full; asked 3 accounts about fable: 3 gave no answer (error: unknown option '--tools') (for cos, whose screen shows a usage limit)"));
    assert_eq!((off.moved, cos().stuck), (None, None));
    for slot in 1..4 {
        a.v.put(slot, "room", &format!("a{slot}@example.com")).unwrap();
    }
    a.s.seat_note("cos", Wait::Limit.note()).unwrap();
    a.age(601.0);
    let off = off_limit(&a.s, &a.v, &cos(), true).unwrap();
    assert_eq!(off.said.as_deref(), Some("asked 1 account about fable: 1 is full; asked 3 accounts about fable: 3 have room (for cos, whose screen shows a usage limit)"));
    assert_eq!(off.moved.map(|x| x.1.slot), Some(Some(1)));
    // Nor when accounts were not asked in time whose last answer, that they were full, is still recent enough to
    // place a node by (more than probe_fresh_s ago, and less than two minutes more): they are asked the next round
    for slot in 1..4 {
        a.v.put(slot, "fable-full", &format!("a{slot}@example.com")).unwrap();
    }
    check_model(&a.s, &a.v, &[1, 2, 3], "fable").unwrap();
    a.age(650.0);
    for slot in 1..4 {
        a.v.put(slot, "room", &format!("a{slot}@example.com")).unwrap();
    }
    a.seat("cos", "fable", Some(0), true);
    a.s.seat_note("cos", "").unwrap();
    let off = off_limit_within(&a.s, &a.v, &cos(), true, Duration::ZERO).unwrap();
    assert_eq!(off.said.as_deref(), Some("asked 1 account about fable: 1 is full; asked 0 accounts about fable; 3 were not asked (the 0s for all the questions together were over) (for cos, whose screen shows a usage limit)"));
    assert_eq!((off.moved, cos().stuck), (None, None));
    a.s.seat_note("cos", Wait::Limit.note()).unwrap();
    let off = off_limit(&a.s, &a.v, &cos(), true).unwrap();
    assert_eq!(off.said.as_deref(), Some("asked 3 accounts about fable: 3 have room (for cos, whose screen shows a usage limit)"));
    assert_eq!(off.moved.map(|x| x.1.slot), Some(Some(1)));
}

/// a node that runs on `slot`, in a session of its own, whose seat is on that slot as well (until it is set
/// elsewhere)
fn running(a: &Asking, name: &str, slot: i64) {
    a.seat(name, "fable", Some(slot), true);
    a.s.seat_started(name, &format!("sid-{name}"), 1).unwrap();
    a.s.session_open(&format!("sid-{name}"), name, "cos", slot, "fable", "high").unwrap();
}

#[test]
fn a_node_that_runs_on_another_slot_than_was_set_for_it_goes_there_at_its_limit() {
    let a = asking();
    let (_, later, _) = resets();
    for (slot, tok) in [(2, "fable-full"), (4, "room"), (5, "half")] {
        a.account(slot, Some(tok));
    }
    let cos = || a.s.seat("cos").unwrap().unwrap();
    // cos runs on one slot, and is set for another (kfk seat set cos 4): that waits for its next start
    let set = |run: i64, slot: i64| {
        running(&a, "cos", run);
        a.s.seat_slot("cos", slot).unwrap();
        a.s.seat_pin("cos", true).unwrap();
    };
    set(2, 4);
    assert_eq!((running_slot(&a.s, &cos()).unwrap(), cos().slot), (Some(2), Some(4)));
    // (the swap events since `n` of them were written)
    let swaps = || a.s.events(None, &["swap"], 100).unwrap().into_iter().map(|x| x.3).collect::<Vec<_>>();
    let since = |n: usize| swaps()[n..].to_vec();
    let n = swaps().len();
    // at no limit, nothing is asked, and it stays where it runs
    assert_eq!(off_limit(&a.s, &a.v, &cos(), false).unwrap(), OffLimit::default());
    // its screen shows a limit: the account it runs on is asked, which is full; it goes to the slot set for it (the
    // seat is on it already: that is no swap)
    let off = off_limit(&a.s, &a.v, &cos(), true).unwrap();
    assert_eq!(off.said.as_deref(), Some("asked 1 account about fable: 1 is full; asked 2 accounts about fable: 2 have room (for cos, whose screen shows a usage limit)"));
    let (why, p) = off.moved.unwrap();
    assert_eq!(why, "its account reached 100% of a usage window for fable");
    assert_eq!((p.slot, p.was, p.why), (Some(4), Some(2), format!("cos goes to slot 4, which was set for it; it ran on slot 2, which is full for fable until {}", until(Some(later)))));
    assert_eq!((cos().slot, cos().pinned, since(n)), (Some(4), true, vec![]));
    // The slot set for it is full as well: it goes where it would go if it started now, and is pinned no longer.
    // The swap event says that, with the slot it ran on.
    a.s.set_cfg("probe_fresh_s", "0").unwrap();
    a.v.put(4, "fable-full", "a4@example.com").unwrap();
    set(2, 4);
    let n = swaps().len();
    let (_, p) = off_limit(&a.s, &a.v, &cos(), true).unwrap().moved.unwrap();
    let line = format!("cos goes to slot 5 (wk 50%, wk fable 60%) and not to slot 4, which was set for it; it ran on slot 2, which is full for fable until {}; it was pinned to slot 4, and is not any more", until(Some(later)));
    assert_eq!((p.slot, p.why.as_str()), (Some(5), line.as_str()));
    assert_eq!((cos().slot, cos().pinned, since(n)), (Some(5), false, vec![line]));
    // the account it runs on gives no answer, and its screen shows a limit: it goes to the slot set for it
    a.account(3, Some("old"));
    set(3, 5);
    let (_, p) = off_limit(&a.s, &a.v, &cos(), true).unwrap().moved.unwrap();
    assert_eq!(p.why, "cos goes to slot 5, which was set for it; it ran on slot 3, which gave no answer");
    // every account is full, and the one it runs on resets first: it stays there, and is stuck
    a.s.set_off(3, true).unwrap();
    a.v.put(2, "week-full", "a2@example.com").unwrap();
    a.v.put(5, "fable-full", "a5@example.com").unwrap();
    set(2, 4);
    assert_eq!(off_limit(&a.s, &a.v, &cos(), true).unwrap().moved, None);
    assert_eq!((cos().slot, running_slot(&a.s, &cos()).unwrap(), cos().stuck.is_some()), (Some(2), Some(2), true));
    // a token store that cannot be read moves it nowhere
    set(2, 4);
    std::fs::write(&a.v.0, "not json").unwrap();
    let off = off_limit(&a.s, &a.v, &cos(), true).unwrap();
    assert!(off.moved.is_none() && off.said.as_deref().is_some_and(|x| x.starts_with("no account was asked: the token store cannot be read (")), "{off:?}");
    assert_eq!(cos().slot, Some(4));
    // without an open session, the slot it runs on is its seat's
    a.s.session_end("sid-cos").unwrap();
    assert_eq!(running_slot(&a.s, &cos()).unwrap(), Some(4));
    a.seat("cos", "fable", None, true);
    assert_eq!(running_slot(&a.s, &cos()).unwrap(), None);
}

#[test]
fn diwan_asks_the_account_a_node_runs_on_whatever_slot_was_set_for_it() {
    let a = asking();
    for slot in 0..4 {
        a.account(slot, Some("room"));
    }
    a.s.set_cfg("probe_every_s", "0").unwrap();
    running(&a, "cos", 1);
    a.s.seat_slot("cos", 3).unwrap();
    assert_eq!(sweep(&a.s, &a.v).unwrap().as_deref(), Some("asked 1 account about fable: 1 has room"));
    assert_eq!(asked_since(&a, 60.0), [(1, "fable".to_string())]);
}

#[test]
fn a_node_whose_account_gives_no_answer_is_moved_on_its_screen_as_before() {
    let a = asking();
    a.account(0, Some("old"));
    a.account(1, Some("old"));
    a.account(2, Some("old"));
    a.account(3, None);
    for slot in [1, 2, 3] {
        a.s.record_windows(slot, &[("seven_day".to_string(), Win { util: Some(10.0 * slot as f64), reset: None, status: None })].into_iter().collect(), "fable").unwrap();
    }
    a.seat("cos", "fable", Some(0), true);
    a.s.seat_pin("cos", true).unwrap();
    let cos = || a.s.seat("cos").unwrap().unwrap();
    // nothing on the screen: nothing to go by. Nor when what is on record says the account is full, and nobody
    // answers: it may go only to an account that answered with room, and none did
    assert_eq!(off_limit(&a.s, &a.v, &cos(), false).unwrap().moved, None);
    a.s.record_windows(0, &[("seven_day".to_string(), Win { util: Some(99.0), reset: None, status: None })].into_iter().collect(), "fable").unwrap();
    assert_eq!(off_limit(&a.s, &a.v, &cos(), false).unwrap().moved, None);
    assert_eq!((cos().slot, cos().pinned, a.said(0, "fable").map(|x| x.0)), (Some(0), true, Some(Said::Failed)));
    a.s.record_windows(0, &[("seven_day".to_string(), Win { util: Some(50.0), reset: None, status: None })].into_iter().collect(), "fable").unwrap();
    // the screen says it, and nobody answers: to the account with the most headroom on record that holds a token
    let (why, p) = off_limit(&a.s, &a.v, &cos(), true).unwrap().moved.unwrap();
    assert_eq!(why, "its screen shows a usage limit, and its account gave no answer");
    assert_eq!((p.slot, p.was, p.why.as_str()), (Some(1), Some(0), "cos goes to slot 1, by what was known before (wk 10%); it was on slot 0, which gave no answer"));
    assert_eq!((cos().slot, cos().pinned), (Some(1), false));
    // none with headroom on record: it stays
    for slot in [0, 2] {
        a.s.record_windows(slot, &[("seven_day".to_string(), Win { util: Some(90.0), reset: None, status: None })].into_iter().collect(), "fable").unwrap();
    }
    a.age(1e6);
    assert_eq!(off_limit(&a.s, &a.v, &cos(), true).unwrap().moved, None);
    // a node on the saved login: nothing to ask there
    a.seat("cos", "fable", None, true);
    a.s.record_windows(1, &[("seven_day".to_string(), Win { util: Some(10.0), reset: None, status: None })].into_iter().collect(), "fable").unwrap();
    assert_eq!(off_limit(&a.s, &a.v, &cos(), true).unwrap().moved.map(|x| x.1.slot), Some(Some(1)));
}

fn week(a: &Asking, slot: i64, util: f64) {
    a.s.record_windows(slot, &[("seven_day".to_string(), Win { util: Some(util), reset: None, status: None })].into_iter().collect(), "fable").unwrap();
}

fn notice(name: &str, resets: &str) -> LimitNotice {
    LimitNotice { name: Some(name.to_string()).filter(|x| !x.is_empty()), resets: Some(resets.to_string()).filter(|x| !x.is_empty()) }
}

/// what stands on an account's record as kfk's own mark for a family: how long from now
fn marked(a: &Asking, slot: i64, family: &str) -> Option<f64> {
    let w = a.s.account(slot).unwrap().unwrap().wins.get(&format!("blocked@{family}")).cloned()?;
    assert_eq!((w.util, w.status.as_deref()), (Some(100.0), Some("rejected")));
    Some(w.reset.unwrap() - kfk_util::now())
}

#[test]
fn an_account_that_gives_no_answer_is_full_by_what_the_screen_of_its_node_says() {
    let a = asking();
    a.account(0, Some("old"));
    a.account(1, Some("old"));
    week(&a, 0, 40.0);
    week(&a, 1, 50.0);
    a.seat("cos", "fable", Some(0), true);
    let cos = || a.s.seat("cos").unwrap().unwrap();
    // the round of diwan: the account is asked, and gives no answer; cos leaves it, and it is marked until the reset
    // that the screen names
    let end = (kfk_util::now() / 60.0).floor() * 60.0 + 2.0 * 86400.0;
    let said = notice("Fable", &kfk_util::stamp(end, "%b %-d, %Y at %-I:%M%P (Asia/Tokyo)"));
    let round = |said: &LimitNotice| {
        let (t, seat) = (kfk_util::now(), cos());
        let run = running_slot(&a.s, &seat).unwrap();
        let moved = off_limit(&a.s, &a.v, &seat, true).unwrap().moved.map(|x| x.1.slot);
        (moved, mark_full(&a.s, &seat, run, said, t).unwrap())
    };
    let (moved, line) = round(&said);
    assert_eq!(moved, Some(Some(1)));
    assert_eq!(line, Some(format!("slot 0 is left alone for fable until {}: cos is at a limit there, and the account gave no answer", until(Some(end)))));
    assert!((marked(&a, 0, "fable").unwrap() - 2.0 * 86400.0).abs() < 120.0);
    // so no agent on fable goes there; one on another model does
    let pick = |model: &str| a.s.pick_slot(model, &[], 97.0, &Default::default()).unwrap();
    assert_eq!((pick("fable"), pick("opus")), (Some(1), Some(0)));
    // The other account is at that limit too: cos is not sent back, and stays (without the mark it went to and fro).
    // Where the screen names no time, or one that cannot be read, the mark stands for a quarter of an hour.
    for resets in ["", "soon"] {
        a.s.c.execute("update accounts set windows='{}' where slot=1", []).unwrap();
        week(&a, 1, 50.0);
        assert_eq!(round(&notice("weekly", resets)).0, None);
        assert!((marked(&a, 1, "fable").unwrap() - 900.0).abs() < 60.0);
    }
    assert_eq!(cos().slot, Some(1));
    // Another node on slot 0 shows a limit and no time: the end that was read stands
    a.seat("o1", "fable", Some(0), true);
    a.age(61.0);
    let (t, o1) = (kfk_util::now(), a.s.seat("o1").unwrap().unwrap());
    off_limit(&a.s, &a.v, &o1, true).unwrap();
    let line = mark_full(&a.s, &o1, Some(0), &LimitNotice::default(), t).unwrap();
    assert_eq!(line, Some(format!("slot 0 is left alone for fable until {}: o1 is at a limit there, and the account gave no answer", until(Some(end)))));
    assert!((marked(&a, 0, "fable").unwrap() - 2.0 * 86400.0).abs() < 120.0);
    // An answer about the family takes the mark off, one about another does not
    a.v.put(0, "room", "a0@example.com").unwrap();
    check_model(&a.s, &a.v, &[0], "opus").unwrap();
    assert!(marked(&a, 0, "fable").is_some());
    check_model(&a.s, &a.v, &[0], "fable").unwrap();
    assert_eq!(marked(&a, 0, "fable"), None);
}

#[test]
fn only_an_account_that_was_asked_and_said_nothing_is_marked_by_a_screen() {
    let a = asking();
    for (slot, tok) in [(0, Some("room")), (1, Some("fable-full")), (2, Some("bad")), (3, Some("old")), (4, None)] {
        a.account(slot, tok);
    }
    let fable = notice("Fable", "");
    let round = |slot: Option<i64>, said: &LimitNotice| {
        a.seat("cos", "fable", slot, true);
        let (t, seat) = (kfk_util::now(), a.s.seat("cos").unwrap().unwrap());
        off_limit(&a.s, &a.v, &seat, true).unwrap();
        mark_full(&a.s, &seat, slot, said, t).unwrap().is_some()
    };
    // it answered that it has room, or that it is full; its token was refused
    assert_eq!([0, 1, 2].map(|slot| round(Some(slot), &fable)), [false, false, false]);
    // the saved login, which diwan asks nothing, and a slot that holds no account
    assert_eq!([None, Some(9)].map(|slot| round(slot, &fable)), [false, false]);
    // the notice is about another family than the node's: the account was not asked about that one
    assert!(!round(Some(3), &notice("Opus", "")));
    assert!(a.s.pool().unwrap().iter().all(|x| !x.wins.keys().any(|k| k.starts_with("blocked"))));
    // it was asked, but not in this round
    let seat = a.s.seat("cos").unwrap().unwrap();
    assert_eq!(mark_full(&a.s, &seat, Some(3), &fable, kfk_util::now() + 60.0).unwrap(), None);
    // it was, and the limit was on the screen before: a time without a date may be that of yesterday
    let noted = kfk_store::Seat { note: Wait::Limit.note().into(), ..seat };
    assert_eq!(mark_full(&a.s, &noted, Some(3), &fable, 0.0).unwrap(), None);
    // a limit that names no family ("weekly") is one of every model, the node's too
    for said in [&fable, &notice("weekly", ""), &notice("", "")] {
        a.age(61.0);
        assert!(round(Some(3), said), "{said:?}");
    }
    assert!(marked(&a, 3, "fable").is_some() && marked(&a, 3, "opus").is_none());
    // The mark goes on the account that the node ran on and that was asked: not on the slot set for its next start, nor
    // on the one it is moved to by hand meanwhile
    let unmarked = || a.s.c.execute("update accounts set windows='{}'", []).unwrap();
    unmarked();
    a.age(61.0);
    running(&a, "cos", 3);
    a.s.seat_slot("cos", 0).unwrap();
    let (t, seat) = (kfk_util::now(), a.s.seat("cos").unwrap().unwrap());
    let run = running_slot(&a.s, &seat).unwrap();
    off_limit(&a.s, &a.v, &seat, true).unwrap();
    a.account(5, Some("old"));
    check_model(&a.s, &a.v, &[5], "fable").unwrap();
    a.s.session_open("sid-cos", "cos", "cos", 5, "fable", "high").unwrap();
    assert!(mark_full(&a.s, &seat, run, &fable, t).unwrap().unwrap().starts_with("slot 3 is left alone for fable until "));
    assert!(marked(&a, 3, "fable").is_some() && marked(&a, 5, "fable").is_none());
}

#[test]
fn a_node_is_moved_on_its_screen_alone_only_when_no_account_has_answered() {
    let a = asking();
    a.account(0, Some("old"));
    a.account(1, Some("bad"));
    a.account(2, Some("fable-full"));
    a.account(3, Some("old"));
    // what is on record of slots 1 and 3 says they have much room: of slot 1, from before its token was refused
    for (slot, u) in [(1, 10.0), (3, 20.0)] {
        a.s.record_windows(slot, &[("seven_day".to_string(), Win { util: Some(u), reset: None, status: None })].into_iter().collect(), "fable").unwrap();
    }
    a.seat("cos", "fable", Some(0), true);
    let cos = || a.s.seat("cos").unwrap().unwrap();
    // Its own account gives no answer, nor does slot 3; slot 1 says that its token is refused, and slot 2 that it
    // is full for fable. An account has answered, and none with room: it stays, whatever is on record of slot 3.
    let off = off_limit(&a.s, &a.v, &cos(), true).unwrap();
    let said = "asked 1 account about fable: 1 gave no answer (error: unknown option '--tools'); asked 3 accounts about fable: 1 is full, 1 needs a sign-in, 1 gave no answer (error: unknown option '--tools') (for cos, whose screen shows a usage limit)";
    assert_eq!(off, OffLimit { said: Some(said.into()), moved: None });
    assert_eq!([0, 1, 2, 3].map(|n| a.said(n, "fable").map(|x| x.0)), [Some(Said::Failed), Some(Said::Auth), Some(Said::Full), Some(Said::Failed)]);
    assert_eq!(cos().slot, Some(0));
    // Without slot 2 nobody has answered with room or full. Without slot 3 as well, what is left by what is on
    // record is slot 1, whose token was refused a moment ago: it goes nowhere near that.
    a.s.set_off(2, true).unwrap();
    a.s.set_off(3, true).unwrap();
    a.age(61.0);
    assert_eq!(off_limit(&a.s, &a.v, &cos(), true).unwrap().moved, None);
    assert_eq!(cos().slot, Some(0));
    // with slot 3: there, by what is on record of it
    a.s.set_off(3, false).unwrap();
    a.age(61.0);
    let (_, p) = off_limit(&a.s, &a.v, &cos(), true).unwrap().moved.unwrap();
    assert_eq!((p.slot, p.why.as_str()), (Some(3), "cos goes to slot 3, by what was known before (wk 20%); it was on slot 0, which gave no answer"));
}

#[test]
fn kfk_check_asks_on_a_model_and_says_each_answer() {
    let a = asking();
    let (_, later, _) = resets();
    for (slot, tok) in [(0, Some("room")), (1, Some("fable-full")), (2, Some("bad")), (3, Some("old")), (4, None), (5, Some("unread"))] {
        a.account(slot, tok);
    }
    let said = check_model(&a.s, &a.v, &[0, 1, 2, 3, 4, 5, LOGIN], "fable").unwrap();
    assert_eq!(
        said,
        [
            ("slot 0: ok | wk 29%, wk fable 32%".to_string(), true),
            (format!("slot 1: full for fable until {}", until(Some(later))), false),
            ("slot 2: REJECTED (mint again: kfk auth 2)".to_string(), false),
            ("slot 3: call failed (error: unknown option '--tools')".to_string(), false),
            ("slot 4: not asked: it holds no token (kfk auth 4)".to_string(), false),
            // (a token that was handed over and not read was refused by nobody: that says nothing of the account)
            ("slot 5: call failed (Claude Code sent no request: it did not read the token it was given (Not logged in · Please run /login))".to_string(), false),
            ("slot login: ok | wk 29%, wk fable 32%".to_string(), true),
        ]
    );
    // the answers are on record, under the model's family
    assert_eq!([0, 1, 2, 3, 5].map(|n| a.said(n, "fable").map(|x| x.0)), [Some(Said::Ok), Some(Said::Full), Some(Said::Auth), Some(Said::Failed), Some(Said::Failed)]);
    // The login Claude Code has is handed no token: the same words from it say that it is not signed in, and the
    // line gives them, which name what to do (kfk has no slot to sign that login in).
    std::fs::write(format!("{}/signed-out", a.s.kh), include_str!("../../kfk-stream/tests/recorded/not-signed-in.jsonl")).unwrap();
    assert_eq!(check_model(&a.s, &a.v, &[LOGIN], "fable").unwrap(), [("slot login: REJECTED (Not logged in · Please run /login)".to_string(), false)]);
    std::fs::remove_file(format!("{}/signed-out", a.s.kh)).unwrap();
    assert_eq!(check_model(&a.s, &a.v, &[1], "opus").unwrap(), [("slot 1: ok | wk 62%".to_string(), true)]);
    // a full answer that names no window says no time
    std::fs::write(&a.v.0, "not json").unwrap();
    let said = check_model(&a.s, &a.v, &[0], "fable").unwrap();
    assert!(said[0].0.starts_with("slot 0: not asked: the token store cannot be read (") && !said[0].1, "{said:?}");
}

#[test]
fn accounts_that_were_not_asked_in_time_are_not_put_on_record_and_are_asked_the_next_time() {
    let a = asking();
    for slot in 0..9 {
        a.account(slot, Some("slow"));
    }
    a.account(9, Some("room"));
    let all = Duration::from_secs(2);
    // Eight at a time, and two seconds for all of them: eight are asked and give no answer in that time; the turn
    // of the last two does not come. Nothing is known of those two, not even that they gave no answer.
    let said = check_model_within(&a.s, &a.v, &(0..10).collect::<Vec<_>>(), "fable", all).unwrap();
    assert_eq!(said[0], ("slot 0: call failed (no answer before the 2s for all the questions together were over)".to_string(), false));
    assert_eq!(said[8..], [("slot 8: not asked: the 2s for all the questions together were over".to_string(), false), ("slot 9: not asked: the 2s for all the questions together were over".to_string(), false)]);
    assert_eq!((a.said(7, "fable").map(|x| x.0), a.said(8, "fable"), a.said(9, "fable")), (Some(Said::Failed), None, None));
    // so the next round asks them, and only them
    let w = warm_within(&a.s, &a.v, &["fable"], 600.0, all).unwrap();
    assert_eq!(w.lines(), ["asked 2 accounts about fable: 1 has room, 1 gave no answer (no answer before the 2s for all the questions together were over)"]);
    // all of them again: the two that are not asked are not counted as asked, and what was known of them stays
    a.age(1e6);
    let w = warm_within(&a.s, &a.v, &["fable"], 600.0, all).unwrap();
    assert_eq!(w.lines(), ["asked 8 accounts about fable: 8 gave no answer (no answer before the 2s for all the questions together were over); 2 were not asked (the 2s for all the questions together were over)"]);
    assert!(a.said(9, "fable").is_some_and(|x| x.0 == Said::Ok && x.1 > 1e5) && a.said(0, "fable").is_some_and(|x| x.1 < 60.0));
    let w = warm_within(&a.s, &a.v, &["fable"], 600.0, all).unwrap();
    assert_eq!(w.fams.iter().map(|x| (x.asked, x.unasked)).collect::<Vec<_>>(), [(2, 0)]);
    assert!(a.said(9, "fable").is_some_and(|x| x.1 < 60.0));
}

#[test]
fn what_was_asked_is_said_in_a_line() {
    let x = Asked { fam: "fable".into(), asked: 3, room: 2, full: 1, ..Default::default() };
    assert_eq!(x.line(), "asked 3 accounts about fable: 2 have room, 1 is full");
    let x = Asked { asked: 1, failed: 1, why: "no answer in 30s".into(), unasked: 1, late: "the 60s for all the questions together were over".into(), ..x };
    assert_eq!(x.line(), "asked 1 account about fable: 2 have room, 1 is full, 1 gave no answer (no answer in 30s); 1 was not asked (the 60s for all the questions together were over)");
    // none was put, as the time for all of them was over before any turn came
    let x = Asked { fam: "opus".into(), unasked: 2, late: "the 60s for all the questions together were over".into(), ..Default::default() };
    assert_eq!(x.line(), "asked 0 accounts about opus; 2 were not asked (the 60s for all the questions together were over)");
}

#[test]
fn after_an_upgrade_each_seat_keeps_its_slot_until_an_account_answers() {
    let a = asking();
    // the two tables as v0.0.15 makes them, and rows as it writes them: cos on slot 0, which is full for fable
    let d = std::env::temp_dir().join(format!("kfk-released-{}", uuid::Uuid::new_v4().simple()));
    std::fs::create_dir_all(&d).unwrap();
    let made = std::process::Command::new("sqlite3")
        .arg(d.join("kfk.db"))
        .arg(
            "create table accounts(slot integer primary key, label text, minted text, off integer default 0, windows text default '{}', asof real);
            create table seats(seat text primary key, role text, slot integer, sid text, pid integer, since real, ctx integer, model text default '', effort text default '', state text default 'stopped', restarts text default '[]', idle_since real, note text default '');
            insert into accounts(slot,label,minted) values(0,'a@example.com','2026-11-22'),(1,'b@example.com','2026-11-22');
            insert into seats(seat,role,model,effort,slot,sid) values('cos','cos','fable','high',0,'sid-cos'),('o1','orch','opus','high',1,null);",
        )
        .status()
        .unwrap();
    assert!(made.success());
    let s = kfk_store::Store::open(d.to_str().unwrap()).unwrap();
    let v = kfk_token::FileVault(format!("{}/tok.json", s.kh));
    for slot in [0, 1] {
        v.put(slot, "old", "a@example.com").unwrap();
    }
    // no account answers: each seat stays where it was, and nobody is pinned
    for (name, slot) in [("cos", 0), ("o1", 1)] {
        let p = place(&s, &v, name, None).unwrap();
        assert_eq!((p.slot, p.moved(), p.tier), (Some(slot), false, Some(Tier::Unread)), "{name}");
        assert!(!s.seat(name).unwrap().unwrap().pinned);
    }
    // then they do: cos leaves the account that is full for fable, and the orchestrator, on opus, has no reason to
    v.put(0, "fable-full", "a@example.com").unwrap();
    v.put(1, "room", "b@example.com").unwrap();
    s.set_cfg("probe_fresh_s", "0").unwrap();
    assert_eq!(place(&s, &v, "cos", None).unwrap().slot, Some(1));
    assert_eq!(place(&s, &v, "o1", None).unwrap().why, "o1 stays on slot 1 (wk 29%)");
    drop(a);
}

/// A node at its limit, and no account that is on holds a token: there is no place for it. That is said once, and the
/// seat is marked, so that its owner hears of it; an account that is signed in, or turned on, takes the mark off.
#[test]
fn a_node_at_its_limit_is_stuck_where_no_account_holds_a_token_until_one_is_signed_in() {
    // the account it runs on was removed; or another was set for its next start; or it is on its own as before
    for (state, whose) in [("removed", "kfk auth 1"), ("set", "kfk auth 1"), ("own", "kfk auth <slot>: 0, 1")] {
        let a = asking();
        a.account(0, None);
        a.account(1, None);
        running(&a, "cos", 0);
        if state == "removed" {
            a.s.del_account(0).unwrap();
        } else if state == "set" {
            a.s.set_off(0, true).unwrap();
            a.s.seat_slot("cos", 1).unwrap();
        }
        let cos = || a.s.seat("cos").unwrap().unwrap();
        let off = off_limit(&a.s, &a.v, &cos(), true).unwrap();
        assert_eq!((off.said, off.moved), (Some(format!("no account that is on holds a token ({whose}); cos stays on slot 0 (for cos, whose screen shows a usage limit)")), None), "{state}");
        assert!(cos().stuck.is_some(), "{state}");
        a.s.seat_note("cos", Wait::Limit.note()).unwrap();
        assert_eq!(off_limit(&a.s, &a.v, &cos(), true).unwrap(), OffLimit::default(), "{state}: said once");
        // (off and on again is a reason to look again, as a sign-in is)
        a.s.set_off(1, true).unwrap();
        assert!(cos().stuck.is_some(), "{state}");
        a.s.set_off(1, false).unwrap();
        assert!(cos().stuck.is_none(), "{state}");
        a.s.seat_stuck("cos", Some(kfk_util::now())).unwrap();
        a.account(1, Some("room"));
        let moved = off_limit(&a.s, &a.v, &cos(), true).unwrap().moved;
        assert_eq!(moved.map(|x| x.1.slot), Some(Some(1)), "{state}");
    }
    // a store that cannot be read says nothing of the accounts: no mark, so that it is looked at again at once
    let a = asking();
    a.account(0, Some("fable-full"));
    a.account(1, Some("room"));
    running(&a, "cos", 0);
    std::fs::write(&a.v.0, "not json").unwrap();
    assert_eq!(off_limit(&a.s, &a.v, &a.s.seat("cos").unwrap().unwrap(), true).unwrap().moved, None);
    assert!(a.s.seat("cos").unwrap().unwrap().stuck.is_none());
}

/// An account whose entry is an API key, not a token, is asked nothing (a question on it would be paid), and is no
/// place for a node: not when the others are looked through, and not when one is chosen by what was known before.
#[test]
fn an_account_that_holds_an_api_key_is_asked_nothing_and_is_no_place_for_a_node() {
    let a = asking();
    let key = format!("{}{}", kfk_token::KEY_PREFIX, "k".repeat(95));
    a.account(0, Some("fable-full"));
    a.account(1, Some(&key));
    running(&a, "cos", 0);
    let cos = || a.s.seat("cos").unwrap().unwrap();
    warm(&a.s, &a.v, &["fable"], 0.0).unwrap();
    sweep(&a.s, &a.v).unwrap();
    let said = check_model(&a.s, &a.v, &[1, 0], "fable").unwrap();
    assert_eq!((said[0].0.as_str(), said[1].0.starts_with("slot 0: full for fable")), ("slot 1: not asked: it holds no token (kfk auth 1)", true));
    assert!(a.said(1, "fable").is_none() && a.said(0, "fable").is_some());
    // it is no other account that could still say how it stands: the node has no place, and is marked so
    assert_eq!(off_limit(&a.s, &a.v, &cos(), true).unwrap().moved, None);
    assert!(cos().stuck.is_some());
    // where nobody answers, a node goes by what was known before: to the account with a token, not to the emptier one
    a.account(0, Some("old"));
    a.account(2, Some("old"));
    for (slot, util) in [(1, 1.0), (2, 20.0)] {
        a.s.record_windows(slot, &[("seven_day".to_string(), Win { util: Some(util), reset: None, status: None })].into_iter().collect(), "fable").unwrap();
    }
    assert_eq!(off_limit(&a.s, &a.v, &cos(), true).unwrap().moved.map(|x| x.1.slot), Some(Some(2)));
}

/// An account on an API key is asked nothing by the keeper, also where a token is kept for it: not before a node is
/// placed, not in its rounds, and not for a node that is at its limit and has nowhere else to go; with its owner's yes
/// to paying for agents on it and without.
#[test]
fn an_account_on_an_api_key_is_asked_nothing_and_no_node_is_moved_to_it() {
    for yes in [false, true] {
        let a = asking();
        a.account(0, Some("fable-full"));
        a.account(1, Some("ok"));
        a.s.c.execute("update accounts set kind='key', off=0 where slot=1", []).unwrap();
        assert!(!yes || a.s.pay(1, 20.0, "https://api.anthropic.com").unwrap());
        running(&a, "cos", 0);
        warm(&a.s, &a.v, &["fable"], 0.0).unwrap();
        sweep(&a.s, &a.v).unwrap();
        assert!(a.said(1, "fable").is_none() && a.said(0, "fable").is_some());
        let cos = || a.s.seat("cos").unwrap().unwrap();
        assert_eq!(off_limit(&a.s, &a.v, &cos(), true).unwrap().moved, None);
        assert!(cos().stuck.is_some() && a.said(1, "fable").is_none());
    }
}
