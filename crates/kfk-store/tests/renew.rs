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
    assert_eq!(s.seat_compacted("o1").unwrap(), 1);
    assert_eq!(s.seat_compacted("o1").unwrap(), 2);
    assert!(s.seat_compacted("o9").is_err()); // no such seat
    s.seat_renew("o1", stage::ASKED, Some("its context had reached 123k")).unwrap();
    s.seat_renew("o1", stage::READY, None).unwrap(); // (the reason stays when none is given)
    let had = |s: &Store| s.seat("o1").unwrap().map(|o| (o.compactions, o.renew, o.renew_why)).unwrap();
    assert_eq!(had(&s), (2, stage::READY, Some("its context had reached 123k".to_string())));
    // the node is started again on the same session: it is the session it was
    s.seat_started("o1", "A", 2).unwrap();
    assert_eq!(had(&s), (2, stage::READY, Some("its context had reached 123k".to_string())));
    // on another session: nothing is counted against that one
    s.seat_started("o1", "B", 3).unwrap();
    assert_eq!(had(&s), (0, stage::NONE, None));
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
    s.seat_ctx("o1", 130_000).unwrap();
    s.seat_compacted("o1").unwrap();
    s.seat_handoff("o1", "left for the next", Some("it had been compacted once")).unwrap();
    s.seat_said("o1", "waiting for M-1").unwrap();
    s.seat_told("o1", "M-1 is yours").unwrap();
    s.seat_renewed("o1", "its context had reached 130k").unwrap();
    let o = s.seat("o1").unwrap().unwrap();
    assert_eq!((o.sid, o.ctx, o.compactions, o.renew, o.renew_why.as_deref()), (None, None, 0, stage::NONE, Some("its context had reached 130k")));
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
    s.exec_loop_put(7, 100, Some(5)).unwrap();
    assert_eq!(s.exec_loop(7).unwrap(), Some((100, Some(5))));
    // a later loop takes the record over; the one before, as it ends, takes nothing off
    s.exec_loop_put(7, 200, None).unwrap();
    s.exec_loop_end(7, 100).unwrap();
    assert_eq!(s.exec_loop(7).unwrap(), Some((200, None)));
    s.exec_loop_end(7, 200).unwrap();
    assert_eq!(s.exec_loop(7).unwrap(), None);
    // Of two loops started for a ticket at the same moment, one takes it; the other is told which one has it, and
    // takes it only when that one is gone. A loop that takes the ticket it has already keeps it.
    let (alive, gone) = (|_: i64, _: Option<i64>| true, |_: i64, _: Option<i64>| false);
    assert_eq!(s.exec_loop_take(7, 300, Some(1), &alive).unwrap(), None);
    assert_eq!(s.exec_loop_take(7, 400, Some(2), &alive).unwrap(), Some(300));
    assert_eq!(s.exec_loop(7).unwrap(), Some((300, Some(1))));
    assert_eq!(s.exec_loop_take(7, 300, Some(1), &alive).unwrap(), None);
    assert_eq!(s.exec_loop_take(7, 400, Some(2), &gone).unwrap(), None);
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
