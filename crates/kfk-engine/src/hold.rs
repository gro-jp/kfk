//! pausing and resuming a ticket: what `kfk task pause` and `kfk task resume` do
use crate::prelude::*;
use kfk_store::{How, Run};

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
/// attempts are marked lost, and the agents and checks those attempts left running are asked to stop. Everything
/// that looks for dead runners (the keeper, `kfk status`, `kfk wait`, `kfk run`, `kfk exec`) goes through here, so
/// nothing can requeue a task and leave its agent at work. Returns how many tasks went back to todo.
pub fn recover(s: &Store) -> Result<i64> {
    recover_within(s, ORPHAN_GRACE)
}

/// The same, waiting up to `grace` seconds for what was asked to stop, so that whoever starts the task again does
/// not find its old agent still writing in the worktree. What was asked is never forced: its runner is dead, so
/// nobody vouches any more that the process id is still the agent's (see `stop_groups`). One that ignores the
/// request runs on until it ends by itself.
pub fn recover_within(s: &Store, grace: u64) -> Result<i64> {
    let asked = std::cell::RefCell::new(vec![]);
    let ask = |group: i64| {
        unsafe { libc::killpg(group as i32, libc::SIGTERM) };
        asked.borrow_mut().push((group, None));
    };
    let n = s.reconcile(&alive, &ask)?;
    stop_groups(&asked.into_inner(), grace);
    Ok(n)
}

/// Something of the process group is still there: a member that runs, or the leader itself, which stays on the
/// books after it has exited until its runner has collected it. So a stop waits, within its grace, until the
/// process id no longer answers, which is what a script's `kill -0` and kfk's own `alive` look at.
fn group_alive(pid: i64) -> bool {
    let group = unsafe { libc::killpg(pid as i32, 0) == 0 };
    group || alive(pid)
}

/// Stop process groups: ask all of them at once, give them `grace` seconds between them, then make the ones that
/// are left. Only a group whose runner is still alive is made to: the runner recorded that process id moments
/// ago, so it is the agent's. One whose runner is gone is only asked, as an orphan is anywhere else in kfk.
pub fn stop_groups(pids: &[(i64, Option<i64>)], grace: u64) {
    for (p, _) in pids {
        unsafe { libc::killpg(*p as i32, libc::SIGTERM) };
    }
    let end = Instant::now() + Duration::from_secs(grace);
    while pids.iter().any(|(p, _)| group_alive(*p)) && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(100));
    }
    for (p, _) in pids.iter().filter(|(p, runner)| group_alive(*p) && runner.map(alive).unwrap_or(false)) {
        unsafe { libc::killpg(*p as i32, libc::SIGKILL) };
    }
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
