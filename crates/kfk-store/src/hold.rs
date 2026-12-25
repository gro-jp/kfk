//! holding work: a paused ticket holds itself and everything beneath it until it is resumed
use crate::{model::{Left, Run, Task}, Store};
use anyhow::Result;
use kfk_util::now;
use rusqlite::params;

/// what to do about the agents at work at or under a ticket when it is paused
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum How {
    /// pause only if nothing is at work; otherwise change nothing, so that whoever asked can decide
    IfIdle,
    /// end what is running now
    Stop,
    /// let the attempts in flight run to their end
    Finish,
}

/// what a pause found, and did
pub struct Paused {
    /// false when agents were at work and the caller had not said how: nothing was changed
    pub done: bool,
    /// the tasks an agent was on, each with its running attempt if one had begun
    pub at_work: Vec<(Task, Option<Run>)>,
    /// For each attempt that was ended: the attempt, the process to stop (its agent, or its check), when it
    /// started and the runner that recorded it. The caller stops them.
    pub stop: Vec<Left>,
    /// Where this held the fleet, or found it held: since when it is held, which is how that hold is known from
    /// one that is set after it was lifted. `None` for a ticket's pause, and where nothing was changed.
    pub since: Option<f64>,
}

impl Store {
    /// the paused ticket that holds this one: itself, or the nearest one above it
    pub fn held_by(&self, id: i64) -> Result<Option<Task>> {
        Ok(std::iter::once(self.task(id)?).chain(self.ancestors(id)?).find(|t| t.paused))
    }

    /// The tasks at or under a ticket that an agent is on right now: every task with a running attempt, whatever
    /// its status has been set to meanwhile, and every task a runner has claimed but not yet begun.
    pub fn at_work(&self, id: i64) -> Result<Vec<(Task, Option<Run>)>> {
        let mut running = self.running()?;
        let mut v = vec![];
        for t in std::iter::once(self.task(id)?).chain(self.descendants(id)?) {
            let run = running.iter().rposition(|r| r.task == t.id).map(|i| running.remove(i));
            if t.status == "running" || run.is_some() {
                v.push((t, run));
            }
        }
        Ok(v)
    }

    /// Pause a ticket: from now on nothing at or under it is claimed and no attempt begins. What it found and what
    /// it did are decided in one transaction, so nothing can start in between.
    ///
    /// With `How::Stop`, each running attempt ends as `paused` and is not counted, and its task goes back to todo;
    /// the caller stops the processes named in `stop`. A task that was claimed but had no attempt yet is left to
    /// its runner, which waits while the task is held. With `How::Finish` the attempts in flight run to their end,
    /// and a task whose check then passes is done all the same.
    pub fn pause(&self, id: i64, how: How) -> Result<Paused> {
        self.tx(|| {
            let at_work = self.at_work(id)?;
            if how == How::IfIdle && !at_work.is_empty() {
                return Ok(Paused { done: false, at_work, stop: vec![], since: None });
            }
            self.c.execute("update tasks set paused=1, updated=?1 where id=?2", params![now(), id])?;
            let stop = if how == How::Stop { self.cut(&at_work, "stopped: its ticket was paused", "paused")? } else { vec![] };
            self.event(Some(id), "paused", match how { How::Stop if !stop.is_empty() => "agents stopped", _ if at_work.is_empty() => "", _ => "attempts in flight finish" });
            Ok(Paused { done: true, at_work, stop, since: None })
        })
    }

    /// End each attempt that has begun among `at_work`, as `paused` with this `note`: it is not counted, and its task
    /// goes back to todo, on record as requeued for `why`. Returns what the caller is to stop: for each attempt its
    /// process, when that started, and the runner that recorded it. Within the caller's transaction.
    pub(crate) fn cut(&self, at_work: &[(Task, Option<Run>)], note: &str, why: &str) -> Result<Vec<Left>> {
        let mut stop = vec![];
        for (t, r) in at_work.iter().filter_map(|(t, r)| r.as_ref().map(|r| (t, r))) {
            // the runner that began the attempt (on attempts made by kfk up to v0.0.2: the task's runner)
            let (runner, runner_start) = r.runner.map(|p| (Some(p), r.runner_start)).unwrap_or((t.runner, t.runner_start));
            stop.push(Left { run: r.id, pid: r.pid.unwrap_or(0), start: r.pid_start, runner, runner_start, work: r.work });
            self.run_end(r.id, "paused", None, note)?;
            // only a task that is still that runner's: one dropped or blocked meanwhile stays as it was set, and
            // one that another runner has taken since is that runner's, with no attempt of its own to stop
            let back = self.c.execute(&format!("update tasks set status='todo', result={}, runner=null, runner_born=null, attempts=max(0,attempts-1), updated=?1 where id=?2 and status='running' and runner is ?3", crate::STILL_SAID), params![now(), t.id, runner])?;
            if back == 1 {
                self.event(Some(t.id), "requeued", why);
            }
        }
        Ok(stop)
    }

    pub fn resume(&self, id: i64) -> Result<()> {
        self.c.execute("update tasks set paused=0, updated=?1 where id=?2", params![now(), id])?;
        self.event(Some(id), "resumed", "");
        Ok(())
    }
}
