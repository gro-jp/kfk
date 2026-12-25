//! Taking the work of the whole fleet down, and up again: what `kfk down` and `kfk up` do about agents, runners
//! and the loops of `kfk exec`. docs/shutdown.md says how it goes.
use crate::prelude::*;
use kfk_store::How;

/// what holding the fleet did
pub struct Held {
    /// false when attempts were running and nobody had said what to do about them: nothing was changed
    pub held: bool,
    /// since when the fleet is held, where it is: by that this hold is known from a later one (`Paused::since`)
    pub since: Option<f64>,
    /// one line per attempt that was running when it was asked
    pub at_work: Vec<String>,
    /// how many of them were ended
    pub stopped: usize,
    /// process ids that are still there after being asked to stop
    pub still: Vec<i64>,
}

/// Hold the fleet (see `Store::hold_fleet`): from now on nothing new starts anywhere, until the hold is lifted.
/// `How::Stop` ends what agents are doing now, and their attempts are not counted; `How::Finish` lets them finish
/// their attempts; `How::IfIdle` holds only when no attempt is running and otherwise changes nothing, so that the
/// owner can be shown who is at work and choose.
pub fn hold_fleet(s: &Store, how: How) -> Result<Held> {
    Ok(held(s.hold_fleet(how)?))
}

/// End what the agents are doing now, under the hold that is on the fleet since `since` (see `Store::cut_fleet`).
/// `None` where that hold was lifted meanwhile: nothing was changed, and the fleet is not held again.
pub fn cut_fleet(s: &Store, since: f64) -> Result<Option<Held>> {
    Ok(s.cut_fleet(since)?.map(held))
}

fn held(p: kfk_store::Paused) -> Held {
    let still = stop_groups(&p.stop, ORPHAN_GRACE);
    let at_work = p.at_work.iter().filter(|x| x.1.is_some()).map(|(t, r)| line(t, r)).collect();
    Held { held: p.done, since: p.since, at_work, stopped: p.stop.len(), still }
}

/// one line per attempt that is running now, anywhere: `T-3.1 run 55 | sonnet/medium | 4m12s`
pub fn attempts_at_work(s: &Store) -> Result<Vec<String>> {
    Ok(s.at_work_everywhere()?.iter().filter(|x| x.1.is_some()).map(|(t, r)| line(t, r)).collect())
}

fn within(secs: u64, gone: &dyn Fn() -> bool) {
    let end = Instant::now() + Duration::from_secs(secs);
    while !gone() && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Let go of every task that a runner holds with no attempt running (see `Store::release_claimed`), and wait up to
/// `grace` seconds for those runners to find it out and leave. A task that is left to its runner for a moment more
/// (the runner still has its word to give on it) is looked at again within that time. Returns how many tasks went
/// back to the queue.
pub fn release(s: &Store, grace: u64) -> Result<usize> {
    let (end, mut n) = (Instant::now() + Duration::from_secs(grace), 0);
    loop {
        let (claimed, left) = s.release_claimed()?;
        n += claimed.len();
        within(end.saturating_duration_since(Instant::now()).as_secs(), &|| !claimed.iter().any(|t| t.runner.is_some_and(|p| kfk_util::alive_as(p, t.runner_start))));
        if left == 0 || Instant::now() >= end {
            return Ok(n);
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

/// End every loop of `kfk exec` that is running: each is asked to stop, and they are waited for up to `grace`
/// seconds. A loop that is ended so leaves its record, and by it `start_loops` starts it again. Returns the tickets
/// whose loops were ended, and the processes among them that are still there.
///
/// A loop is known by its process id and when that process started: a record whose process is gone names nothing
/// that runs, also when its id was given out again since.
pub fn end_loops(s: &Store, grace: u64) -> Result<(Vec<i64>, Vec<i64>)> {
    let live: Vec<_> = s.exec_loops()?.into_iter().filter(|l| l.pid > 1 && l.pid <= i32::MAX as i64 && kfk_util::alive_as(l.pid, l.born)).collect();
    for l in &live {
        // (marked first: a loop that is found gone with its mark is one that this ended)
        s.exec_loop_down(l.task, l.pid)?;
        unsafe { libc::kill(l.pid as i32, libc::SIGTERM) };
    }
    let there = || live.iter().filter(|l| kfk_util::alive_as(l.pid, l.born)).map(|l| l.pid).collect::<Vec<i64>>();
    within(grace, &|| there().is_empty());
    Ok((live.iter().map(|l| l.task).collect(), there()))
}

/// Every loop on record whose process is gone is one to start again: each is marked as those are that `kfk down`
/// ended, and `start_loops` goes by the mark. For whoever finds that what ended them ended the whole fleet, and
/// not one loop alone: `kfk up`, where no node is left though nothing took the fleet down (a logout ends
/// everything, and is no restart of the machine), and where a `kfk down` of before v0.0.22 did, which marked
/// nothing. The mark stays until the loop is started: also over a `kfk up` that could start none.
pub fn keep_loops(s: &Store) -> Result<()> {
    for l in s.exec_loops()?.into_iter().filter(|l| !kfk_util::alive_as(l.pid, l.born)) {
        s.exec_loop_down(l.task, l.pid)?;
    }
    Ok(())
}

/// Start again the loops on record whose process is gone, where kfk knows why it is gone: its record is marked
/// (`kfk down` ended it, or it went with the whole fleet: `keep_loops`), or it went with a machine that was
/// restarted (its process started before the machine did, `booted`; `None`: the system does not say when that
/// was). `start` launches the loop of one ticket, for so many runners at a time; the loop puts itself on record.
///
/// A loop that is gone for neither reason was killed by itself, or it crashed: whoever ended it did not ask for it
/// back, so it is not started again, and its record is taken off (left there, it would be started after the next
/// restart of the machine). So is a record whose ticket is closed, or is not there: nothing is left to run under it.
///
/// Returns the labels of the tickets whose loops were started, and of those whose loops were not.
pub fn start_loops(s: &Store, booted: Option<i64>, start: &mut dyn FnMut(&Task, i64) -> Result<()>) -> Result<(Vec<String>, Vec<String>)> {
    let (mut started, mut left) = (vec![], vec![]);
    for seen in s.exec_loops()?.into_iter() {
        if kfk_util::alive_as(seen.pid, seen.born) {
            continue;
        }
        // Its record is read again now that it is seen gone: `kfk down` marks a loop before it ends it, so the mark
        // of one that it ended a moment ago is there by now, whatever the list above said. A record that names
        // another process since is that one's, and is left to it: what is taken off is this process's record.
        let Some(l) = s.exec_loops()?.into_iter().find(|l| (l.task, l.pid) == (seen.task, seen.pid)) else { continue };
        let went_with_the_machine = matches!((l.born, booted), (Some(born), Some(up)) if born < up);
        match s.task(l.task) {
            Ok(t) if matches!(t.status.as_str(), "done" | "cancelled") => s.exec_loop_end(t.id, l.pid)?,
            Ok(t) if l.down || went_with_the_machine => {
                start(&t, l.jobs)?;
                started.push(t.label);
            }
            Ok(t) => {
                s.exec_loop_end(t.id, l.pid)?;
                left.push(t.label);
            }
            Err(_) => s.exec_loop_end(l.task, l.pid)?,
        }
    }
    Ok((started, left))
}
