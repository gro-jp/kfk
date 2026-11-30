//! how the work under one ticket stands: what `kfk exec` ends with
use crate::prelude::*;
use std::collections::{HashMap, HashSet};

/// The tasks and sub tasks under a ticket, counted by one rule:
///
/// - what an agent is on counts, wherever it is;
/// - what waits, failed or is blocked counts when `leaves` would run it: not under a ticket that was closed (done
///   with `--force`, or dropped) between it and the top. That is nobody's work any more;
/// - what is done counts unless a ticket above it was dropped: a dropped ticket takes what is under it with it.
///
/// What does not count is `skipped`: listed, and kept out of the numbers, so that it does not hold the ticket
/// above from being finished. A task that was dropped itself is among the counted and not in `n`, as ever.
pub struct Tally<'a> {
    pub counted: Vec<&'a Task>,
    pub skipped: Vec<&'a Task>,
    /// the counted ones that were not dropped
    pub n: usize,
    pub done: usize,
    pub failed: usize,
    pub blocked: usize,
    /// waiting to start, held by a pause
    pub paused: usize,
    /// waiting to start, not paused: a dependency did not finish
    pub waiting: usize,
}

impl Tally<'_> {
    /// there was work, and all of it is done
    pub fn all(&self) -> bool {
        self.n > 0 && self.done == self.n
    }
}

pub fn tally<'a>(below: &'a [Task], above: &[Task]) -> Tally<'a> {
    let open = leaves(below, above);
    let runs: HashSet<i64> = open.iter().map(|l| l.task.id).collect();
    let by: HashMap<i64, &Task> = below.iter().map(|t| (t.id, t)).collect();
    let holds: HashSet<i64> = below.iter().filter_map(|t| t.parent).collect();
    // a ticket above it, beneath the top, was dropped (as many steps as there are tickets: a loop of parents ends)
    let dropped = |t: &Task| std::iter::successors(t.parent.and_then(|p| by.get(&p)), |a| a.parent.and_then(|p| by.get(&p))).take(below.len()).any(|a| a.status == "cancelled");
    let (counted, skipped): (Vec<&Task>, Vec<&Task>) = below
        .iter()
        .filter(|t| matches!(t.kind.as_str(), "task" | "sub") && !holds.contains(&t.id))
        .partition(|t| matches!(t.status.as_str(), "running" | "cancelled") || runs.contains(&t.id) || (t.status == "done" && !dropped(t)));
    let count = |st: &str| counted.iter().filter(|k| k.status == st).count();
    let paused = open.iter().filter(|l| l.held && l.task.status == "todo").count();
    Tally { n: counted.len() - count("cancelled"), done: count("done"), failed: count("failed"), blocked: count("blocked"), paused, waiting: count("todo") - paused, counted, skipped }
}
