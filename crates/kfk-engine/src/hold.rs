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
    /// Attempts already started, and process groups still alive after the stop request.
    pub started: usize,
    pub still_running: String,
}

pub(crate) fn line(t: &Task, run: &Option<Run>) -> String {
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

/// Recover what dead runners left behind (see `Store::reconcile`): their tasks go back to todo, the agents and
/// checks their attempts left running are stopped, and then those attempts are ended as lost. Everything that
/// looks for dead runners (the keeper, `kfk status`, `kfk wait`, `kfk run`, `kfk exec`) goes through here, so
/// nothing can requeue a task and leave its agent at work. Returns how many tasks went back to todo.
pub fn recover(s: &Store) -> Result<i64> {
    recover_within(s, ORPHAN_GRACE)
}

/// The same, waiting up to `grace` seconds for what was asked to stop before making it (see `stop_groups`). A
/// runner is known dead by its process id and when it started, where that is on record.
///
/// An attempt is ended only after what it had at work was stopped: while it is on record as running, no other
/// attempt of its task begins. One of which something is surely still there after all that (the very process that
/// was recorded, or the very process it had at work) stays as it is, and the next recovery takes it up again. One that was only asked, and is still
/// there, is ended with that said in its note: it is known by a process group's id alone, and nothing more can be
/// done about it from here.
pub fn recover_within(s: &Store, grace: u64) -> Result<i64> {
    let left = std::cell::RefCell::new(vec![]);
    // (what was named is stopped also when the recovery itself failed part-way)
    let recovered = s.reconcile(&kfk_util::alive_as, &|l| left.borrow_mut().push(l));
    let left = left.into_inner();
    let still = stop_groups(&left, grace);
    // (surely still there: the very process on record, or the very process the attempt had at work)
    let there = |l: &&Left| (l.start.is_some() && kfk_util::started(l.pid) == l.start) || l.work.is_some_and(|w| kfk_util::started(w.0) == Some(w.1));
    for l in left.iter().filter(|l| !there(l)) {
        let more = if still.contains(&l.pid) { format!("; process group {} was asked to stop and is still there", l.pid) } else { String::new() };
        s.run_end(l.run, "lost", None, &format!("its runner died{more}"))?;
        // (what an attempt on an API key used counts against its owner's amount, so it is read here, where nobody else
        // will; a file that cannot be read or written keeps none of the others from being ended)
        if let Some(run) = s.run(l.run).ok().filter(|r| r.on_key()) {
            let _ = account_late(s, &run);
        }
    }
    recovered
}

/// What to note on an attempt of what it left running, from what carries a mark on this machine (see
/// `kfk_util::carrying` for what is not shown): each process that carries this attempt's mark, as `name (process
/// id)`; nothing when there is none. This is for saying so. Nothing of it is stopped: kfk cannot tell what was
/// forgotten from what others use, such as a server that a tool starts once and that every agent on the machine
/// then talks to.
pub fn left_note(carrying: Option<Vec<kfk_util::Carrier>>, mark: &str) -> Option<String> {
    let name = |command: &str| command.split(' ').next().unwrap_or_default().rsplit('/').next().unwrap_or_default().to_string();
    let Some(all) = carrying else { return Some("what it left running could not be looked for".to_string()) };
    let left: Vec<String> = all.iter().filter(|c| c.value == mark).map(|c| format!("{} ({})", name(&c.command), c.pid)).collect();
    (!left.is_empty()).then(|| format!("left running: {}", left.join(", ")))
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
/// process on record is still that very process (same id, same start), everything it has started (an agent's
/// tools run in sessions of their own), which is looked for while it can be asked after.
///
/// A process that is asked to stop may start something yet: a shell runs its handler, which clears up after it.
/// What is started then is not asked to stop. It has what is left of the grace to do its work, and is made to stop
/// with the rest when the grace is over.
///
/// Made to stop after `grace` seconds: what is surely the attempt's. That is the process on record with what it
/// had started, where it was that very process; what the attempt had at work (its agent, its check) with what
/// that had started, where that was that very process; and the group on record, where one of those two was in it,
/// or where the runner that recorded it moments ago is alive. A group whose leader had ended, with nothing of the
/// attempt's left to tell it by and its runner gone, is only asked: it is known by the group's id alone, which is
/// given out again like any process id. It is among what is said to be still there.
///
/// A process id on record that is another process's by now, by its start or by its owner, names nothing of the
/// attempt's: neither that process nor its group is asked, and it is looked at again before anything is made to.
pub fn stop_groups(left: &[Left], grace: u64) -> Vec<i64> {
    use kfk_util::Proc;
    let me = std::process::id() as i64;
    let other = |l: &Left| match kfk_util::process(l.pid) {
        Proc::Live(at, _) => l.start.is_some() && Some(at) != l.start,
        now => now == Proc::Others,
    };
    let groups: Vec<&Left> = left.iter().filter(|l| l.pid > 1 && l.pid <= i32::MAX as i64 && l.pid != me && !other(l)).collect();
    let it = |l: &&&Left| l.start.is_some() && kfk_util::started(l.pid) == l.start;
    let sure: Vec<i64> = groups.iter().filter(it).map(|l| l.pid).collect();
    // What the attempts had at work (an agent, a check), where that very process is still there: it is the
    // attempt's for sure, and so is the group it is in, also when the process on record is gone.
    // (not this process, should it be what an attempt has at work: neither it nor what it has started is the
    // attempt's to be stopped from here)
    let work: Vec<(i64, i64)> = left.iter().filter_map(|l| l.work).filter(|w| w.0 != me).collect();
    let still_it = |w: &&(i64, i64)| kfk_util::started(w.0) == Some(w.1);
    let anchored: Vec<i64> = work.iter().filter(still_it).filter_map(|w| if let Proc::Live(_, group) = kfk_util::process(w.0) { Some(group) } else { None }).collect();
    // what is surely the attempts', each with when it started
    let own = std::cell::RefCell::new(std::collections::BTreeSet::new());
    let look = || {
        for l in groups.iter().filter(it) {
            own.borrow_mut().insert((l.pid, l.start.unwrap_or_default()));
            own.borrow_mut().extend(kfk_util::below(l.pid));
        }
        for w in work.iter().filter(still_it) {
            own.borrow_mut().insert(*w);
            own.borrow_mut().extend(kfk_util::below(w.0));
        }
    };
    // Of it, what still runs: process ids. Never this process itself, which may be below what it is stopping (an
    // agent's own `kfk task pause --stop`, in a session of its own as an agent's tools are. One that is in the
    // group on record, as a check's own would be, is asked to stop with that group like the rest of it).
    let there = || {
        look();
        own.borrow().iter().filter(|c| c.0 != me && kfk_util::started(c.0) == Some(c.1)).map(|c| c.0).collect::<Vec<i64>>()
    };
    let within = |secs: u64, gone: &dyn Fn() -> bool| {
        let end = Instant::now() + Duration::from_secs(secs);
        while !gone() && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(100));
        }
    };
    // each is asked once: the groups on record as one each, and what is in other groups by itself
    let in_them = |p: &i64| matches!(kfk_util::process(*p), Proc::Live(_, group) if groups.iter().any(|l| l.pid == group));
    let apart: Vec<i64> = there().into_iter().filter(|p| !in_them(p)).collect();
    groups.iter().for_each(|l| unsafe { libc::killpg(l.pid as i32, libc::SIGTERM); });
    apart.iter().for_each(|p| unsafe { libc::kill(*p as i32, libc::SIGTERM); });
    within(grace, &|| there().is_empty() && !groups.iter().any(|l| group_alive(l.pid)));
    there().iter().for_each(|p| unsafe { libc::kill(*p as i32, libc::SIGKILL); });
    let vouched = |l: &Left| sure.contains(&l.pid) || anchored.contains(&l.pid) || l.runner.map(|r| kfk_util::alive_as(r, l.runner_start)).unwrap_or(false);
    let mut still = vec![];
    for l in groups.iter().filter(|l| !other(l) && unsafe { libc::killpg(l.pid as i32, 0) == 0 }) {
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
    let still = stop_groups(&p.stop, 5).iter().map(|pid| pid.to_string()).collect::<Vec<_>>().join(", ");
    // an attempt that had begun was ended, whether or not its process was on record yet; a task that was only
    // claimed is left to its runner, which waits
    let (label, n, ended) = (s.task(id)?.label, p.at_work.len(), p.at_work.iter().filter(|x| x.1.is_some()).count());
    let mut says = match (p.done, how) {
        (false, _) => format!("{label} has {n} agent(s) at work"),
        _ if n == 0 => format!("{label} paused"),
        (_, How::Stop) => format!("{label} paused; {ended} agent(s) stopped, their attempts are not counted{}", if ended < n { format!("; {} about to start will wait", n - ended) } else { String::new() }),
        _ => format!("{label} paused; {n} agent(s) finish the attempt they are on, then nothing new starts"),
    };
    if !still.is_empty() {
        // only asked: known by a process group's id alone, with no runner alive to vouch for it
        says.push_str(&format!("; still there after being asked to stop: process {still}"));
    }
    Ok(Did { paused: p.done, at_work: p.at_work.iter().map(|(t, r)| line(t, r)).collect(), started: ended, still_running: still, says })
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
