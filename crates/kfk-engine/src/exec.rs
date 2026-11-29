//! the work under one ticket: its tasks and sub tasks in dependency order, in parallel
use crate::prelude::*;
use std::collections::{HashMap, HashSet};

/// a task an agent could run, with everything it waits for
pub struct Leaf<'a> {
    pub task: &'a Task,
    /// its own dependencies and those of every ticket above it
    pub deps: Vec<i64>,
    /// it, or a ticket above it, is paused
    pub held: bool,
}

/// What agents could run under a ticket. `below` is every ticket beneath the one being executed, `above` that
/// ticket and the ones over it. A leaf is a task or sub task with nothing beneath it and no closed ticket (done or
/// cancelled) between it and the top; it waits for its own dependencies and for those of every ticket above it,
/// however far up, and is held while any of them is paused.
pub fn leaves<'a>(below: &'a [Task], above: &[Task]) -> Vec<Leaf<'a>> {
    let by: HashMap<i64, &Task> = below.iter().map(|t| (t.id, t)).collect();
    let holds: HashSet<i64> = below.iter().filter_map(|t| t.parent).collect();
    let mut out = vec![];
    for t in below.iter().filter(|t| matches!(t.kind.as_str(), "task" | "sub") && !holds.contains(&t.id)) {
        let (mut deps, mut up, mut closed, mut held) = (t.dep_ids(), t.parent.and_then(|p| by.get(&p)), false, t.paused || above.iter().any(|a| a.paused));
        while let Some(a) = up {
            closed |= a.status == "done" || a.status == "cancelled";
            held |= a.paused;
            deps.extend(a.dep_ids());
            up = a.parent.and_then(|p| by.get(&p));
        }
        if !closed {
            deps.extend(above.iter().flat_map(|a| a.dep_ids()));
            out.push(Leaf { task: t, deps, held });
        }
    }
    out
}

/// Run every open task and sub task under a ticket: in dependency order, `jobs` at a time, until nothing more can
/// start. A paused task that could otherwise start is waited for, so resuming it is all it takes for the work to
/// go on. `start` launches the runner of one claimed task.
pub fn exec_stream(s: &Store, root: i64, jobs: usize, start: &mut dyn FnMut(i64) -> Result<Child>) -> Result<()> {
    let mut procs: Vec<(i64, Child)> = vec![];
    loop {
        procs.retain_mut(|(_, p)| !matches!(p.try_wait(), Ok(Some(_))));
        let below = s.descendants(root)?;
        let above: Vec<Task> = std::iter::once(s.task(root)?).chain(s.ancestors(root)?).collect();
        let done = |id: i64| below.iter().find(|k| k.id == id).map(|k| k.status == "done").unwrap_or_else(|| s.task(id).map(|t| t.status == "done").unwrap_or(false));
        let open = leaves(&below, &above);
        let could: Vec<&Leaf> = open.iter().filter(|l| l.task.status == "todo" && !procs.iter().any(|p| p.0 == l.task.id) && l.deps.iter().all(|d| done(*d))).collect();
        let ready: Vec<&Task> = could.iter().filter(|l| !l.held).map(|l| l.task).collect();
        if procs.is_empty() && ready.is_empty() {
            if could.is_empty() {
                break;
            }
            std::thread::sleep(Duration::from_millis(800)); // only paused work is left: wait for it to be resumed
        }
        for k in ready.into_iter().take(jobs.saturating_sub(procs.len())) {
            if s.claim(k.id)? {
                procs.push((k.id, start(k.id)?));
            }
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    s.event(Some(root), "exec-settled", "");
    Ok(())
}
