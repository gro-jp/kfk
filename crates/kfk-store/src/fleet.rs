//! Holding the whole fleet: what `kfk down` sets and `kfk up` lifts. While the fleet is held nothing new starts
//! anywhere: no task is claimed, no attempt begins, a runner waits and an exec loop starts no runner. A ticket's own
//! pause (`hold`) is beside it and stays as it was. docs/shutdown.md says how a fleet is taken down.
use crate::{hold::Paused, model::{Run, Task}, rows, How, Store};
use anyhow::Result;
use kfk_util::now;
use rusqlite::{params, OptionalExtension};

/// For how long after an attempt ended as an error, or at a usage limit, its task is left to its runner
/// (`Store::release_claimed`), in seconds: longer than the runner takes to stop what the attempt left at work.
pub const SETTLE_S: f64 = 10.0;

/// the hold on the fleet: since when, and what was said of the agents that were at work (`stop`, `finish`, or
/// `idle` when there were none)
#[derive(Debug, Clone, PartialEq)]
pub struct Hold {
    pub since: f64,
    pub how: String,
    /// the process that last held the fleet (`kfk down`), and when it started; a hold of a kfk before v0.0.22 says
    /// neither
    pub pid: Option<i64>,
    pub born: Option<i64>,
    /// whether the `kfk down` that set the hold marks each loop that it ends (`Store::exec_loop_down`): false for
    /// a hold of a kfk before v0.0.22, whose loops are all to be started again
    pub marks: bool,
}

impl Store {
    /// the hold on the fleet, while it is held
    pub fn fleet_hold(&self) -> Result<Option<Hold>> {
        Ok(self.c.query_row("select since, how, pid, born, coalesce(marks,0) from hold where one=1", [], |r| Ok(Hold { since: r.get(0)?, how: r.get(1)?, pid: r.get(2)?, born: r.get(3)?, marks: r.get(4)? })).optional()?)
    }

    /// Nothing at this ticket starts now: the fleet is held, or the ticket is paused or under a paused one.
    pub fn held(&self, id: i64) -> Result<bool> {
        Ok(self.fleet_hold()?.is_some() || self.held_by(id)?.is_some())
    }

    /// The tasks an agent is on right now, anywhere: every task with a running attempt, whatever its status has been
    /// set to meanwhile, and every task a runner has claimed but not yet begun.
    pub fn at_work_everywhere(&self) -> Result<Vec<(Task, Option<Run>)>> {
        let mut running = self.running()?;
        let tasks = self.list("select * from tasks where status='running' or id in (select task from runs where status='running') order by id", [], rows::task)?;
        Ok(tasks.into_iter().map(|t| (running.iter().rposition(|r| r.task == t.id).map(|i| running.remove(i)), t)).map(|(run, t)| (t, run)).collect())
    }

    /// Hold the fleet: from now on nothing is claimed and no attempt begins, anywhere. What was found and what was
    /// done are decided in one transaction, so nothing can start in between.
    ///
    /// With `How::IfIdle` the fleet is held only if no attempt is running, and otherwise nothing is changed, so that
    /// whoever asked can say what is to become of the agents. With `How::Stop` each running attempt ends as `paused`
    /// and is not counted, and its task goes back to todo; the caller stops the processes named in `stop`. With
    /// `How::Finish` the attempts in flight run to their end, and a task whose check then passes is done all the same.
    ///
    /// A fleet that is held already stays held since when it was; how is as it was last said, and by whom (this
    /// process). Whether the loops are marked stays as the first to hold it said.
    pub fn hold_fleet(&self, how: How) -> Result<Paused> {
        self.tx(|| {
            let at_work = self.at_work_everywhere()?;
            if how == How::IfIdle && at_work.iter().any(|x| x.1.is_some()) {
                return Ok(Paused { done: false, at_work, stop: vec![], since: None });
            }
            let word = match how { How::Stop => "stop", How::Finish => "finish", How::IfIdle => "idle" };
            let me = std::process::id() as i64;
            self.c.execute(
                "insert into hold(one, since, how, pid, born, marks) values(1, ?1, ?2, ?3, ?4, 1) on conflict(one) do update set how=excluded.how, pid=excluded.pid, born=excluded.born",
                params![now(), word, me, kfk_util::started(me)],
            )?;
            let stop = if how == How::Stop { self.cut(&at_work, "stopped: the fleet was taken down", "the fleet was taken down")? } else { vec![] };
            let running = at_work.iter().filter(|x| x.1.is_some()).count();
            self.event(None, "hold", &match how {
                How::Stop if !stop.is_empty() => format!("{} agent(s) stopped", stop.len()),
                How::Finish if running > 0 => format!("{running} attempt(s) in flight"),
                _ => String::new(),
            });
            Ok(Paused { done: true, at_work, stop, since: self.fleet_hold()?.map(|h| h.since) })
        })
    }

