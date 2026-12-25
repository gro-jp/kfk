//! the loop that runs the work under a ticket (`kfk exec`): one per ticket is on record, so that a second
//! `kfk exec` on the ticket waits for the first one's loop and starts none of its own
use crate::Store;
use anyhow::Result;
use rusqlite::{params, OptionalExtension};

impl Store {
    /// the loop on record for a ticket, as (process id, when that process started)
    pub fn exec_loop(&self, task: i64) -> Result<Option<(i64, Option<i64>)>> {
        Ok(self.c.query_row("select pid, born from loops where task=?1", [task], |r| Ok((r.get(0)?, r.get(1)?))).optional()?)
    }
    /// this process is the loop of the ticket now
    pub fn exec_loop_put(&self, task: i64, pid: i64, born: Option<i64>) -> Result<()> {
        self.c.execute("insert into loops(task,pid,born) values(?1,?2,?3) on conflict(task) do update set pid=excluded.pid, born=excluded.born", params![task, pid, born])?;
        Ok(())
    }
    /// This process takes the ticket's loop, unless another process has it that is alive (`alive`, by its id and
    /// when it started): then that one's id is returned and nothing changes. Decided in one transaction, so that of
    /// two loops started at the same moment one runs the ticket and the other waits for it.
    pub fn exec_loop_take(&self, task: i64, pid: i64, born: Option<i64>, alive: &dyn Fn(i64, Option<i64>) -> bool) -> Result<Option<i64>> {
        self.tx(|| {
            if let Some((other, _)) = self.exec_loop(task)?.filter(|(other, since)| *other != pid && alive(*other, *since)) {
                return Ok(Some(other));
            }
            self.exec_loop_put(task, pid, born)?;
            Ok(None)
        })
    }
    /// the loop has ended: it is taken off the record if the record is still its own
    pub fn exec_loop_end(&self, task: i64, pid: i64) -> Result<()> {
        self.c.execute("delete from loops where task=?1 and pid=?2", params![task, pid])?;
        Ok(())
    }
}
