//! runs: one row per agent attempt
use crate::{model::Run, rows, Store};
use anyhow::Result;
use kfk_util::now;
use rusqlite::{params, OptionalExtension};

impl Store {
    pub fn run(&self, id: i64) -> Result<Run> {
        Ok(self.c.query_row("select * from runs where id=?1", [id], rows::run)?)
    }
    pub fn runs_of(&self, task: i64) -> Result<Vec<Run>> {
        self.list("select * from runs where task=?1 order by id", [task], rows::run)
    }
    pub fn runs_since(&self, since: f64) -> Result<Vec<Run>> {
        self.list("select * from runs where started>?1 order by id", [since], rows::run)
    }
    /// The check failed: the attempt ends as failed. Its runner lived through an attempt, so the deaths counted
    /// against the task are forgotten (three in a row set it aside; a verdict in between starts the count again).
    pub fn failed(&self, run: i64, tid: i64, runner: i64, rc: i64, note: &str) -> Result<()> {
        self.tx(|| {
            self.run_end(run, "fail", Some(rc), note)?;
            self.c.execute("update tasks set deaths=0 where id=?1 and status='running' and runner=?2", params![tid, runner])?;
            Ok(())
        })
    }
    /// add to what is noted on an attempt, after its verdict
    pub fn run_noted(&self, id: i64, more: &str) -> Result<()> {
        self.c.execute("update runs set note=case when coalesce(note,'')='' then ?1 else note||'; '||?1 end where id=?2", params![more, id])?;
        Ok(())
    }
    pub fn running(&self) -> Result<Vec<Run>> {
        self.list("select * from runs where status='running' order by id", [], rows::run)
    }
    /// for every ticket that was attempted: how many attempts, and their weighted tokens
    pub fn run_totals(&self) -> Result<std::collections::HashMap<i64, (i64, i64)>> {
        let mut m = std::collections::HashMap::new();
        for (task, w) in self.list("select task,in_tok,cw_tok,cr_tok,out_tok from runs order by id", [], |r| Ok((r.get::<_, i64>(0)?, kfk_util::weighted(r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))))? {
            let e = m.entry(task).or_insert((0, 0));
            *e = (e.0 + 1, e.1 + w);
        }
        Ok(m)
    }
    pub fn run_place(&self, id: i64, dir: &str, wd: &str) -> Result<()> {
        self.c.execute("update runs set dir=?1, wd=?2 where id=?3 and status='running'", params![dir, wd, id])?;
        Ok(())
    }
    /// The process that is an attempt puts itself on record, with when it started: `kfk _attempt`, which stays from
    /// before the agent starts until the verdict is given. Only an attempt that is still running and has no process
    /// yet takes one: so one process is the attempt, another that tries leaves, and an attempt that was ended
    /// meanwhile (paused, lost) is not begun. True when this process is now the attempt.
    pub fn admit(&self, id: i64, pid: i64) -> Result<bool> {
        Ok(self.c.execute("update runs set pid=?1, pid_start=?3 where id=?2 and status='running' and pid is null", params![pid, id, kfk_util::started(pid)])? == 1)
    }
    /// What a running attempt has at work now (its agent, then its check): that process's id and when it started,
    /// in one value. Nothing is put on record for a process whose start cannot be told, or for an attempt that has
    /// been ended.
    pub fn run_work(&self, id: i64, pid: i64) -> Result<()> {
        self.c.execute("update runs set work=?1 where id=?2 and status='running'", params![kfk_util::started(pid).map(|at| format!("{pid}:{at}")), id])?;
        Ok(())
    }
    /// The check passed: the attempt ends as passed and its task is done, in one write. Between the two a runner
    /// could die, and what it left (an attempt that passed under a task still running) was taken for a lost
    /// runner's work and run again. True when the task was still this runner's and is now done; false when it was
    /// taken away meanwhile (paused and stopped, dropped, requeued): then the task is left as it is, and the
    /// verdict that came late is put on record.
    pub fn pass(&self, run: i64, tid: i64, runner: i64, note: &str, result: &str) -> Result<bool> {
        self.tx(|| {
            self.run_end(run, "pass", Some(0), note)?;
            self.finish(tid, runner, "done", result)
        })
    }
    pub fn run_usage(&self, id: i64, p: &kfk_stream::Parsed) -> Result<()> {
        self.c.execute("update runs set in_tok=?1, cw_tok=?2, cr_tok=?3, out_tok=?4, cost=?5, turns=?6 where id=?7", params![p.input, p.cw, p.cr, p.out, p.cost, p.turns, id])?;
        Ok(())
    }
    /// the end of an attempt; one that has already ended (paused, lost) keeps the end it has
    pub fn run_end(&self, id: i64, status: &str, rc: Option<i64>, note: &str) -> Result<()> {
        self.c.execute("update runs set status=?1, check_rc=?2, ended=?3, note=?4 where id=?5 and status='running'", params![status, rc, now(), note, id])?;
        Ok(())
    }
    /// the directory of the newest earlier run of this task whose check failed
    /// the last attempt before this one that failed its check: its directory, and where it worked
    pub fn last_failed(&self, tid: i64, before: i64) -> Result<Option<(String, String)>> {
        Ok(self.c.query_row("select dir, wd from runs where task=?1 and id<?2 and check_rc is not null and check_rc!=0 order by id desc limit 1", params![tid, before], |r| Ok((r.get(0)?, r.get(1)?))).optional()?)
    }
}
