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
/// (`Run::mark`). A process hands its environment on to what it starts, so what the attempt started carries it,
/// also in sessions of their own and as nobody's child. It is how kfk can say what an attempt left running.
pub const MARK: &str = "KFK_ATTEMPT";

/// Recover what dead runners left behind (see `Store::reconcile`): their tasks go back to todo, their unfinished
/// attempts are marked lost, and the agents and checks those attempts left running are stopped. Everything that
/// looks for dead runners (the keeper, `kfk status`, `kfk wait`, `kfk run`, `kfk exec`) goes through here, so
/// nothing can requeue a task and leave its agent at work. Returns how many tasks went back to todo.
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

/// What an attempt left running, as far as the system shows it: every process that carries the attempt's mark
/// (see `kfk_util::carrying` for what is not shown), each as `name (process id)`. This is for saying so. Nothing
/// of it is stopped: kfk cannot tell what was forgotten from what others use, such as a server that a tool starts
/// once and that every agent on the machine then talks to.
pub fn left_running(mark: &str) -> Vec<String> {
    let name = |command: &str| command.split(' ').next().unwrap_or_default().rsplit('/').next().unwrap_or_default().to_string();
    kfk_util::carrying(MARK).unwrap_or_default().iter().filter(|c| c.value == mark).map(|c| format!("{} ({})", name(&c.command), c.pid)).collect()
}

/// Something of the process group is still there: a member that runs, or the leader itself, which stays on the
/// books after it has exited until its runner has collected it. So a stop waits, within its grace, until the
/// process id no longer answers, which is what a script's `kill -0` and kfk's own `alive` look at.
fn group_alive(pid: i64) -> bool {
    let answers = unsafe { libc::killpg(pid as i32, 0) == 0 };
    answers || alive(pid)
}

/// Stop what attempts that were cut short left running (their ticket was paused with stop, or their runner died),
/// and say what still runs after that (process ids; empty when all is gone).
///
/// Asked to stop, all at once: the process group on record, which was the attempt's a moment ago; and, where the
/// process on record is still that very process (same id, same start), that process and everything it has
/// started, which is looked up first, while it can be asked after (an agent's tools run in sessions of their own).
///
/// Made to stop after `grace` seconds: what is surely the attempt's. That is the process on record with what it
/// had started, where it was that very process; and its group, where it was, or where the runner that recorded it
/// moments ago is alive. A group whose leader had ended and whose runner is gone is only asked: it is known by the
/// group's id alone, which is given out again like any process id. It is said to be still there.
pub fn stop_groups(left: &[Left], grace: u64) -> Vec<i64> {
    let me = std::process::id() as i64;
    // (a process id on record that is another process's by now, by its start or by its owner, names nothing of
    // the attempt's: neither that process nor its group is asked)
    let changed_hands = |l: &Left| l.start.is_some() && matches!(kfk_util::process(l.pid), kfk_util::Proc::Live(at, _) if Some(at) != l.start) || kfk_util::process(l.pid) == kfk_util::Proc::Others;
    let groups: Vec<&Left> = left.iter().filter(|l| l.pid > 1 && l.pid <= i32::MAX as i64 && l.pid != me && !changed_hands(l)).collect();
    let sure: Vec<i64> = groups.iter().filter(|l| l.start.is_some() && kfk_util::started(l.pid) == l.start).map(|l| l.pid).collect();
    let own: Vec<(i64, i64)> = sure.iter().flat_map(|p| kfk_util::started(*p).map(|at| (*p, at)).into_iter().chain(kfk_util::below(*p))).filter(|c| c.0 != me).collect();
    // of what is surely the attempt's, what still runs: process ids
    let there = || own.iter().filter(|c| kfk_util::started(c.0) == Some(c.1)).map(|c| c.0).collect::<Vec<i64>>();
    let each = |sig: i32| there().iter().for_each(|p| unsafe { libc::kill(*p as i32, sig); });
    let within = |secs: u64, gone: &dyn Fn() -> bool| {
        let end = Instant::now() + Duration::from_secs(secs);
        while !gone() && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(100));
        }
    };
    groups.iter().for_each(|l| unsafe { libc::killpg(l.pid as i32, libc::SIGTERM); });
    each(libc::SIGTERM);
    within(grace, &|| there().is_empty() && !groups.iter().any(|l| group_alive(l.pid)));
    each(libc::SIGKILL);
    let vouched = |l: &Left| sure.contains(&l.pid) || l.runner.map(|r| kfk_util::alive_as(r, l.runner_start)).unwrap_or(false);
    let mut still = vec![];
    for l in groups.iter().filter(|l| unsafe { libc::killpg(l.pid as i32, 0) == 0 }) {
        if vouched(l) {
            unsafe { libc::killpg(l.pid as i32, libc::SIGKILL) };
        } else {
            still.push(l.pid);
        }
    }
    within(grace, &|| there().is_empty()); // a busy machine takes a moment to take a process apart
    still.extend(there());
    still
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
