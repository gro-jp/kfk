mod common;
use common::*;

fn node(s: &Store) -> Seat {
    s.put_seat("o1", "orch", "opus", "high").unwrap();
    s.seat_started("o1", "A", 1).unwrap();
    s.seat("o1").unwrap().unwrap()
}

#[test]
fn a_session_that_starts_has_nothing_counted_against_it_and_one_taken_up_again_keeps_what_it_had() {
    let s = temp();
    let o = node(&s);
    assert_eq!((o.compactions, o.renew, o.renew_why, o.handoff.as_str(), o.handoff_at, o.said.as_str(), o.said_at), (0, stage::NONE, None, "", None, "", None));
    assert_eq!((o.told.as_str(), o.told_at), ("", None));
    assert_eq!(s.seat_compacted("o1", false).unwrap(), 1);
    assert_eq!(s.seat_compacted("o1", false).unwrap(), 2);
    assert!(s.seat_compacted("o9", false).is_err()); // no such seat
    s.seat_renew("o1", stage::ASKED, Some("its context had reached 123k")).unwrap();
    s.seat_renew("o1", stage::READY, None).unwrap(); // (the reason stays when none is given)
    let had = |s: &Store| s.seat("o1").unwrap().map(|o| (o.compactions, o.renew, o.renew_why)).unwrap();
    assert_eq!(had(&s), (2, stage::READY, Some("its context had reached 123k".to_string())));
    // a turn of its node begins or ends: what it was compacted up to here is not the next turn's
    assert_eq!(s.seat("o1").unwrap().unwrap().compactions_seen, 0);
    s.seat_turn("o1").unwrap();
    s.seat_compacted("o1", false).unwrap();
    let o = s.seat("o1").unwrap().unwrap();
    assert_eq!((o.compactions, o.compactions_seen), (3, 2));
    // the node is started again on the same session: it is the session it was
    s.seat_started("o1", "A", 2).unwrap();
    assert_eq!(had(&s), (3, stage::READY, Some("its context had reached 123k".to_string())));
    assert_eq!(s.seat("o1").unwrap().unwrap().compactions_seen, 2);
    // but one that was asked for its hand-off is asked again: the turn it was asked in was cut short
    s.seat_renew("o1", stage::ASKED, None).unwrap();
    s.seat_started("o1", "A", 2).unwrap();
    assert_eq!(had(&s), (3, stage::DUE, Some("its context had reached 123k".to_string())));
    // on another session: nothing is counted against that one
    s.seat_started("o1", "B", 3).unwrap();
    assert_eq!(had(&s), (0, stage::NONE, None));
    assert_eq!(s.seat("o1").unwrap().unwrap().compactions_seen, 0);
}

#[test]
fn a_hand_off_is_an_older_one_once_a_session_was_replaced_that_wrote_none() {
    let s = temp();
    node(&s);
    let old = |s: &Store| s.seat("o1").unwrap().map(|o| (o.handoff, o.handoff_old)).unwrap();
    // written in the session that goes: it is that session's
    s.seat_handoff("o1", "from A", Some("x")).unwrap();
    s.seat_renewed("o1", "its context had reached 130k").unwrap();
    assert_eq!(old(&s), ("from A".to_string(), false));
    // (a seat without a session has none that goes: nothing changes)
    s.seat_renewed("o1", "again").unwrap();
    assert_eq!(old(&s), ("from A".to_string(), false));
    // the next session is replaced without having written one: what is on record is from before it
    s.seat_started("o1", "B", 2).unwrap();
    assert_eq!(old(&s), ("from A".to_string(), false));
    s.seat_renewed("o1", "it had been compacted 3 times in one turn, which had not ended").unwrap();
    assert_eq!(old(&s), ("from A".to_string(), true));
    // and stays so through sessions that write none, until one is written
    s.seat_started("o1", "C", 3).unwrap();
    s.seat_started("o1", "D", 4).unwrap(); // (a session that starts in place of another, with no word of why)
    assert_eq!(old(&s), ("from A".to_string(), true));
    s.seat_handoff("o1", "from D", None).unwrap();
    assert_eq!(old(&s), ("from D".to_string(), false));
    s.seat_started("o1", "D", 5).unwrap(); // (the same session, taken up again)
    s.seat_started("o1", "E", 6).unwrap();
    assert_eq!(old(&s), ("from D".to_string(), false));
    s.seat_started("o1", "F", 7).unwrap();
    assert_eq!(old(&s), ("from D".to_string(), true));
    // one that was written for a seat while it had no session is the next session's to read, and an older one
    // when that session goes without one of its own
    s.seat_renewed("o1", "x").unwrap();
    s.seat_handoff("o1", "written by hand", None).unwrap();
    s.seat_started("o1", "G", 8).unwrap();
    assert_eq!(old(&s), ("written by hand".to_string(), false));
    s.seat_renewed("o1", "x").unwrap();
    assert_eq!(old(&s), ("written by hand".to_string(), true));
    // a seat that is given to a node with other work has none, old or not
    s.seat_forget("o1").unwrap();
    assert_eq!(old(&s), (String::new(), false));
}

