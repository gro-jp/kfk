//! the work under one ticket: its tasks and sub tasks in dependency order, in parallel
use crate::prelude::*;
use std::collections::{HashMap, HashSet};

/// What agents could run under a ticket, each with everything it waits for. `below` is every ticket beneath the
/// one being executed, `above` that ticket and the ones over it. A leaf is a task or sub task with nothing beneath
/// it and no closed ticket (done or cancelled) between it and the top; it waits for its own dependencies and for
/// those of every ticket above it, however far up.
pub fn leaves<'a>(below: &'a [Task], above: &[Task]) -> Vec<(&'a Task, Vec<i64>)> {
    let by: HashMap<i64, &Task> = below.iter().map(|t| (t.id, t)).collect();
    let holds: HashSet<i64> = below.iter().filter_map(|t| t.parent).collect();
    let mut out = vec![];
    for t in below.iter().filter(|t| matches!(t.kind.as_str(), "task" | "sub") && !holds.contains(&t.id)) {
        let (mut deps, mut up, mut closed) = (t.dep_ids(), t.parent.and_then(|p| by.get(&p)), false);
        while let Some(a) = up {
            closed |= a.status == "done" || a.status == "cancelled";
            deps.extend(a.dep_ids());
            up = a.parent.and_then(|p| by.get(&p));
        }
        if !closed {
            deps.extend(above.iter().flat_map(|a| a.dep_ids()));
            out.push((t, deps));
        }
    }
    out
}

/// Run every open task and sub task under a ticket: in dependency order, `jobs` at a time, until nothing more can
/// start and nothing under it is running. `start` launches the runner of one claimed task.
pub fn exec_stream(s: &Store, root: i64, jobs: usize, start: &mut dyn FnMut(i64) -> Result<Child>) -> Result<()> {
    let mut procs: Vec<(i64, Child)> = vec![];
    loop {
        procs.retain_mut(|(_, p)| !matches!(p.try_wait(), Ok(Some(_))));
        let below = s.descendants(root)?;
        let above: Vec<Task> = std::iter::once(s.task(root)?).chain(s.ancestors(root)?).collect();
        let done = |id: i64| below.iter().find(|k| k.id == id).map(|k| k.status == "done").unwrap_or_else(|| s.task(id).map(|t| t.status == "done").unwrap_or(false));
        let open = leaves(&below, &above);
        let ready: Vec<&Task> = open.iter().filter(|(k, deps)| k.status == "todo" && !procs.iter().any(|p| p.0 == k.id) && deps.iter().all(|d| done(*d))).map(|x| x.0).collect();
        // a task someone else started (kfk run, another kfk exec) settles before this does; a dead runner's task comes back
        let elsewhere = procs.is_empty() && ready.is_empty() && open.iter().any(|(k, _)| k.status == "running" && k.runner.is_some());
        if procs.is_empty() && ready.is_empty() && !elsewhere {
            break;
        }
        if elsewhere {
            for p in s.reconcile(&alive)?.1 {
                unsafe { libc::killpg(p as i32, libc::SIGTERM) };
            }
            std::thread::sleep(Duration::from_millis(800));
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
