//! pausing and resuming a ticket: what `kfk task pause` and `kfk task resume` do
use crate::prelude::*;
use kfk_store::{How, Left, Run};

/// what a pause did, in words
pub struct Did {
    /// false when agents were at work and nobody had said what to do about them: nothing was changed
    pub paused: bool,
    /// one line per agent at work at or under the ticket when it was asked
    pub at_work: Vec<String>,
    pub says: String,
}

fn line(t: &Task, run: &Option<Run>) -> String {
    match run {
        Some(r) => { let d = (now() - r.started).max(0.0) as i64; format!("{} run {} | {}/{} | {}m{:02}s", t.label, r.id, r.model, r.effort, d / 60, d % 60) }
        None => format!("{} about to start", t.label),
    }
}

/// one line per agent at work at or under a ticket: `T-3.1 run 55 | sonnet/medium | 4m12s`
pub fn at_work(s: &Store, id: i64) -> Result<Vec<String>> {
    Ok(s.at_work(id)?.iter().map(|(t, run)| line(t, run)).collect())
}

/// how long a recovery waits for the agents and checks it asked to stop
pub const ORPHAN_GRACE: u64 = 5;

/// The variable an attempt's agent and check are given in their environment, with the attempt's mark as its value
/// (`Run::mark`). A process hands its environment on to what it starts, so everything the attempt started carries
/// it: also what an agent's tools put in sessions of their own, and what outlives the agent as nobody's child.
pub const MARK: &str = "KFK_ATTEMPT";

/// Recover what dead runners left behind (see `Store::reconcile`): their tasks go back to todo, their unfinished
/// attempts are marked lost, and what those attempts left running is stopped. Everything that looks for dead
/// runners (the keeper, `kfk status`, `kfk wait`, `kfk run`, `kfk exec`) goes through here, so nothing can requeue
/// a task and leave its agent at work. Returns how many tasks went back to todo.
pub fn recover(s: &Store) -> Result<i64> {
    recover_within(s, ORPHAN_GRACE)
}

/// The same, waiting up to `grace` seconds for what was asked to stop before making it (see `stop_groups`). A
/// runner is known dead by its process id and when it started, where that is on record.
pub fn recover_within(s: &Store, grace: u64) -> Result<i64> {
    let left = std::cell::RefCell::new(vec![]);
    let n = s.reconcile(&kfk_util::alive_as, &|l| left.borrow_mut().push(l))?;
    stop_groups(&left.into_inner(), grace);
    Ok(n)
}

/// a way to find the live processes that carry one of some marks, each with when it started: `carriers`
pub type Find<'a> = dyn Fn(&[String]) -> Vec<(i64, i64)> + 'a;

/// the live processes that carry one of these marks: (process id, when it started)
pub fn carriers(marks: &[String]) -> Vec<(i64, i64)> {
    let all = if marks.is_empty() { vec![] } else { kfk_util::carrying(MARK) };
    all.into_iter().filter(|c| marks.contains(&c.2)).map(|c| (c.0, c.1)).collect()
}

/// What is surely the attempts' of what they left running, each with when it started: everything that carries one
/// of their marks, wherever it is by now; and, where the process on record is still that very process (same id,
/// same start), that process and everything it has started.
pub fn surely(left: &[Left]) -> Vec<(i64, i64)> {
    let mut all = carriers(&left.iter().filter_map(|l| l.mark.clone()).collect::<Vec<_>>());
    for (pid, at) in left.iter().filter_map(|l| l.start.filter(|at| kfk_util::started(l.pid) == Some(*at)).map(|at| (l.pid, at))) {
        all.push((pid, at));
        all.extend(kfk_util::below(pid));
    }
    all
}

/// Stop what `find` finds: ask it, give it `grace` seconds, then make what is left, and say what still runs after
/// that (process ids; empty when all is gone). `find` is asked again and again, and what it found once stays in
/// view while it lives: a process whose starter has just ended is nobody's child, and still the attempt's. Each is
/// signalled only while it is the process that was found (same id, same start).
pub fn stop_found(find: &dyn Fn() -> Vec<(i64, i64)>, grace: u64) -> Vec<i64> {
    let seen = std::cell::RefCell::new(std::collections::BTreeSet::new());
    let there = || {
        seen.borrow_mut().extend(find());
        seen.borrow().iter().filter(|c| kfk_util::started(c.0) == Some(c.1)).cloned().collect::<Vec<(i64, i64)>>()
    };
    let signal = |sig: i32| {
        let all = there();
        all.iter().for_each(|c| unsafe { libc::kill(c.0 as i32, sig); });
        all.len()
    };
    let gone_within = |secs: u64| {
        let end = Instant::now() + Duration::from_secs(secs);
        while !there().is_empty() && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(200));
        }
        there().is_empty()
    };
    if signal(libc::SIGTERM) == 0 || gone_within(grace) {
        return vec![];
    }
    signal(libc::SIGKILL);
    gone_within(2 * grace); // a busy machine takes a moment to take a process apart
    there().into_iter().map(|c| c.0).collect()
}

