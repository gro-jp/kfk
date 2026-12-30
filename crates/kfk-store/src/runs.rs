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
    /// the attempts that ended from `since` on and before `until`
    pub fn runs_ended(&self, since: f64, until: f64) -> Result<Vec<Run>> {
        self.list("select * from runs where ended>=?1 and ended<?2 order by id", [since, until], rows::run)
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
    /// meanwhile (paused, lost) is not begun. The kind of its account is put on record with it. True when this process
    /// is now the attempt.
    pub fn admit(&self, id: i64, pid: i64) -> Result<bool> {
        Ok(self.c.execute("update runs set pid=?1, pid_start=?3, kind=(select a.kind from accounts a where a.slot=runs.slot) where id=?2 and status='running' and pid is null", params![pid, id, kfk_util::started(pid)])? == 1)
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
    /// The check of a running attempt says "not yet": from now on its agent's place is free. Once, at the first.
    pub fn run_pending(&self, id: i64) -> Result<()> {
        self.c.execute("update runs set pending_since=?1 where id=?2 and status='running' and pending_since is null", params![now(), id])?;
        Ok(())
    }
    /// The task of an attempt whose agent did its work is set aside, uncounted, in one write with the attempt's end:
    /// its check said "not yet" for as long as it is given, or that what it needs is not there. Another model would
    /// not mend it, so no other attempt is begun. True when the task was still this runner's.
    pub fn set_aside(&self, run: i64, tid: i64, runner: i64, rc: i64, note: &str, result: &str) -> Result<bool> {
        self.tx(|| {
            self.run_end(run, "fail", Some(rc), note)?;
            self.unattempt(tid, runner)?;
            self.finish(tid, runner, "blocked", result)
        })
    }
    /// what an attempt's agent spent, and where its session said it had its key from (nothing, where it did not say)
    pub fn run_usage(&self, id: i64, p: &kfk_stream::Parsed) -> Result<()> {
        self.c.execute(
            "update runs set in_tok=?1, cw_tok=?2, cr_tok=?3, out_tok=?4, cost=?5, turns=?6, compactions=?7, src=nullif(?8,'') where id=?9",
            params![p.input, p.cw, p.cr, p.out, p.cost, p.turns, p.compactions, p.key_source, id],
        )?;
        Ok(())
    }
    /// the end of an attempt; one that has already ended (paused, lost) keeps the end it has
    pub fn run_end(&self, id: i64, status: &str, rc: Option<i64>, note: &str) -> Result<()> {
        self.c.execute("update runs set status=?1, check_rc=?2, ended=?3, note=?4 where id=?5 and status='running'", params![status, rc, now(), note, id])?;
        Ok(())
    }
    /// The slots where the last attempt of the task ended at the account's limit, or was refused there, of the
    /// attempts that began after run `after`: as (the slot, when that attempt ended, its note, whether an attempt of
    /// the task has failed its check since), the one that ended first before the others. A slot that has served an
    /// attempt of the task since is not among them. (Which attempts are meant, and which is the last, goes by the
    /// order of the runs and not by the clock: one that is set back makes no attempt older than the moment it is
    /// compared with.)
    pub fn limited_after(&self, tid: i64, after: i64) -> Result<Vec<(i64, f64, String, bool)>> {
        let last = "select slot, ended, note, exists (select 1 from runs where task=r.task and id>r.id and status='fail') \
                    from runs r where task=?1 and status='limit' and id>?2 \
                    and not exists (select 1 from runs where task=r.task and slot=r.slot and id>r.id) order by 2, 1";
        self.list(last, params![tid, after], |r| Ok((r.get(0)?, r.get(1)?, r.get::<_, Option<String>>(2)?.unwrap_or_default(), r.get(3)?)))
    }
    /// the note of the last attempt on a slot, of any task, that ended at the account's limit or was refused there, if it
    /// ended at `since` or later
    pub fn last_limit(&self, slot: i64, since: f64) -> Result<Option<String>> {
        Ok(self.c.query_row("select note from (select coalesce(note,'') note, ended from runs where slot=?1 and status='limit' order by id desc limit 1) where ended>=?2", params![slot, since], |r| r.get(0)).optional()?)
    }
    /// the run that was begun last, of any task; 0 where there is none yet
    pub fn last_run(&self) -> Result<i64> {
        Ok(self.c.query_row("select coalesce(max(id),0) from runs", [], |r| r.get(0))?)
    }
    /// the last attempt before this one that failed its check: its directory, and where it worked
    pub fn last_failed(&self, tid: i64, before: i64) -> Result<Option<(String, String)>> {
        // (the last attempt that was judged; not when its check said "not yet" or that what it needs is not there: the
        // agent's work was not at fault, and what an earlier one failed over is not the state of the work any more)
        let last: Option<(String, String, i64)> = self.c.query_row("select dir, wd, check_rc from runs where task=?1 and id<?2 and check_rc is not null order by id desc limit 1", params![tid, before], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).optional()?;
        Ok(last.filter(|l| ![0, 75, 69].contains(&l.2)).map(|l| (l.0, l.1)))
    }
    /// the tasks whose attempt only waits for its check to say yes or no
    pub fn pending_tasks(&self) -> Result<Vec<i64>> {
        self.list("select task from runs where status='running' and pending_since is not null", [], |r| r.get(0))
    }
}
