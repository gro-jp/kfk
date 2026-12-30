//! where a piece of work stands, in the owner's words
use kfk_store::Task;
use std::borrow::Borrow;
use std::collections::HashSet;

#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord, Hash)]
pub enum Lane {
    Planned,
    Queued,
    InFlight,
    Paused,
    Stuck,
    NeedsYou,
    Done,
    Dropped,
}

/// the board, left to right: what is coming, what is moving, what is held up, what is finished
pub const BOARD: [Lane; 7] = [Lane::Planned, Lane::Queued, Lane::InFlight, Lane::Paused, Lane::Stuck, Lane::NeedsYou, Lane::Done];

impl Lane {
    pub fn label(self) -> &'static str {
        match self {
            Lane::NeedsYou => "Needs you",
            Lane::Stuck => "Stuck",
            Lane::InFlight => "In flight",
            Lane::Paused => "Paused",
            Lane::Queued => "Queued",
            Lane::Planned => "Planned",
            Lane::Done => "Done",
            Lane::Dropped => "Dropped",
        }
    }
    pub fn slug(self) -> &'static str {
        match self {
            Lane::NeedsYou => "needs",
            Lane::Stuck => "stuck",
            Lane::InFlight => "flight",
            Lane::Paused => "paused",
            Lane::Queued => "queued",
            Lane::Planned => "planned",
            Lane::Done => "done",
            Lane::Dropped => "dropped",
        }
    }
    /// the lane a slug names (`flight`, `needs`, ...)
    pub fn named(slug: &str) -> Option<Lane> {
        BOARD.into_iter().chain([Lane::Dropped]).find(|l| l.slug() == slug)
    }
    /// one line that says what the lane means
    pub fn hint(self) -> &'static str {
        match self {
            Lane::NeedsYou => "waiting for a decision only you can make",
            Lane::Stuck => "failed or blocked; an orchestrator or cos has to act",
            Lane::InFlight => "agents are working on it now",
            Lane::Paused => "held by you until you resume it",
            Lane::Queued => "waiting for a free agent, for a dependency, or to be closed",
            Lane::Planned => "a goal or milestone not yet cut into tasks",
            Lane::Done => "its check passed",
            Lane::Dropped => "cancelled",
        }
    }
    /// a mark that carries the state without colour
    pub fn mark(self) -> &'static str {
        match self {
            Lane::NeedsYou => "?",
            Lane::Stuck => "!",
            Lane::InFlight => "▶",
            Lane::Paused => "Ⅱ",
            Lane::Queued => "…",
            Lane::Planned => "○",
            Lane::Done => "✓",
            Lane::Dropped => "×",
        }
    }
}

/// Of the tickets beneath one, those that still say where it stands (the rule of `kfk_engine::tally`): what an
/// agent is on, wherever it is; otherwise not the dropped ones, nothing under a dropped one (work that was failing
/// under a milestone that was then dropped holds nothing up any more), and nothing that was left open under a
/// ticket closed as done: `kfk exec` does not run it (see `leaves`).
pub fn live(below: &[Task]) -> Vec<&Task> {
    let mut gone: HashSet<i64> = below.iter().filter(|k| k.status == "cancelled").map(|k| k.id).collect();
    let mut shut: HashSet<i64> = below.iter().filter(|k| k.status == "done").map(|k| k.id).collect();
    let under = |k: &Task, set: &HashSet<i64>| k.parent.map(|p| set.contains(&p)).unwrap_or(false);
    while let Some(k) = below.iter().find(|k| !gone.contains(&k.id) && under(k, &gone)) {
        gone.insert(k.id);
    }
    // `shut`: every ticket with a done ticket at or above it
    while let Some(k) = below.iter().find(|k| !shut.contains(&k.id) && under(k, &shut)) {
        shut.insert(k.id);
    }
    below.iter().filter(|k| k.status == "running" || (!gone.contains(&k.id) && (k.status == "done" || !shut.contains(&k.id)))).collect()
}

/// Whether a ticket waits for nothing but to be closed: all that is directly under it is done (`done` of `total`, the
/// dropped ones aside), and its lane says that nothing beneath it is at work and nothing holds it up. No agent is to
/// come for it: an orchestrator closes its milestone when that one's own check passes, and cos closes the goal.
pub fn waits_to_be_closed(lane: Lane, done: usize, total: usize) -> bool {
    lane == Lane::Queued && total > 0 && done == total
}

/// The lane of a ticket; one that holds others takes the most urgent lane among itself and what counts beneath it
/// (see `live`). `held` says that it, or a ticket above it, is paused: unless it is finished, that is where it
/// stands.
pub fn lane<K: Borrow<Task>>(t: &Task, kids: &[K], held: bool) -> Lane {
    let open: Vec<&Task> = kids.iter().map(|k| k.borrow()).filter(|k| k.status != "cancelled").collect();
    let any = |st: &str| open.iter().any(|k| k.status == st);
    match t.status.as_str() {
        "cancelled" => Lane::Dropped,
        "done" => Lane::Done,
        _ if held => Lane::Paused,
        _ if t.asks_owner() || open.iter().any(|k| k.asks_owner()) => Lane::NeedsYou,
        "failed" | "blocked" => Lane::Stuck,
        _ if any("running") => Lane::InFlight,
        _ if any("failed") || any("blocked") => Lane::Stuck,
        "running" => Lane::InFlight,
        _ if matches!(t.kind.as_str(), "goal" | "milestone") && open.is_empty() => Lane::Planned,
        _ => Lane::Queued,
    }
}
