//! one task, drilled into
use super::{card, Card};
use anyhow::Result;
use kfk_store::{Run, Store, Task};
use crate::i18n::msg;
use kfk_util::{now, tail_lines};

pub struct TaskView {
    pub card: Card,
    pub parent: Option<Task>,
    /// the tickets above it, from the top down: (label, title)
    pub above: Vec<(String, String)>,
    /// the labels of the tickets it waits for
    pub deps: Vec<String>,
    /// the label of the paused ticket that holds it: its own, or one above it
    pub held: Option<String>,
    /// one line per agent at work at or under it
    pub busy: Vec<String>,
    /// whether the page may offer to pause and resume it; the reason when not
    pub acts: Result<(), &'static str>,
    /// what the last button press did
    pub notice: String,
    pub kids: Vec<Card>,
    pub runs: Vec<Run>,
    /// (time, actor, kind, text), oldest first
    pub events: Vec<(f64, String, String, String)>,
    /// the tail of the last check output, while the task is not done
    pub check_tail: String,
    pub last_words: String,
}

const KINDS: [&str; 14] = ["add", "note", "new-worktree", "done", "failed", "blocked", "cancelled", "todo", "requeued", "late-verdict", "exec-settled", "running", "paused", "resumed"];

/// `typed` is a label as someone would write it: `M-2`, `T-3`, `T3`, `3`. `local`: the server listens on a
/// loopback address.
pub fn task_view(s: &Store, typed: &str, local: bool) -> Result<TaskView> {
    let task = s.find(typed)?;
    let id = task.id;
    let parent = task.parent.and_then(|p| s.task(p).ok());
    let above = s.ancestors(id)?.into_iter().rev().map(|a| (a.label, a.title)).collect();
    let held = s.held_by(id)?.map(|h| h.label);
    let acts = crate::act::offered(s.cfg("web_actions") != "off", local).map_err(|r| r.why());
    let deps = task.dep_ids().into_iter().filter_map(|d| s.task(d).ok()).map(|d| d.label).collect();
    let kids = s.children(id)?.into_iter().map(|k| card(s, k)).collect::<Result<Vec<_>>>()?;
    let runs = s.runs_of(id)?;
    // (an attempt that was never given a place to work in has no files to show)
    let tail = |file: &str| match runs.iter().rev().find(|r| !r.dir.is_empty()).filter(|_| task.status != "done") {
        Some(r) => tail_lines(std::fs::read_to_string(format!("{}/{file}", r.dir)).unwrap_or_default().trim(), 40, 4000),
        None => String::new(),
    };
    let busy = s.at_work(id)?.iter().map(|(t, run)| match run {
        Some(r) => msg("{ticket} run {id} · {model}/{effort} · {duration}", &[
            ("ticket", &t.label), ("id", &r.id.to_string()), ("model", &r.model), ("effort", &r.effort), ("duration", &crate::i18n::format::dur(now() - r.started)),
        ]),
        None => msg("{ticket} about to start", &[("ticket", &t.label)]),
    }).collect();
    Ok(TaskView { check_tail: tail("check.log"), last_words: tail("result.md"), events: s.events(Some(id), &KINDS, 200)?, busy, card: card(s, task)?, parent, above, deps, held, acts, notice: String::new(), kids, runs })
}
