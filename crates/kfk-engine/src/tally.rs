//! how the work under one ticket stands: what `kfk exec` ends with
use crate::prelude::*;
use std::collections::HashSet;

/// The tasks and sub tasks under a ticket, counted by one rule: an open task counts when `leaves` would run it.
/// What was still open under a ticket that has since been closed (done with `--force`, or dropped) is `skipped`:
/// nothing will run it, so it must not keep the ticket above from being finished. What had finished there counts.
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
    let holds: HashSet<i64> = below.iter().filter_map(|t| t.parent).collect();
    let (counted, skipped): (Vec<&Task>, Vec<&Task>) = below
        .iter()
        .filter(|t| matches!(t.kind.as_str(), "task" | "sub") && !holds.contains(&t.id))
        .partition(|t| runs.contains(&t.id) || matches!(t.status.as_str(), "done" | "cancelled"));
    let count = |st: &str| counted.iter().filter(|k| k.status == st).count();
    let paused = open.iter().filter(|l| l.held && l.task.status == "todo").count();
    Tally { n: counted.len() - count("cancelled"), done: count("done"), failed: count("failed"), blocked: count("blocked"), paused, waiting: count("todo") - paused, counted, skipped }
}
