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

/// Recover what dead runners left behind (see `Store::reconcile`): their tasks go back to todo, their unfinished
/// attempts are marked lost, and the agents and checks those attempts left running are stopped. Everything that
/// looks for dead runners (the keeper, `kfk status`, `kfk wait`, `kfk run`, `kfk exec`) goes through here, so
/// nothing can requeue a task and leave its agent at work. Returns how many tasks went back to todo.
pub fn recover(s: &Store) -> Result<i64> {
    recover_within(s, ORPHAN_GRACE)
}

/// The same, waiting up to `grace` seconds for what was asked to stop before making it (see `stop_groups` for
/// what may be made to). A runner is known dead by its process id and when it started, where that is on record.
pub fn recover_within(s: &Store, grace: u64) -> Result<i64> {
    let left = std::cell::RefCell::new(vec![]);
    let n = s.reconcile(&kfk_util::alive_as, &|l| left.borrow_mut().push(l))?;
    stop_groups(&left.into_inner(), grace);
    Ok(n)
}

/// what is still there of a process group that an attempt left
#[derive(Debug, PartialEq)]
pub enum Trace {
    /// nothing; or the process id belongs to another process by now, and so does whatever is in its group
    Gone,
    /// its leader, the very process that was recorded: the whole group is the attempt's
    Whole,
    /// The leader has ended; these members started after it and are still in its group. (Empty: the leader has
    /// ended and only waits to be collected by its runner.)
    Rest(Vec<i64>),
    /// Something answers under that process id, and no start was recorded to know it by (an attempt begun by a
    /// kfk before v0.0.7, or a system that cannot say when a process started).
    Unknown,
}

/// look for it (see `Trace`)
pub fn trace(l: &Left) -> Trace {
    let answers = || unsafe { libc::killpg(l.pid as i32, 0) == 0 } || alive(l.pid);
    match (l.start, kfk_util::started(l.pid)) {
        (None, _) if answers() => Trace::Unknown,
        (Some(at), Some(now)) if now == at => Trace::Whole,
        (Some(at), None) if answers() => Trace::Rest(kfk_util::group(l.pid).into_iter().filter(|m| m.1 >= at).map(|m| m.0).collect()),
        _ => Trace::Gone,
    }
}

fn signal(l: &Left, sig: i32) {
    match trace(l) {
        Trace::Whole | Trace::Unknown => unsafe { libc::killpg(l.pid as i32, sig) },
        Trace::Rest(members) => members.iter().map(|m| unsafe { libc::kill(*m as i32, sig) }).sum(),
        Trace::Gone => 0,
    };
}

/// Stop what attempts left running: ask all of it at once, give it `grace` seconds, then make what is left, and
/// say what still runs after that (process ids; empty when all is gone).
///
/// What is made to stop, and not only asked, is what is surely the attempt's: a group whose leader is the very
/// process that was recorded (same id, same start), or one whose runner is alive and recorded that process id
/// moments ago. A group whose leader has ended and whose runner is gone is only asked: its members are known by
/// the group alone, and a process id, a group's too, is given out again. The caller keeps the worktree from being
/// used while such a rest is there (see `left_behind`).
pub fn stop_groups(left: &[Left], grace: u64) -> Vec<i64> {
    let there = |l: &&Left| trace(l) != Trace::Gone;
    let wait = |secs: u64| {
        let end = Instant::now() + Duration::from_secs(secs);
        while left.iter().any(|l| there(&l)) && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(100));
        }
    };
    left.iter().for_each(|l| signal(l, libc::SIGTERM));
    wait(grace);
    let sure = |l: &&Left| trace(l) == Trace::Whole || l.runner.map(alive).unwrap_or(false);
    if left.iter().filter(there).filter(sure).map(|l| signal(l, libc::SIGKILL)).count() > 0 {
        wait(2);
    }
    // the processes that still run (one that has ended and only waits to be collected is not among them)
    left.iter().flat_map(|l| match trace(l) {
        Trace::Rest(members) => members,
        Trace::Gone => vec![],
        _ => kfk_util::group(l.pid).into_iter().map(|m| m.0).collect(),
    }).collect()
}

/// What earlier attempts of a task started and left running, after it was told to stop (see `stop_groups`): the
/// process ids that are still there. While there are any, the task's worktree is theirs: a new attempt would write
/// beside them. Only attempts that recorded when their process started are looked at; nothing can be said of
/// older ones.
pub fn left_behind(s: &Store, tid: i64) -> Result<Vec<i64>> {
    let left: Vec<Left> = s.runs_of(tid)?.iter().filter(|r| r.status != "running" && r.pid_start.is_some()).filter_map(|r| r.pid.map(|pid| Left { pid, start: r.pid_start, runner: None })).filter(|l| trace(l) != Trace::Gone).collect();
    Ok(if left.is_empty() { vec![] } else { stop_groups(&left, ORPHAN_GRACE) })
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
