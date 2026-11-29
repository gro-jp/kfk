use kfk_store::Task;
use kfk_web::lane::*;

/// a milestone when on top, a task when under one
fn t(status: &str, parent: Option<i64>, result: &str) -> Task {
    Task { status: status.into(), parent, result: result.into(), kind: if parent.is_none() { "milestone".into() } else { "task".into() }, ..Default::default() }
}

#[test]
fn a_ticket_takes_the_most_urgent_lane_beneath_it() {
    let kid = |st: &str| t(st, Some(1), "");
    // only a goal or a milestone can be "planned": a task with nothing beneath it is simply waiting its turn
    assert_eq!(lane(&Task { kind: "goal".into(), ..t("todo", None, "") }, &[], false), Lane::Planned);
    assert_eq!(lane(&Task { kind: "task".into(), ..t("todo", None, "") }, &[], false), Lane::Queued);
    assert_eq!(lane(&t("todo", None, ""), &[], false), Lane::Planned);
    assert_eq!(lane(&t("todo", None, ""), &[kid("cancelled")], false), Lane::Planned);
    assert_eq!(lane(&t("todo", None, ""), &[kid("todo"), kid("done")], false), Lane::Queued);
    assert_eq!(lane(&t("todo", Some(1), ""), &[], false), Lane::Queued);
    assert_eq!(lane(&t("todo", None, ""), &[kid("todo"), kid("running")], false), Lane::InFlight);
    assert_eq!(lane(&t("running", None, ""), &[], false), Lane::InFlight);
    assert_eq!(lane(&t("todo", None, ""), &[kid("failed"), kid("running")], false), Lane::InFlight);
    assert_eq!(lane(&t("todo", None, ""), &[kid("failed"), kid("todo")], false), Lane::Stuck);
    assert_eq!(lane(&t("todo", None, ""), &[kid("blocked")], false), Lane::Stuck);
    assert_eq!(lane(&t("failed", None, ""), &[kid("running")], false), Lane::Stuck);
    assert_eq!(lane(&t("blocked", None, "no account has headroom"), &[], false), Lane::Stuck);
    assert_eq!(lane(&t("blocked", None, "Needs owner: which region?"), &[], false), Lane::NeedsYou);
    assert_eq!(lane(&t("todo", None, ""), &[kid("running"), t("blocked", Some(1), "needs owner: x")], false), Lane::NeedsYou);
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
    assert_eq!(lane(&t("done", None, ""), &[], true), Lane::Done);
    assert_eq!(lane(&t("cancelled", None, ""), &[], true), Lane::Dropped);
    // a ticket that is not held itself is not paused by a paused ticket beneath it
    assert_eq!(lane(&t("todo", None, ""), &[Task { paused: true, ..kid("todo") }, kid("running")], false), Lane::InFlight);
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
    assert!(!BOARD.contains(&Lane::Dropped));
}
