//! holding work: a paused ticket holds itself and everything beneath it until it is resumed
use crate::{model::{Run, Task}, Store};
use anyhow::Result;
use kfk_util::now;
use rusqlite::params;

impl Store {
    /// the paused ticket that holds this one: itself, or the nearest one above it
    pub fn held_by(&self, id: i64) -> Result<Option<Task>> {
        Ok(std::iter::once(self.task(id)?).chain(self.ancestors(id)?).find(|t| t.paused))
    }

    /// the tasks at or under a ticket that an agent is on right now, each with its running attempt if it has begun
    pub fn at_work(&self, id: i64) -> Result<Vec<(Task, Option<Run>)>> {
        let mut v = vec![];
        for t in std::iter::once(self.task(id)?).chain(self.descendants(id)?).filter(|t| t.status == "running") {
            let run = self.runs_of(t.id)?.into_iter().rev().find(|r| r.status == "running");
            v.push((t, run));
        }
        Ok(v)
    }

    /// Pause a ticket: from now on nothing at or under it is claimed and no attempt begins. With `stop`, what
    /// agents are doing there is given up at once: each running attempt ends as `paused` and is not counted, and
    /// its task goes back to todo. Returns the processes (agents and checks) the caller must stop. Without `stop`
    /// the attempts in flight run to their end, and a task whose check then passes is done all the same.
    pub fn pause(&self, id: i64, stop: bool) -> Result<Vec<i64>> {
        self.tx(|| {
            let mut pids = vec![];
            self.c.execute("update tasks set paused=1, updated=?1 where id=?2", params![now(), id])?;
            for (t, run) in self.at_work(id)?.into_iter().filter(|_| stop) {
                if let Some(r) = &run {
                    pids.extend(r.pid);
                    self.run_end(r.id, "paused", None, "stopped: its ticket was paused")?;
                }
                self.c.execute("update tasks set status='todo', runner=null, attempts=max(0,attempts-?1), updated=?2 where id=?3", params![run.is_some() as i64, now(), t.id])?;
                self.event(Some(t.id), "requeued", "paused");
            }
            self.event(Some(id), "paused", if stop { "agents stopped" } else { "attempts in flight finish" });
            Ok(pids)
        })
    }

    pub fn resume(&self, id: i64) -> Result<()> {
        self.c.execute("update tasks set paused=0, updated=?1 where id=?2", params![now(), id])?;
        self.event(Some(id), "resumed", "");
        Ok(())
    }

    /// a runner whose task is held gives it back: todo again, with what it has tried so far still counted
    pub fn release(&self, id: i64) -> Result<()> {
        self.c.execute("update tasks set status='todo', runner=null, updated=?1 where id=?2 and status='running'", params![now(), id])?;
        Ok(())
    }
}
