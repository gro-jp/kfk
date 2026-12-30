use kfk_store::Task;
use kfk_web::lane::*;

/// nothing beneath the ticket
const NONE: [Task; 0] = [];

/// a milestone when on top, a task when under one
fn t(status: &str, parent: Option<i64>, result: &str) -> Task {
    Task { status: status.into(), parent, result: result.into(), kind: if parent.is_none() { "milestone".into() } else { "task".into() }, ..Default::default() }
}

#[test]
fn a_ticket_takes_the_most_urgent_lane_beneath_it() {
    let kid = |st: &str| t(st, Some(1), "");
    // only a goal or a milestone can be "planned": a task with nothing beneath it is simply waiting its turn
    assert_eq!(lane(&Task { kind: "goal".into(), ..t("todo", None, "") }, &NONE, false), Lane::Planned);
    assert_eq!(lane(&Task { kind: "task".into(), ..t("todo", None, "") }, &NONE, false), Lane::Queued);
    assert_eq!(lane(&t("todo", None, ""), &NONE, false), Lane::Planned);
    assert_eq!(lane(&t("todo", None, ""), &[kid("cancelled")], false), Lane::Planned);
    assert_eq!(lane(&t("todo", None, ""), &[kid("todo"), kid("done")], false), Lane::Queued);
    assert_eq!(lane(&t("todo", Some(1), ""), &NONE, false), Lane::Queued);
    assert_eq!(lane(&t("todo", None, ""), &[kid("todo"), kid("running")], false), Lane::InFlight);
    assert_eq!(lane(&t("running", None, ""), &NONE, false), Lane::InFlight);
    assert_eq!(lane(&t("todo", None, ""), &[kid("failed"), kid("running")], false), Lane::InFlight);
    assert_eq!(lane(&t("todo", None, ""), &[kid("failed"), kid("todo")], false), Lane::Stuck);
    assert_eq!(lane(&t("todo", None, ""), &[kid("blocked")], false), Lane::Stuck);
    assert_eq!(lane(&t("failed", None, ""), &[kid("running")], false), Lane::Stuck);
    assert_eq!(lane(&t("blocked", None, "no account has headroom"), &NONE, false), Lane::Stuck);
    assert_eq!(lane(&t("blocked", None, "Needs owner: which region?"), &NONE, false), Lane::NeedsYou);
    assert_eq!(lane(&t("todo", None, ""), &[kid("running"), t("blocked", Some(1), "needs owner: x")], false), Lane::NeedsYou);
    // What a check set aside is stuck, and its orchestrator's: as kfk says it now, and as it once did.
    for said in ["set aside: its check says what it needs is not there (exit 69): REVIEW SAYS CHANGES", "needs owner: its check says what it needs is not there (exit 69): no licence"] {
        assert_eq!(lane(&t("blocked", None, said), &NONE, false), Lane::Stuck, "{said}");
        assert_eq!(lane(&t("todo", None, ""), &[kid("todo"), t("blocked", Some(1), said)], false), Lane::Stuck, "{said}");
    }
    assert_eq!(lane(&t("done", None, ""), &[kid("failed")], false), Lane::Done);
    assert_eq!(lane(&t("cancelled", None, ""), &[kid("running")], false), Lane::Dropped);
}

#[test]
fn a_held_ticket_stands_in_paused_until_it_is_finished() {
    let kid = |st: &str| t(st, Some(1), "");
    // whatever it was doing, and whatever is beneath it
    for (status, kids) in [("todo", vec![]), ("todo", vec![kid("running")]), ("failed", vec![]), ("running", vec![]), ("blocked", vec![kid("todo")])] {
        assert_eq!(lane(&t(status, None, "needs owner: x"), &kids, true), Lane::Paused, "{status}");
    }
    assert_eq!(lane(&t("done", None, ""), &NONE, true), Lane::Done);
    assert_eq!(lane(&t("cancelled", None, ""), &NONE, true), Lane::Dropped);
    // a ticket that is not held itself is not paused by a paused ticket beneath it
    assert_eq!(lane(&t("todo", None, ""), &[Task { paused: true, ..kid("todo") }, kid("running")], false), Lane::InFlight);
}

