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
    assert!(p.known && p.unreadable.is_none());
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
    assert!(!p.known && p.unreadable.is_none());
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
    assert_eq!((p.slot, p.moved(), p.tier, p.why.as_str()), (Some(0), false, Some(Tier::SignIn), "every account's token was refused (kfk auth 0,1); cos stays on slot 0"));
    a.seat("cos", "fable", None, false);
    assert_eq!(place(&a.s, &a.v, "cos", None).unwrap().why, "every account's token was refused (kfk auth 0,1); cos goes to slot 0, by what was known before (nothing known yet)");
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
fn without_an_account_that_holds_a_token_a_seat_is_placed_as_before() {
    let a = asking();
    // an empty pool: the saved login, which is nothing to tell the owner of
    a.seat("cos", "fable", None, false);
    let p = place(&a.s, &a.v, "cos", None).unwrap();
    assert_eq!((p.slot, p.was, p.tier, p.note, p.why.as_str()), (Some(LOGIN), None, None, false, "no account in the pool is on and holds a token; cos goes to the saved login"));
    assert_eq!(place(&a.s, &a.v, "cos", None).unwrap().why, "no account in the pool is on and holds a token; cos stays on the saved login");
    // accounts, none of them on and with a token: that is said
    a.account(0, None);
    a.account(1, Some("room"));
    a.s.set_off(1, true).unwrap();
    let p = place(&a.s, &a.v, "cos", None).unwrap();
    assert!(p.note && p.why.starts_with("no account in the pool is on and holds a token; cos "), "{p:?}");
    // to leave the account it is on, there has to be another; a seat whose account was removed gets one
    a.seat("cos", "fable", Some(0), false);
    let p = place(&a.s, &a.v, "cos", Some(Tier::Unread)).unwrap();
    assert_eq!((p.slot, p.why.as_str()), (Some(0), "no other account is on and holds a token; cos stays on slot 0"));
    a.seat("cos", "fable", Some(7), false);
    assert_eq!(place(&a.s, &a.v, "cos", Some(Tier::Unread)).unwrap().slot, Some(0));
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
    assert_eq!(p.unreadable.map(|e| format!("the token store cannot be read ({e}); cos stays on slot 0")), Some(p.why));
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
    a.v.del(3);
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
    // nothing on the screen, and nothing on record that says the account is full: nobody is asked
    assert_eq!(off_limit(&a.s, &a.v, &cos(), false).unwrap().moved, None);
    assert_eq!(a.said(0, "fable"), None);
    // the screen says it, and the account, asked, says it has room: the node is not moved (it may quote the words);
    // what was asked is said, for diwan's log
    assert_eq!(off_limit(&a.s, &a.v, &cos(), true).unwrap(), OffLimit { said: Some("asked 1 account about fable: 1 has room (for cos, whose screen shows a usage limit)".into()), moved: None });
    assert_eq!(a.said(0, "fable").map(|x| x.0), Some(Said::Ok));
    // within a minute of that answer it is not asked again, and there is nothing to say
    assert_eq!(off_limit(&a.s, &a.v, &cos(), true).unwrap(), OffLimit::default());
    // the limit was on the screen in the round before too (a question nobody has answered): its account, which said
    // it has room, is not asked again a minute later, only once its answer is older than probe_fresh_s
    a.s.seat_note("cos", Wait::Limit.note()).unwrap();
    a.age(61.0);
    assert_eq!(off_limit(&a.s, &a.v, &cos(), true).unwrap(), OffLimit::default());
    a.age(540.0);
    assert_eq!(off_limit(&a.s, &a.v, &cos(), true).unwrap().said.as_deref(), Some("asked 1 account about fable: 1 has room (for cos, whose screen shows a usage limit)"));
    // (one that is on the screen for the first time is asked about at once, as above)
    a.s.seat_note("cos", "").unwrap();
    a.age(61.0);
    assert_eq!(off_limit(&a.s, &a.v, &cos(), true).unwrap().said.as_deref(), Some("asked 1 account about fable: 1 has room (for cos, whose screen shows a usage limit)"));
    // what is on record says it is full (a node's status line), and the account says otherwise
    a.s.record_windows(0, &[("seven_day".to_string(), Win { util: Some(99.0), reset: None, status: None })].into_iter().collect(), "fable").unwrap();
    a.age(61.0);
    assert_eq!(off_limit(&a.s, &a.v, &cos(), false).unwrap().said.as_deref(), Some("asked 1 account about fable: 1 has room (for cos, whose account is at the limit for nodes by what is on record)"));
    assert_eq!(a.said(0, "fable").map(|x| x.0), Some(Said::Ok));
    // the account becomes full for fable: an answer younger than a minute is taken as it is
    a.v.put(0, "fable-full", "a0@example.com").unwrap();
    assert_eq!(off_limit(&a.s, &a.v, &cos(), true).unwrap().moved, None);
    a.age(61.0);
    let off = off_limit(&a.s, &a.v, &cos(), true).unwrap();
    // (its own account first; then the others, of which one has room)
    assert_eq!(off.said.as_deref(), Some("asked 1 account about fable: 1 is full; asked 1 account about fable: 1 has room (for cos, whose screen shows a usage limit)"));
    let (why, p) = off.moved.unwrap();
    assert_eq!(why, "its account reached 100% of a usage window for fable");
    assert_eq!((p.slot, p.why), (Some(1), format!("cos goes to slot 1 (wk 29%, wk fable 32%); it was on slot 0, which is full for fable until {}", until(Some(later)))));
    // full, and no other account has room: it stays
    a.v.put(1, "fable-full", "a1@example.com").unwrap();
    a.age(1e6);
    assert_eq!(off_limit(&a.s, &a.v, &cos(), false).unwrap().moved, None);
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
    for (slot, tok) in [(0, Some("room")), (1, Some("fable-full")), (2, Some("bad")), (3, Some("old")), (4, None)] {
        a.account(slot, tok);
    }
    let said = check_model(&a.s, &a.v, &[0, 1, 2, 3, 4, LOGIN], "fable").unwrap();
    assert_eq!(
        said,
        [
            ("slot 0: ok | wk 29%, wk fable 32%".to_string(), true),
            (format!("slot 1: full for fable until {}", until(Some(later))), false),
            ("slot 2: REJECTED (mint again: kfk auth 2)".to_string(), false),
            ("slot 3: call failed (error: unknown option '--tools')".to_string(), false),
            ("slot 4: not asked: it holds no token (kfk auth 4)".to_string(), false),
            ("slot login: ok | wk 29%, wk fable 32%".to_string(), true),
        ]
    );
    // the answers are on record, under the model's family
    assert_eq!([0, 1, 2, 3].map(|n| a.said(n, "fable").map(|x| x.0)), [Some(Said::Ok), Some(Said::Full), Some(Said::Auth), Some(Said::Failed)]);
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
