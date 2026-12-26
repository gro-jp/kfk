//! The loop that runs the work under a ticket (`kfk exec`): one per ticket is on record, so that a second
//! `kfk exec` on the ticket waits for the first one's loop and starts none of its own. A loop takes its record off
//! as it ends by itself. One that is ended from outside leaves it. `kfk up` starts such a loop again where `kfk down`
//! ended it (the record is marked) or the machine was restarted under it; one that was killed, or that crashed, is
//! not started again, and its record is taken off.
use crate::Store;
use anyhow::Result;
use rusqlite::{params, OptionalExtension};

/// a loop on record: the ticket it runs, its process and when that started, and how many runners at a time it was
/// asked for (0: as many as `max_agents` allows)
#[derive(Debug, Clone, PartialEq)]
pub struct Loop {
    pub task: i64,
    pub pid: i64,
    pub born: Option<i64>,
    pub jobs: i64,
    /// `kfk down` ended it: `kfk up` starts it again
    pub down: bool,
}

impl Store {
    /// the loop on record for a ticket, as (process id, when that process started)
    pub fn exec_loop(&self, task: i64) -> Result<Option<(i64, Option<i64>)>> {
        Ok(self.c.query_row("select pid, born from loops where task=?1", [task], |r| Ok((r.get(0)?, r.get(1)?))).optional()?)
    }
    /// every loop on record, by ticket
    pub fn exec_loops(&self) -> Result<Vec<Loop>> {
        self.list("select task, pid, born, coalesce(jobs,0), coalesce(down,0) from loops order by task", [], |r| Ok(Loop { task: r.get(0)?, pid: r.get(1)?, born: r.get(2)?, jobs: r.get(3)?, down: r.get::<_, i64>(4)? != 0 }))
    }
    /// this process is the loop of the ticket now, asked for `jobs` runners at a time
    pub fn exec_loop_put(&self, task: i64, pid: i64, born: Option<i64>, jobs: i64) -> Result<()> {
        self.c.execute("insert into loops(task,pid,born,jobs) values(?1,?2,?3,?4) on conflict(task) do update set pid=excluded.pid, born=excluded.born, jobs=excluded.jobs, down=null", params![task, pid, born, jobs])?;
        Ok(())
    }
    /// `kfk down` ends the loop of the ticket, which is this process: marked, so that `kfk up` starts it again
    pub fn exec_loop_down(&self, task: i64, pid: i64) -> Result<()> {
        self.c.execute("update loops set down=1 where task=?1 and pid=?2", params![task, pid])?;
        Ok(())
    }
    /// the record of a ticket's loop is taken off, whoever's it is: the ticket has no work left to start a loop for
    pub fn exec_loop_drop(&self, task: i64) -> Result<()> {
        self.c.execute("delete from loops where task=?1", [task])?;
        Ok(())
    }
    /// This process takes the ticket's loop, unless another process has it that is alive (`alive`, by its id and
    /// when it started): then that one's id is returned and nothing changes. Decided in one transaction, so that of
    /// two loops started at the same moment one runs the ticket and the other waits for it.
    ///
    /// A record that names this very process, by its id and by when it started, stands as it is. A loop that goes
    /// on as the kfk that was installed since it started is the same process (`kfk _exec`), and takes its loop
    /// again as that kfk: a mark that `kfk down` put on the record a moment before is not taken off by it, or
    /// `kfk up` would not start again the loop that `kfk down` ends next.
    pub fn exec_loop_take(&self, task: i64, pid: i64, born: Option<i64>, jobs: i64, alive: &dyn Fn(i64, Option<i64>) -> bool) -> Result<Option<i64>> {
        self.tx(|| {
            let on_record = self.exec_loop(task)?;
            if let Some((other, _)) = on_record.filter(|(other, since)| *other != pid && alive(*other, *since)) {
                return Ok(Some(other));
            }
            if born.is_none() || on_record != Some((pid, born)) {
                self.exec_loop_put(task, pid, born, jobs)?;
            }
            Ok(None)
        })
    }
    /// the loop has ended: it is taken off the record if the record is still its own
    pub fn exec_loop_end(&self, task: i64, pid: i64) -> Result<()> {
        self.c.execute("delete from loops where task=?1 and pid=?2", params![task, pid])?;
        Ok(())
    }
}