    /// End what the agents are doing now, as `hold_fleet` does with `How::Stop`, under the hold that is on the fleet
    /// since `since`, and only under that one. `None` where it is there no longer: a `kfk up` lifted it, and the
    /// fleet may be held anew since. Nothing is changed then, and the fleet is not held again by this: a `kfk down`
    /// that waited is not the one to hold a fleet that was brought up meanwhile. Looked at and done in one
    /// transaction.
    pub fn cut_fleet(&self, since: f64) -> Result<Option<Paused>> {
        self.tx(|| {
            if self.fleet_hold()?.map(|h| h.since) != Some(since) {
                return Ok(None);
            }
            let at_work = self.at_work_everywhere()?;
            self.c.execute("update hold set how='stop' where one=1", [])?;
            let stop = self.cut(&at_work, "stopped: the fleet was taken down", "the fleet was taken down")?;
            self.event(None, "hold", &if stop.is_empty() { String::new() } else { format!("{} agent(s) stopped", stop.len()) });
            Ok(Some(Paused { done: true, at_work, stop, since: Some(since) }))
        })
    }

    /// Every task that a runner has claimed and that has no attempt running goes back to the queue, as nobody's: its
    /// runner finds it gone and leaves. Nothing had begun, so no attempt is uncounted, and no death is counted
    /// against the task. For a fleet that is held: such a runner would wait for the hold to be lifted, and a machine
    /// that is restarted meanwhile would leave its task to be found as one whose runner died. Returns those tasks,
    /// as they were.
    ///
    /// Only while the fleet is held, which is looked at in the same transaction: once the hold is lifted (`kfk up`,
    /// while a `kfk down` still waits), a runner that has claimed a task is about to begin its attempt, and nothing
    /// is taken from it.
    ///
    /// A task whose last attempt ended a moment ago (`SETTLE_S`) as an error, or at a usage limit, is left for now:
    /// its runner still has its word to give on it (that kfk could not run it, which sets it aside; that the attempt
    /// at a limit is not to be counted), and a task taken from it first would lose that word. The second number
    /// says how many were left so: whoever asked looks again.
    pub fn release_claimed(&self) -> Result<(Vec<Task>, usize)> {
        self.tx(|| {
            if self.fleet_hold()?.is_none() {
                return Ok((vec![], 0));
            }
            let held = self.list("select * from tasks where status='running' and not exists (select 1 from runs where task=tasks.id and status='running') order by id", [], rows::task)?;
            let settling = |t: &Task| -> Result<bool> { Ok(self.c.query_row("select count(*) from runs where task=?1 and status in ('error','limit') and ended>?2", params![t.id, now() - SETTLE_S], |r| r.get::<_, i64>(0))? > 0) };
            let (mut claimed, mut left) = (vec![], 0);
            for t in held {
                if settling(&t)? { left += 1 } else { claimed.push(t) }
            }
            for t in &claimed {
                self.c.execute(&format!("update tasks set status='todo', result={}, runner=null, runner_born=null, updated=?1 where id=?2", crate::STILL_SAID), params![now(), t.id])?;
                self.event(Some(t.id), "requeued", "the fleet was taken down");
            }
            Ok((claimed, left))
        })
    }

    /// Lift the hold on the fleet; returns the hold that was on, if one was.
    pub fn lift_hold(&self) -> Result<Option<Hold>> {
        let was = self.fleet_hold()?;
        if was.is_some() {
            self.c.execute("delete from hold", [])?;
            self.event(None, "hold", "lifted");
        }
        Ok(was)
    }
}