#[test]
fn a_session_whose_turn_had_ended_is_given_up_only_while_that_still_holds() {
    let s = temp();
    node(&s);
    s.seat_ctx("o1", 130_000, 0, 0).unwrap();
    s.seat_renew("o1", stage::READY, Some("its context had reached 130k")).unwrap();
    // a turn began in the node since it was looked at: nothing is changed
    s.seat_renew("o1", stage::ASKED, None).unwrap();
    assert!(!s.seat_renewed_from("o1", "its context had reached 130k", stage::READY).unwrap());
    let o = s.seat("o1").unwrap().unwrap();
    assert_eq!((o.sid.as_deref(), o.ctx, o.renew), (Some("A"), Some(130_000), stage::ASKED));
    // its turn has ended again: given up
    s.seat_renew("o1", stage::READY, None).unwrap();
    assert!(s.seat_renewed_from("o1", "its context had reached 130k", stage::READY).unwrap());
    let o = s.seat("o1").unwrap().unwrap();
    assert_eq!((o.sid, o.ctx, o.renew, o.renew_why.as_deref()), (None, None, stage::NONE, Some("its context had reached 130k")));
    assert!(!s.seat_renewed_from("o9", "x", stage::NONE).unwrap()); // no such seat
}

#[test]
fn a_hand_off_is_kept_and_ends_a_session_that_is_due_for_a_new_one() {
    let s = temp();
    node(&s);
    // written for the seat by someone else, or by a node whose session is small: kept, and the session goes on
    s.seat_handoff("o1", "M-1 waits for T-4", None).unwrap();
    let o = s.seat("o1").unwrap().unwrap();
    assert_eq!((o.handoff.as_str(), o.renew, o.renew_why), ("M-1 waits for T-4", stage::NONE, None));
    assert!(kfk_util::now() - o.handoff_at.unwrap() < 5.0);
    // written by the node itself in a session that has grown: the session ends with the turn, for that reason, and
    // the text takes the place of the one before
    s.seat_handoff("o1", "M-1: merge kfk/T4", Some("its context had reached 130k")).unwrap();
    let o = s.seat("o1").unwrap().unwrap();
    assert_eq!((o.handoff.as_str(), o.renew, o.renew_why.as_deref()), ("M-1: merge kfk/T4", stage::HANDED, Some("its context had reached 130k")));
    // a reason on record already stays, and so does a session whose turn has ended already
    s.seat_renew("o1", stage::ASKED, Some("asked for with kfk fresh")).unwrap();
    s.seat_handoff("o1", "again", Some("another reason")).unwrap();
    let o = s.seat("o1").unwrap().unwrap();
    assert_eq!((o.renew, o.renew_why.as_deref()), (stage::HANDED, Some("asked for with kfk fresh")));
    s.seat_renew("o1", stage::READY, None).unwrap();
    s.seat_handoff("o1", "once more", Some("another reason")).unwrap();
    assert_eq!(s.seat("o1").unwrap().unwrap().renew, stage::READY);
    // what it said last, and what it was told last, are kept short
    s.seat_said("o1", &"x".repeat(SAID_MAX + 50)).unwrap();
    s.seat_told("o1", &"y".repeat(TOLD_MAX + 50)).unwrap();
    let o = s.seat("o1").unwrap().unwrap();
    assert_eq!((o.said.chars().count(), o.told.chars().count()), (SAID_MAX, TOLD_MAX));
    assert!(kfk_util::now() - o.said_at.unwrap() < 5.0 && kfk_util::now() - o.told_at.unwrap() < 5.0);
}

