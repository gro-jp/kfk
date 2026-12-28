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
        let (mut deps, mut closed, mut held) = (t.dep_ids(), false, t.paused || above.iter().any(|a| a.paused));
        // every ticket above it, beneath the top; no more steps than there are tickets, so that tickets that
        // somehow hold each other do not send this round in circles
        for a in std::iter::successors(t.parent.and_then(|p| by.get(&p)), |a| a.parent.and_then(|p| by.get(&p))).take(below.len()) {
            closed |= a.status == "done" || a.status == "cancelled";
            held |= a.paused;
            deps.extend(a.dep_ids());
        }
        if !closed {
            deps.extend(above.iter().flat_map(|a| a.dep_ids()));
            out.push(Leaf { task: t, deps, held });
        }
    }
    out
}

/// how often the runner of one task may die without a verdict before `exec_stream` stops starting it again
pub const RUNNER_DEATHS: usize = 3;

/// Run every open task and sub task under a ticket: in dependency order, `jobs` at a time, until nothing more can
/// start. A paused task that could otherwise start is waited for, so resuming it is all it takes for the work to
/// go on; and so is everything that could start while the fleet is held (`Store::hold_fleet`).
///
/// `start` launches the runner of one task, held at its gate (`spawn_gated`). The task is then claimed in that
/// runner's name and the gate is opened: a running task has its runner from the first moment, and a runner that
/// finds the task is not its own (someone else was quicker) leaves by itself.
///
/// A runner that is gone while its task still runs under its name died without a verdict. The task goes back to
/// the queue at once, the agent it left is asked to stop, and the task is started again; after `RUNNER_DEATHS`
/// such deaths it is set to blocked with the reason, so a runner that cannot live does not keep this loop busy for
/// ever. While the settings file cannot be read no runner is started, since it would stop on the file at once: what
/// is ready waits until the file is right, and is then started as ever.
///
/// Work under the ticket that a runner of someone else's is on (another loop for the same ticket, which outlived
/// the node that started it; a `kfk run`) is waited for like a runner of this loop's own: the loop does not end,
/// and does not say how things stand, while an agent is still at it. A second `kfk exec` on a ticket so joins the
/// first. If that runner is dead, its task is recovered and this loop runs it.
///
/// `round` is told of every round in which the loop goes on and recovers nothing, and whether it is a quiet one: no
/// runner of this loop's own is at work in it, and the fleet is not held. In a quiet round no process is this one's
/// child, and whoever runs the loop can put another program in the place of its process (the kfk that was installed
/// since it started: `Watch`, which is shown the binary in every round, so that it knows for how long another file
/// has stood there). Not while the fleet is held: nothing is to be started then, and `kfk down` may be about to end
/// the loop.
pub fn exec_stream(s: &Store, root: i64, jobs: usize, round: &mut dyn FnMut(bool), start: &mut dyn FnMut(i64) -> Result<Child>) -> Result<()> {
    let mut procs: Vec<(i64, Child)> = vec![];
    loop {
        let mut gone = vec![];
        procs.retain_mut(|(id, p)| {
            let over = matches!(p.try_wait(), Ok(Some(_)));
            gone.extend(over.then_some((*id, p.id() as i64)));
            !over
        });
        // A runner of this loop's that has ended with its task still its own died without a verdict: the task is
        // put back. Each death is counted against the task by whoever puts it back (this loop, the keeper, a
        // `kfk status`), so the count holds whoever notices first and outlives this loop.
        let mut died = false;
        for (id, runner) in gone {
            died |= s.mine(id, runner)?;
        }
        if died {
            recover(s)?;
        }
        let below = s.descendants(root)?;
        let mut gave_up = false;
        for t in below.iter().filter(|t| t.status == "todo" && t.deaths >= RUNNER_DEATHS as i64) {
            gave_up |= s.block_queued(t.id, &format!("kfk: its runner died {} times without a verdict; see {}/log/{}.log", t.deaths, s.kh, t.slug()))?;
        }
        if gave_up {
            continue; // look again: what was just set aside is not to be started below
        }
        let above: Vec<Task> = std::iter::once(s.task(root)?).chain(s.ancestors(root)?).collect();
        let done = |id: i64| below.iter().find(|k| k.id == id).map(|k| k.status == "done").unwrap_or_else(|| s.task(id).map(|t| t.status == "done").unwrap_or(false));
        let open = leaves(&below, &above);
        let elsewhere: Vec<&Task> = open.iter().map(|l| l.task).filter(|t| t.status == "running" && !procs.iter().any(|p| p.0 == t.id)).collect();
        if elsewhere.iter().any(|t| !t.runner.map(|p| kfk_util::alive_as(p, t.runner_start)).unwrap_or(false)) {
            // one of them is running under a runner that is gone: back in the queue with it, and look again
            recover(s)?;
            std::thread::sleep(Duration::from_millis(200));
            continue;
        }
        // (A task that cannot run yet, for want of a spec, a definition of done or a check, is passed over: claiming
        // it is refused, and that refusal would end this loop and leave the work beside it undone. It is started in
        // a later round if it is whole by then. `kfk exec` names such tasks before it starts a loop; one that was
        // added since, or that a loop started by `kfk up` finds, is not named by anyone, and is left as it is.)
        let could: Vec<&Leaf> = open.iter().filter(|l| l.task.status == "todo" && l.task.runnable() && !procs.iter().any(|p| p.0 == l.task.id) && l.deps.iter().all(|d| done(*d))).collect();
        // (while the fleet is held nothing is ready, whatever could run: the loop waits for the hold to be lifted,
        // unless `kfk down` ends it first, and then `kfk up` starts it again)
        let fleet_held = s.fleet_hold()?.is_some();
        let ready: Vec<&Task> = could.iter().filter(|l| !l.held && !fleet_held).map(|l| l.task).collect();
        if procs.is_empty() && ready.is_empty() {
            if could.is_empty() && elsewhere.is_empty() {
                break;
            }
            // only held work is left, or work at someone else's runner: wait for the resume, or for that runner
            std::thread::sleep(Duration::from_millis(800));
        }
        round(procs.is_empty() && !fleet_held);
        // Without a limit of its own (`jobs` 0) the loop follows max_agents, and a runner whose attempt only waits for
        // its check to say yes or no holds no place. A limit given for this ticket (`--jobs`) counts every runner: one
        // whose check turns red goes on to its next attempt without asking. Nor do runners hold a place that wait for one
        // on an API key, up to as many as there are places: a subscription may have room for the tasks behind theirs.
        let (pending, spoken) = if jobs == 0 { (s.pending_tasks()?, s.spoken_tasks()?) } else { (vec![], vec![]) };
        let cap = if jobs == 0 { s.cfgi("max_agents").max(1) as usize } else { jobs };
        let (wait, work): (Vec<i64>, Vec<i64>) = procs.iter().map(|p| p.0).filter(|id| !pending.contains(id)).partition(|id| spoken.contains(id));
        let busy = work.len() + wait.len().saturating_sub(cap);
        // No runner is started while the settings file cannot be read: it would stop on the file at once, as every
        // kfk does that starts then, be taken for dead, and after RUNNER_DEATHS its task set aside, over a file that
        // is broken for a moment. What is ready waits as it is (todo, and nobody's) until the file is right; the
        // runners at work go on, and are collected above as ever. The loop does not end meanwhile: something is ready.
        if !ready.is_empty() && busy < cap && kfk_store::settings::read(&s.kh).is_err() {
            std::thread::sleep(Duration::from_millis(800));
            continue;
        }
        for k in ready.into_iter().take(cap.saturating_sub(busy)) {
            let mut p = start(k.id)?;
            let won = s.claim_queued(k.id, p.id() as i64);
            open_gate(&mut p);
            // also when the claim was lost: that runner finds the task is not its own and leaves, and is collected
            // above like any other
            procs.push((k.id, p));
            won?;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    s.event(Some(root), "exec-settled", "");
    Ok(())
}