/// Something of the process group is still there: a member that runs, or the leader itself, which stays on the
/// books after it has exited until its runner has collected it. So a stop waits, within its grace, until the
/// process id no longer answers, which is what a script's `kill -0` and kfk's own `alive` look at.
fn group_alive(pid: i64) -> bool {
    pid > 1 && (unsafe { libc::killpg(pid as i32, 0) == 0 } || alive(pid))
}

/// Stop what attempts left running, and say what still runs after that (process ids; empty when all is gone).
///
/// What is surely an attempt's (see `surely`) is asked, and after `grace` seconds made to. Then the process on
/// record is waited for, until its runner has collected it.
///
/// A process on record with no start to know it by (an attempt begun by a kfk before v0.0.8, or a system that does
/// not say when a process started) is known by its process id alone, which is given out again. Its group is
/// asked; after the grace it is made to only if its runner is alive, which recorded that id moments ago. One whose
/// runner is gone is only asked, and said to be still there.
pub fn stop_groups(left: &[Left], grace: u64) -> Vec<i64> {
    let old: Vec<&Left> = left.iter().filter(|l| l.start.is_none() && l.pid > 1).collect();
    old.iter().for_each(|l| unsafe { libc::killpg(l.pid as i32, libc::SIGTERM); });
    let mut still = stop_found(&|| surely(left), grace);
    let end = Instant::now() + Duration::from_secs(grace);
    while left.iter().any(|l| group_alive(l.pid)) && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(100));
    }
    for l in old.iter().filter(|l| unsafe { libc::killpg(l.pid as i32, 0) == 0 }) {
        if l.runner.map(alive).unwrap_or(false) {
            unsafe { libc::killpg(l.pid as i32, libc::SIGKILL) };
        } else {
            still.push(l.pid);
        }
    }
    still
}

/// What earlier attempts of a task started and left running, after it was told to stop and made to: the process
/// ids that are still there. While there are any, the task's worktree is theirs, and a new attempt would write
/// beside them. Only attempts that have ended are looked at: one that is still running is waited for (`Gate::Busy`).
/// `find` is `carriers`.
pub fn left_behind(find: &Find<'_>, s: &Store, tid: i64) -> Result<Vec<i64>> {
    let marks = s.marks_left(tid)?;
    Ok(stop_found(&|| find(&marks), ORPHAN_GRACE))
}

/// Pause a ticket and everything beneath it. `How::Stop` ends what agents are doing there now (their attempts are
/// not counted); `How::Finish` lets them finish their attempts; `How::IfIdle` pauses only when no agent is at
/// work and otherwise changes nothing, so that the owner can be shown who is at work and choose.
pub fn pause(s: &Store, id: i64, how: How) -> Result<Did> {
    let p = s.pause(id, how)?;
    stop_groups(&p.stop, 5);
    // an attempt that had begun was ended, whether or not its process was on record yet; a task that was only
    // claimed is left to its runner, which waits
    let (label, n, ended) = (s.task(id)?.label, p.at_work.len(), p.at_work.iter().filter(|x| x.1.is_some()).count());
    let says = match (p.done, how) {
        (false, _) => format!("{label} has {n} agent(s) at work"),
        _ if n == 0 => format!("{label} paused"),
        (_, How::Stop) => format!("{label} paused; {ended} agent(s) stopped, their attempts are not counted{}", if ended < n { format!("; {} about to start will wait", n - ended) } else { String::new() }),
        _ => format!("{label} paused; {n} agent(s) finish the attempt they are on, then nothing new starts"),
    };
    Ok(Did { paused: p.done, at_work: p.at_work.iter().map(|(t, r)| line(t, r)).collect(), says })
}

/// Resume a ticket. Work goes on where a runner or a `kfk exec` is waiting for it; says so when a ticket above
/// still holds it.
pub fn resume(s: &Store, id: i64) -> Result<String> {
    s.resume(id)?;
    let t = s.task(id)?;
    Ok(match s.held_by(id)? {
        Some(above) => format!("{} resumed, but {} above it is still paused (kfk task resume {})", t.label, above.label, above.label),
        None => format!("{} resumed", t.label),
    })
}