#[test]
fn a_ticket_waits_to_be_closed_once_everything_directly_under_it_is_done_and_nothing_holds_it_up() {
    assert!(waits_to_be_closed(Lane::Queued, 3, 3));
    assert!(!waits_to_be_closed(Lane::Queued, 2, 3)); // something is left to do
    assert!(!waits_to_be_closed(Lane::Queued, 0, 0)); // a task that has nothing under it waits for an agent
    // paused, blocked itself, with an agent still on something beneath it, or closed: its lane says what holds
    for l in [Lane::Paused, Lane::Stuck, Lane::NeedsYou, Lane::InFlight, Lane::Done, Lane::Dropped, Lane::Planned] {
        assert!(!waits_to_be_closed(l, 3, 3), "{l:?}");
    }
}

#[test]
fn every_lane_has_words_and_a_mark() {
    let all = [Lane::NeedsYou, Lane::Stuck, Lane::InFlight, Lane::Paused, Lane::Queued, Lane::Planned, Lane::Done, Lane::Dropped];
    for (i, l) in all.iter().enumerate() {
        assert!(!l.label().is_empty() && !l.hint().is_empty() && !l.mark().is_empty() && !l.slug().is_empty());
        for m in &all[i + 1..] {
            assert_ne!(l.slug(), m.slug());
            assert_ne!(l.mark(), m.mark());
        }
    }
    // the board reads left to right: coming, moving, held up, finished
    assert_eq!(BOARD.map(Lane::label), ["Planned", "Queued", "In flight", "Paused", "Stuck", "Needs you", "Done"]);
    assert_eq!([Lane::named("flight"), Lane::named("dropped"), Lane::named("Done"), Lane::named("")], [Some(Lane::InFlight), Some(Lane::Dropped), None, None]);
    assert!(!BOARD.contains(&Lane::Dropped));
}

#[test]
fn what_is_under_a_dropped_ticket_no_longer_says_where_the_ones_above_stand() {
    let t = |id: i64, parent: i64, status: &str| Task { id, parent: Some(parent), status: status.into(), kind: "task".into(), ..Default::default() };
    // under goal 1: milestone 2 (dropped) with a failed task 3 that has a failed part 4; milestone 5 with a queued task 6
    let below = [t(2, 1, "cancelled"), t(3, 2, "failed"), t(4, 3, "failed"), t(5, 1, "todo"), t(6, 5, "todo")];
    assert_eq!(live(&below).iter().map(|k| k.id).collect::<Vec<_>>(), [5, 6]);
    let goal = Task { id: 1, kind: "goal".into(), status: "todo".into(), ..Default::default() };
    assert_eq!((lane(&goal, &live(&below), false), lane(&goal, &below, false)), (Lane::Queued, Lane::Stuck));
    assert!(live(&[]).is_empty());
    // but what an agent is still on counts wherever it is: under a dropped ticket, and under one closed as done
    let below = [t(2, 1, "cancelled"), t(3, 2, "failed"), t(4, 3, "running"), t(5, 1, "done"), t(6, 5, "running"), t(7, 5, "todo")];
    assert_eq!(live(&below).iter().map(|k| k.id).collect::<Vec<_>>(), [4, 5, 6]);
    assert_eq!(lane(&goal, &live(&below), false), Lane::InFlight);
    // closed as done by hand with work left open (kfk task done --force): what had finished there still counts,
    // what was left open no longer says anything, however deep, and what it failed on no longer holds the goal up
    let below = [t(2, 1, "done"), t(3, 2, "done"), t(4, 2, "failed"), t(7, 3, "todo"), t(8, 4, "done"), t(5, 1, "todo"), t(6, 5, "todo")];
    assert_eq!(live(&below).iter().map(|k| k.id).collect::<Vec<_>>(), [2, 3, 8, 5, 6]);
    assert_eq!((lane(&goal, &live(&below), false), lane(&goal, &below, false)), (Lane::Queued, Lane::Stuck));
}
