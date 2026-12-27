//! taking a task for running, the concurrency gate, and recovery of orphans
use crate::{model::{Gate, Left, Task}, paid::Key, rows, Store};
use anyhow::{bail, Result};
use kfk_util::now;
use rusqlite::params;
use std::collections::HashMap;

/// a runner as the claim records it, where the system says when its process started: "<process id>:<start>"
fn born(runner: i64) -> Option<String> {
    kfk_util::started(runner).map(|at| format!("{runner}:{at}"))
}

/// How kfk's own words began that it did not mark as such, up to v0.0.10.
const OLD: &str = "result like 'kfk could not run it: %' or result like 'waiting: no account has headroom %' or result like 'waiting: an earlier attempt of this task %' or result like 'waiting: git has not finished %' or result like 'waiting: % is not a whole worktree: %' or result like 'waiting: % is not a worktree that git has made: %'";

/// The attempts that hold a place among the agents: those running, but not one whose check only waits for something
/// outside (an older kfk counts those too, which is the safe side).
pub(crate) const AGENTS: &str = "status='running' and pending_since is null";

impl Store {
    fn take(&self, id: i64, runner: i64, from: &str) -> Result<bool> {
        self.tx(|| {
            let t = self.task(id)?;
            if !matches!(t.kind.as_str(), "task" | "sub") || !self.children(id)?.is_empty() {
                bail!("{} is a {} with tickets beneath it or meant to hold them: agents run tasks and sub tasks, so run what it holds (kfk exec {})", t.label, t.kind_name(), t.label);
            }
            if !t.runnable() {
                bail!("{} lacks a spec, a definition of done or a check command: an agent runs only against all three", t.label);
            }
            if self.held(id)? {
                return Ok(false);
            }
            let n = self.c.execute(&format!("update tasks set status='running', runner=?1, runner_born=?4, updated=?2, attempts=case when status='failed' then 0 else attempts end, deaths=case when status='todo' then deaths else 0 end where id=?3 and status in ({from})"), params![runner, now(), id, born(runner)])?;
            Ok(n == 1)
        })
    }
    /// Take a task for `runner`, the process that will run it. Exactly one caller wins; the winner's task is running
    /// under that process from the same moment, so a running task always has a runner that can be asked after (by
    /// its process id and, where the system says it, when it started: an id alone is given out again); and
    /// nobody wins a task that is paused or under a paused ticket, or any task while the fleet is held. Errors when
    /// it is not a task, or lacks a spec, a definition of done or a check. A task that failed or is blocked can be
    /// taken again: that is `kfk run`.
    pub fn claim(&self, id: i64, runner: i64) -> Result<bool> {
        self.take(id, runner, "'todo','blocked','failed'")
    }
    /// The same, for work that is queued only: what `kfk exec` takes. A task that someone blocked, or that failed,
    /// since exec last looked is left as it is.
    pub fn claim_queued(&self, id: i64, runner: i64) -> Result<bool> {
        self.take(id, runner, "'todo'")
    }
    /// the task is running under exactly this runner (`None`: under nobody, see `take_over`)
    fn under(&self, id: i64, runner: Option<i64>) -> Result<bool> {
        Ok(self.c.query_row("select count(*) from tasks where id=?1 and status='running' and runner is ?2", params![id, runner], |r| r.get::<_, i64>(0))? == 1)
    }
    /// The task is this runner's: running, under its name. Every write a runner makes carries the same condition,
    /// so one whose task was taken away changes nothing.
    pub fn mine(&self, id: i64, runner: i64) -> Result<bool> {
        self.under(id, Some(runner))
    }
    /// A kfk up to v0.0.2 claims a task for nobody and lets the runner it starts write its own name. Such a
    /// runner takes the task here, if it is still there to take. True when the task is this runner's afterwards.
    pub fn take_over(&self, id: i64, runner: i64) -> Result<bool> {
        self.c.execute("update tasks set runner=?1, runner_born=?3 where id=?2 and status='running' and runner is null", params![runner, id, born(runner)])?;
        self.mine(id, runner)
    }
    /// the concurrency gate and the account choice in one transaction, for the runner the task belongs to
    pub fn begin_run(&self, tid: i64, runner: i64, attempt: i64, model: &str, effort: &str, exclude: &[i64]) -> Result<Gate> {
        self.begin_run_or(tid, runner, attempt, model, effort, exclude, &[])
    }
    /// The same, for a runner that leaves the accounts `exclude` alone, of which `rested` could take the task by now: they
    /// refused it, and that is over. It goes back to one of these before the task goes to an API key, or waits for one.
    #[allow(clippy::too_many_arguments)]
    pub fn begin_run_or(&self, tid: i64, runner: i64, attempt: i64, model: &str, effort: &str, exclude: &[i64], rested: &[i64]) -> Result<Gate> {
        self.tx(|| {
            if !self.mine(tid, runner)? {
                return Ok(Gate::Lost);
            }
            if self.held(tid)? {
                return Ok(Gate::Held);
            }
            // One attempt at a time in a task's worktree. Another is still running there when the task was put back
            // by hand while its agent worked (reopened, failed, blocked): that attempt runs to its end first.
            let busy: i64 = self.c.query_row("select count(*) from runs where task=?1 and status='running'", [tid], |r| r.get(0))?;
            if busy > 0 {
                return Ok(Gate::Busy);
            }
            let n: i64 = self.c.query_row(&format!("select count(*) from runs where {AGENTS}"), [], |r| r.get(0))?;
            if n >= self.cfgi("max_agents") {
                return Ok(Gate::Full);
            }
            // (an API key costs money by use: it is looked at only where no subscription has room)
            let pick = |leave: &[i64]| self.pick_slot(model, leave, self.cfgi("agent_max_util") as f64, &HashMap::new());
            let (slot, allowed) = match pick(exclude)? {
                Some(slot) => (slot, None),
                None => {
                    let key = self.pick_key(tid, model, exclude)?;
                    let back = match key {
                        Key::None => None,
                        _ => pick(&exclude.iter().copied().filter(|slot| !rested.contains(slot)).collect::<Vec<_>>())?,
                    };
                    match (back, key) {
                        (Some(slot), _) => (slot, None),
                        (None, Key::Slot(slot, usd)) => (slot, Some(usd)),
                        (None, Key::Later(slot)) => return Ok(Gate::Spoken(slot)),
                        (None, Key::None) => return Ok(Gate::NoAccount),
                    }
                }
            };
            self.c.execute("insert into runs(task,attempt,slot,model,effort,status,started,runner,runner_start,mark,allowed) values(?1,?2,?3,?4,?5,'running',?6,?7,?8,lower(hex(randomblob(12))),?9)", params![tid, attempt, slot, model, effort, now(), runner, self.task(tid)?.runner_start, allowed])?;
            let run = self.c.last_insert_rowid();
            self.c.execute("update tasks set attempts=?1, updated=?2 where id=?3", params![attempt, now(), tid])?;
            Ok(Gate::Started { run, slot })
        })
    }
    /// what a running task is waiting for, shown as its result until the runner's last word
    pub fn waiting(&self, tid: i64, runner: i64, why: &str) -> Result<()> {
        self.c.execute("update tasks set result=?1, said=?1 where id=?2 and status='running' and runner=?3 and (result!=?1 or said is not ?1)", params![why, tid, runner])?;
        Ok(())
    }
    /// An attempt of the task begins. What kfk had said kept the task from running is over, and is taken off it: what
    /// it was waiting for, also where another runner had been the one that waited; and why kfk could not run it
    /// before it was reopened, which may say what to do about a state that is no more. What anyone else wrote stays.
    pub fn runs_again(&self, tid: i64, runner: i64) -> Result<()> {
        self.c.execute(&format!("update tasks set result='', said=null where id=?1 and status='running' and runner=?2 and (result=said or (said is null and ({OLD})))"), params![tid, runner])?;
        Ok(())
    }
    /// An attempt that never had a process (there was no place for it to work, or kfk could not be started): it ends as
    /// an error, and is not counted.
    pub fn never_ran(&self, run: i64, tid: i64, runner: i64, why: &str) -> Result<()> {
        self.tx(|| {
            self.run_end(run, "error", None, why)?;
            self.unattempt(tid, runner)
        })
    }
    /// The task's next attempt works in another worktree, on `branch`: not while an attempt of it is running, and not when
    /// it is on another one already. Those that are to begin where its branch was begin at the new one.
    pub fn next_tree(&self, t: &Task, next: i64, based: &[Task], branch: &str) -> Result<bool> {
        self.tx(|| {
            let free = "coalesce(tree,0)=?4 and not exists (select 1 from runs where task=?3 and status='running')";
            let n = self.c.execute(&format!("update tasks set tree=?1, updated=?2 where id=?3 and {free}"), params![next, now(), t.id, t.tree])?;
            for b in based.iter().filter(|_| n == 1) {
                self.c.execute("update tasks set base=?1, updated=?2 where id=?3", params![branch, now(), b.id])?;
                self.event(Some(b.id), "note", &format!("its base is {branch} now, which was {}", b.base));
            }
            Ok(n == 1)
        })
    }
    /// the tickets that are not over and whose base is one of these branches
    pub fn based_on(&self, branches: &[String]) -> Result<Vec<Task>> {
        let open = self.list("select * from tasks where base!='' and status not in ('done','cancelled') order by id", [], rows::task)?;
        Ok(open.into_iter().filter(|t| branches.iter().any(|b| *b == t.base.strip_prefix("refs/heads/").unwrap_or(&t.base))).collect())
    }
    pub fn unattempt(&self, tid: i64, runner: i64) -> Result<()> {
        self.c.execute("update tasks set attempts=max(0,attempts-1) where id=?1 and status='running' and runner=?2", params![tid, runner])?;
        Ok(())
    }
    /// The runner's last word on a task: written only while the task is still that runner's. A verdict that comes
    /// late (the task was requeued, given to another runner, paused, dropped) changes nothing and is put on record.
    pub fn finish(&self, tid: i64, runner: i64, status: &str, result: &str) -> Result<bool> {
        let n = self.c.execute("update tasks set status=?1, result=?2, said=case when ?1='blocked' then ?2 end, runner=null, runner_born=null, deaths=0, updated=?3 where id=?4 and status='running' and runner=?5", params![status, result, now(), tid, runner])?;
        self.event(Some(tid), if n == 1 { status } else { "late-verdict" }, &if n == 1 { result.to_string() } else { format!("{status} from runner {runner}, whose task this no longer is: {result}") });
        Ok(n == 1)
    }
    /// Set a task that waits to start to blocked, with the reason: only while it still waits. One that someone
    /// has taken, finished or dropped meanwhile is left alone. True when it was blocked.
    pub fn block_queued(&self, id: i64, why: &str) -> Result<bool> {
        let n = self.c.execute("update tasks set status='blocked', result=?1, said=?1, updated=?2 where id=?3 and status='todo'", params![why, now(), id])?;
        if n == 1 {
            self.event(Some(id), "blocked", why);
        }
        Ok(n == 1)
    }
    /// Recover what a dead runner left behind: the first of two steps. Returns how many tasks went back to todo.
    ///
    /// - A task that is running under a runner that no longer lives goes back to todo; the attempt that runner was
    ///   on, if any, is not counted. So does a task running under nobody: a kfk up to v0.0.2 claimed it and its
    ///   runner never took it (one that is only slow finds the task gone, and leaves).
    /// - Every attempt on record as running whose runner no longer lives is named to `stop`, wherever its task
    ///   stands by now (put back just now, dropped, closed by hand). So is one that names no runner (kfk up to
    ///   v0.0.2) and cannot be the attempt of whoever runs its task.
    ///
    /// Such an attempt **stays on record as running**. The caller stops what it had at work and then ends it
    /// (`run_end` as lost): the second step. Until then no other attempt of its task begins (`Gate::Busy`) and it
    /// counts against `max_agents`, as the agent that is still there should. A recovery that dies or fails between
    /// the steps leaves it as it was, and the next recovery names it again.
    ///
    /// `alive` is asked about a runner by its process id and when it started, where that is on record. What was
    /// seen is checked again before it is acted on, so a recovery that was overtaken (the task was requeued by
    /// another process and has a new runner by now; the attempt has just ended) changes nothing and names nothing.
    ///
    /// A task that cannot be put back (the store refused the write) does not hold up the others: they are put
    /// back, their attempts are named, and the error is returned at the end. The attempt of the task that stayed
    /// is not named: it and its task are taken up together by the next recovery.
    pub fn reconcile(&self, alive: &dyn Fn(i64, Option<i64>) -> bool, stop: &dyn Fn(Left)) -> Result<i64> {
        let (mut n, mut failed) = (0, Ok(()));
        for seen in self.list("select * from tasks where status='running'", [], rows::task)?.into_iter().filter(|t| !t.runner.map(|p| alive(p, t.runner_start)).unwrap_or(false)) {
            let requeue = || {
                if !self.under(seen.id, seen.runner)? {
                    return Ok(0);
                }
                // Its own attempt is not counted. Nor is one from before attempts named their runner, under a
                // claim from then (which recorded no start): under a later claim it was uncounted already, when
                // the runner of that time was found dead.
                let own = |r: &crate::Run| if r.runner.is_some() { r.runner == seen.runner } else { seen.runner_start.is_none() };
                let lost = self.runs_of(seen.id)?.iter().any(|r| r.status == "running" && own(r)) as i64;
                // a death is counted against the task itself, whoever notices it: three with no verdict in between
                // and exec stops starting it (a task claimed by a kfk before v0.0.3 that no runner took is not a death)
                self.c.execute(&format!("update tasks set status='todo', result={}, runner=null, runner_born=null, attempts=max(0,attempts-?1), deaths=coalesce(deaths,0)+?4, updated=?2 where id=?3", crate::STILL_SAID), params![lost, now(), seen.id, seen.runner.is_some() as i64])?;
                self.event(Some(seen.id), "requeued", if seen.runner.is_some() { "runner died" } else { "no runner took it" });
                Ok(1)
            };
            match self.tx(requeue) {
                Ok(back) => n += back,
                Err(e) => failed = Err(e),
            }
        }
        // (not the attempt of a task that is still running under that very runner: its task could not be put back.
        // That very runner: the same process id and, where both recorded it, the same start)
        let same = "t.runner is r.runner and (t.runner_born is null or r.runner_start is null or t.runner_born = r.runner||':'||r.runner_start)";
        let orphans = self.list(&format!("select r.* from runs r join tasks t on t.id=r.task where r.status='running' and r.runner is not null and not (t.status='running' and {same})"), [], rows::run)?.into_iter().filter(|r| !alive(r.runner.unwrap_or(0), r.runner_start));
        // An attempt that names no runner is from a kfk up to v0.0.2. Nobody will ever end it when its task is not
        // being run any more, or is being run by a runner of this version, whose attempts all name it.
        let unnamed = self.list("select r.* from runs r join tasks t on t.id=r.task where r.status='running' and r.runner is null and (t.status!='running' or t.runner_born is not null)", [], rows::run)?;
        // (it may have ended while it was being asked after: then there is nothing of it to stop)
        for seen in orphans.chain(unnamed).filter(|r| self.run(r.id).map(|now| now.status == "running").unwrap_or(false)) {
            stop(Left { run: seen.id, pid: seen.pid.unwrap_or(0), start: seen.pid_start, runner: None, runner_start: None, work: seen.work });
        }
        failed.map(|_| n)
    }
}