#[test]
fn a_seat_whose_session_is_replaced_keeps_its_account_and_what_was_left_for_it() {
    let s = temp();
    node(&s);
    s.seat_slot("o1", 4).unwrap();
    s.seat_pin("o1", true).unwrap();
    s.seat_ctx("o1", 130_000, 0, 0).unwrap();
    s.seat_compacted("o1", false).unwrap();
    s.seat_handoff("o1", "left for the next", Some("it had been compacted once")).unwrap();
    s.seat_said("o1", "waiting for M-1").unwrap();
    s.seat_told("o1", "M-1 is yours").unwrap();
    s.seat_renewed("o1", "its context had reached 130k").unwrap();
    let o = s.seat("o1").unwrap().unwrap();
    assert_eq!((o.sid, o.ctx, o.compactions, o.compactions_seen, o.renew, o.renew_why.as_deref()), (None, None, 0, 0, stage::NONE, Some("its context had reached 130k")));
    assert_eq!((o.slot, o.pinned, o.handoff.as_str(), o.said.as_str(), o.told.as_str()), (Some(4), true, "left for the next", "waiting for M-1", "M-1 is yours"));
    // the new session starts: it was told why, and the reason goes
    s.seat_started("o1", "B", 2).unwrap();
    assert_eq!(s.seat("o1").unwrap().unwrap().renew_why, None);
    // the name is given to a node with other work: what was left is not for that one
    s.seat_renew("o1", stage::DUE, Some("asked for")).unwrap();
    s.seat_forget("o1").unwrap();
    let o = s.seat("o1").unwrap().unwrap();
    assert_eq!((o.renew, o.renew_why, o.handoff.as_str(), o.handoff_at, o.said.as_str(), o.said_at, o.slot), (stage::NONE, None, "", None, "", None, Some(4)));
    assert_eq!((o.told.as_str(), o.told_at), ("", None));
}

#[test]
fn one_loop_is_on_record_for_a_ticket() {
    let s = temp();
    assert_eq!(s.exec_loop(7).unwrap(), None);
    s.exec_loop_put(7, 100, Some(5), 0).unwrap();
    assert_eq!(s.exec_loop(7).unwrap(), Some((100, Some(5))));
    // a later loop takes the record over; the one before, as it ends, takes nothing off
    s.exec_loop_put(7, 200, None, 0).unwrap();
    s.exec_loop_end(7, 100).unwrap();
    assert_eq!(s.exec_loop(7).unwrap(), Some((200, None)));
    s.exec_loop_end(7, 200).unwrap();
    assert_eq!(s.exec_loop(7).unwrap(), None);
    // Of two loops started for a ticket at the same moment, one takes it; the other is told which one has it, and
    // takes it only when that one is gone. A loop that takes the ticket it has already keeps it.
    let (alive, gone) = (|_: i64, _: Option<i64>| true, |_: i64, _: Option<i64>| false);
    assert_eq!(s.exec_loop_take(7, 300, Some(1), 0, &alive).unwrap(), None);
    assert_eq!(s.exec_loop_take(7, 400, Some(2), 0, &alive).unwrap(), Some(300));
    assert_eq!(s.exec_loop(7).unwrap(), Some((300, Some(1))));
    assert_eq!(s.exec_loop_take(7, 300, Some(1), 0, &alive).unwrap(), None);
    assert_eq!(s.exec_loop_take(7, 400, Some(2), 0, &gone).unwrap(), None);
    assert_eq!(s.exec_loop(7).unwrap(), Some((400, Some(2))));
}

#[test]
fn the_tickets_of_a_kind_that_closed_since_a_moment_are_listed_last_one_first() {
    let s = temp();
    let (a, b, c) = (add(&s, "a", "milestone", None), add(&s, "b", "milestone", None), add(&s, "c", "milestone", None));
    let task = add(&s, "a task", "", Some(c.id));
    s.set_status(a.id, "done", Some("on main")).unwrap();
    s.set_status(task.id, "done", None).unwrap();
    s.c.execute("update tasks set updated=updated+10 where id=?1", [b.id]).unwrap();
    s.set_status(b.id, "failed", Some("no way through")).unwrap();
    s.c.execute("update tasks set updated=updated+10 where id=?1", [b.id]).unwrap();
    let labels = |since: f64, n: i64| s.closed_since("milestone", since, n).unwrap().into_iter().map(|t| t.label).collect::<Vec<_>>();
    // (c is open, and the task is no milestone)
    assert_eq!(labels(0.0, 10), [b.label.as_str(), a.label.as_str()]);
    assert_eq!(labels(0.0, 1), [b.label.as_str()]);
    assert_eq!(labels(kfk_util::now() + 5.0, 10), [b.label.as_str()]);
    assert!(labels(kfk_util::now() + 60.0, 10).is_empty());
}

#[test]
fn a_compaction_between_turns_is_on_record_with_the_session_and_not_counted_against_it() {
    let s = temp();
    node(&s);
    s.session_open("A", "o1", "orch", 1, "opus", "high").unwrap();
    let counts = |s: &Store| (s.seat("o1").unwrap().unwrap().compactions, s.session("A").unwrap().map(|x| (x.compactions, x.idle_compactions)).unwrap());
    // between turns: the session goes on, and nothing is counted against it
    assert_eq!(s.seat_compacted("o1", true).unwrap(), 0);
    assert_eq!(counts(&s), (0, (0, 1)));
    // in the middle of a turn: counted, with the seat (what its session is replaced for) and with the session
    assert_eq!(s.seat_compacted("o1", false).unwrap(), 1);
    assert_eq!(s.seat_compacted("o1", true).unwrap(), 1);
    assert_eq!(counts(&s), (1, (1, 2)));
    assert!(s.seat_compacted("o9", true).is_err()); // no such seat
    // the session after it starts with none against it, and what the one before had stays on record with that one
    s.session_open("B", "o1", "orch", 1, "opus", "high").unwrap();
    s.seat_started("o1", "B", 2).unwrap();
    assert_eq!(s.seat_compacted("o1", true).unwrap(), 0);
    assert_eq!(counts(&s), (0, (1, 2)));
    assert_eq!(s.session("B").unwrap().unwrap().idle_compactions, 1);
}

/// Whatever keeps the new session from starting then (tmux refuses the window), the node is one that is gone, and is
/// started again: no process of the old session stands there for it.
#[test]
fn a_session_that_is_given_up_takes_its_process_off_the_record() {
    let s = Store::temp();
    s.put_seat("o1", "orch", "fable", "high").unwrap();
    s.seat_started("o1", "s-1", 4242).unwrap();
    s.seat_renewed_from("o1", "asked for", kfk_store::stage::READY).unwrap();
    assert_eq!(s.seat("o1").unwrap().unwrap().pid, Some(4242), "not while a turn has begun in it");
    s.seat_renewed("o1", "asked for").unwrap();
    let seat = s.seat("o1").unwrap().unwrap();
    assert_eq!((seat.pid, seat.sid, seat.state.as_str(), seat.renew_why.as_deref()), (None, None, "up", Some("asked for")));
}
