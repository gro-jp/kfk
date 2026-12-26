//! tickets: goals, milestones, tasks and sub tasks
use crate::{model::{Task, TaskFilter}, rows, ticket::kind_for, Store};
use anyhow::{anyhow, bail, Result};
use kfk_util::now;
use rusqlite::{params, OptionalExtension};

/// every ticket beneath ?1, at any depth
const BELOW: &str = "with recursive d(id) as (select id from tasks where parent=?1 union select t.id from tasks t join d on t.parent=d.id)";

impl Store {
    /// add a ticket; its kind is the one in `t.kind`, else one level below its parent, else a task
    pub fn add_task(&self, t: &Task) -> Result<i64> {
        if !["mech", "impl", "hard", "deep"].contains(&t.class.as_str()) {
            bail!("class is one of mech, impl, hard, deep (got {:?})", t.class);
        }
        let parent = match t.parent { Some(p) => Some(self.task(p)?), None => None };
        // (what it reviews is a ticket there is)
        t.reviews.map(|piece| self.task(piece)).transpose()?;
        let kind = kind_for(&t.kind, parent.as_ref().map(|p| p.kind.as_str()))?;
        self.deps_ok(None, t.parent, &t.dep_ids())?;
        let insert = || {
            // splitting a task: not while an agent is on it; a failed or blocked one goes back to todo so its parts show
            if let Some(p) = parent.as_ref().filter(|p| p.kind == "task") {
                match self.task(p.id)?.status.as_str() {
                    "running" => bail!("{} is being run by an agent now: wait for it (kfk wait {}) before splitting it into sub tasks", p.label, p.label),
                    "failed" | "blocked" => drop(self.c.execute("update tasks set status='todo', updated=?1 where id=?2", params![now(), p.id])?),
                    _ => {}
                }
            }
            let num = self.next_num(kind, t.parent)?;
            let label = self.label_for(kind, num, parent.as_ref());
            let sql = "insert into tasks(parent,owner,title,spec,dod,chk,repo,base,class,model,effort,timeout_s,max_attempts,deps,created,updated,kind,num,label,tests,eval,reviews) values(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?15,?16,?17,?18,?19,?20,?21)";
            self.c.execute(sql, params![t.parent, t.owner, t.title, t.spec, t.dod, t.chk, t.repo, t.base, t.class, t.model, t.effort, t.timeout_s, t.max_attempts, t.deps, now(), kind, num, label, t.tests, t.eval, t.reviews])?;
            Ok(self.c.last_insert_rowid())
        };
        let id = self.tx(insert)?;
        self.event(Some(id), "add", &t.title);
        Ok(id)
    }
    /// a ticket by the store's own key; people and nodes name tickets by label (`find`)
    pub fn task(&self, id: i64) -> Result<Task> {
        self.c.query_row("select * from tasks where id=?1", [id], rows::task).optional()?.ok_or_else(|| anyhow!("no ticket with the key {id}"))
    }
    pub fn children(&self, parent: i64) -> Result<Vec<Task>> {
        self.list("select * from tasks where parent=?1 order by id", [parent], rows::task)
    }
    /// the tickets above this one, nearest first
    pub fn ancestors(&self, id: i64) -> Result<Vec<Task>> {
        let mut v: Vec<Task> = vec![];
        let mut up = self.task(id)?.parent;
        while let Some(t) = up.filter(|p| v.iter().all(|a| a.id != *p)).and_then(|p| self.task(p).ok()) {
            up = t.parent;
            v.push(t);
        }
        Ok(v)
    }
    /// a ticket cannot wait for itself, for a ticket above it or for one beneath it: none of those could ever finish
    pub(crate) fn deps_ok(&self, id: Option<i64>, parent: Option<i64>, deps: &[i64]) -> Result<()> {
        let mut family: Vec<i64> = id.into_iter().chain(parent).collect();
        if let Some(p) = parent {
            family.extend(self.ancestors(p)?.iter().map(|a| a.id));
        }
        if let Some(i) = id {
            family.extend(self.descendants(i)?.iter().map(|d| d.id));
        }
        match deps.iter().find(|d| family.contains(d)) {
            Some(d) => bail!("a ticket cannot depend on itself, on a ticket above it or on one beneath it ({})", self.task(*d)?.label),
            None => Ok(()),
        }
    }
    /// every ticket beneath this one, at any depth, oldest first
    pub fn descendants(&self, id: i64) -> Result<Vec<Task>> {
        self.list(&format!("{BELOW} select * from tasks where id in (select id from d) order by id"), [id], rows::task)
    }
    /// every ticket, oldest first
    pub fn all_tasks(&self) -> Result<Vec<Task>> {
        self.list(&format!("select {} from tasks order by id", rows::TASK.join(",")), [], rows::task_in_order)
    }
    pub fn tasks(&self, f: &TaskFilter) -> Result<Vec<Task>> {
        let mut q = String::from("select * from tasks where (?1 is null or owner=?1) and (?2 is null or parent=?2) and (?3 is null or status=?3) and (?4 is null or kind=?4)");
        if f.open {
            q += " and status in ('todo','running','blocked')";
        }
        q += " order by id desc limit ?5";
        let mut v = self.list(&q, params![f.owner, f.parent, f.status, f.kind, if f.limit > 0 { f.limit } else { 60 }], rows::task)?;
        v.reverse();
        Ok(v)
    }
    /// the tickets of a kind that were closed (done, failed or dropped) after `since`, the last one first
    pub fn closed_since(&self, kind: &str, since: f64, limit: i64) -> Result<Vec<Task>> {
        self.list("select * from tasks where kind=?1 and status in ('done','failed','cancelled') and updated>?2 order by updated desc, id desc limit ?3", params![kind, since, limit], rows::task)
    }
    /// set one field; `parent` and `deps` take tickets as they are written (`G-1`, `T-3,T-4`)
    pub fn set_field(&self, id: i64, key: &str, val: &str) -> Result<()> {
        let t = self.task(id)?;
        let (col, val) = match key {
            "check" => ("chk", val.to_string()),
            // A whole number, or no value, which takes the ticket's own off so that the setting holds again. These
            // columns hold numbers: with anything else written there the ticket can no longer be read, by any
            // command, and neither can a list that holds it.
            "timeout" | "max_attempts" => {
                let n = match val.trim() {
                    "" => None,
                    n => match n.parse::<i64>() {
                        Ok(n) => Some(n),
                        Err(_) => bail!("{key} is a whole number, or nothing ({key}=) to go by the setting again: not {val:?}"),
                    },
                };
                self.c.execute(&format!("update tasks set {}=?1, updated=?2 where id=?3", if key == "timeout" { "timeout_s" } else { key }), params![n, now(), id])?;
                return Ok(());
            }
            // What the ticket says of how it stands: set by hand, or with no value taken off, where a status given
            // by hand left one that no longer holds. What it said before stays in its history, as a note. A ticket
            // that is closed keeps the time it was closed at: its result is put right, it is not closed anew.
            "result" => {
                let closed = matches!(t.status.as_str(), "done" | "failed" | "cancelled");
                self.c.execute("update tasks set result=?1, updated=?2 where id=?3", params![val, if closed { t.updated } else { now() }, id])?;
                if !t.result.is_empty() && t.result != val {
                    self.event(Some(id), "note", &format!("its result was set by hand; it had said: {}", t.result));
                }
                return Ok(());
            }
            "title" | "spec" | "dod" | "tests" | "eval" | "repo" | "base" | "class" | "model" | "effort" | "owner" => (key, val.to_string()),
            "deps" => {
                let ids = val.split([',', ' ']).filter(|d| !d.is_empty()).map(|d| self.find(d).map(|t| t.id)).collect::<Result<Vec<_>>>()?;
                self.deps_ok(Some(id), t.parent, &ids)?;
                ("deps", ids.iter().map(|d| d.to_string()).collect::<Vec<_>>().join(","))
            }
            "parent" => {
                let p = self.find(val)?;
                if t.kind == "sub" || kind_for(&t.kind, Some(&p.kind)).is_err() {
                    bail!("{} cannot move under {}: a milestone moves under a goal, a task under a milestone", t.label, p.label);
                }
                let moved: Vec<Task> = std::iter::once(t.clone()).chain(self.descendants(id)?).collect();
                let above: Vec<Task> = std::iter::once(p.clone()).chain(self.ancestors(p.id)?).collect();
                let waits = |who: &[Task], whom: &[Task]| who.iter().any(|a| a.dep_ids().iter().any(|d| whom.iter().any(|b| b.id == *d)));
                if waits(&moved, &above) || waits(&above, &moved) {
                    bail!("{} cannot move under {}: one would then wait for a ticket it is under, or that is under it (kfk task show {} for its deps)", t.label, p.label, t.label);
                }
                ("parent", p.id.to_string())
            }
            "reviews" => {
                // (with no value it is no review any more)
                if val.trim().is_empty() {
                    self.c.execute("update tasks set reviews=null, updated=?1 where id=?2", params![now(), id])?;
                    return Ok(());
                }
                let piece = self.find(val)?;
                if piece.id == id {
                    bail!("{} cannot review itself: reviews=<the ticket whose work it reads>", t.label);
                }
                ("reviews", piece.id.to_string())
            }
            _ => bail!("cannot set {key:?} (one of: title spec dod tests eval check repo base class model effort timeout max_attempts owner deps parent reviews result)"),
        };
        self.c.execute(&format!("update tasks set {col}=?1, updated=?2 where id=?3"), params![val, now(), id])?;
        Ok(())
    }
    /// The ticket is given another status by hand, and a result with it or none. What it had asked its owner
    /// (`Task::asks_owner`) is over once it is blocked no more: unless a new result comes with the new status, the
    /// question is taken off the ticket, and stays in its history as a note. Any other result stays as it is.
    pub fn set_status(&self, id: i64, status: &str, result: Option<&str>) -> Result<()> {
        let was = self.task(id)?;
        let asked = result.is_none() && status != "blocked" && was.asks_owner();
        let result = if asked { Some("") } else { result };
        self.c.execute(&format!("update tasks set status=?1, result=coalesce(?2, {}), runner=null, runner_born=null, deaths=0, updated=?3 where id=?4", crate::STILL_SAID), params![status, result, now(), id])?;
        if status == "todo" {
            self.c.execute("update tasks set attempts=0 where id=?1", [id])?;
        }
        if status == "cancelled" {
            self.c.execute(&format!("{BELOW} update tasks set status='cancelled', updated=?2 where id in (select id from d) and status in ('todo','blocked')"), params![id, now()])?;
        }
        if asked {
            self.event(Some(id), "note", &format!("it had asked: {}", was.result));
        }
        self.event(Some(id), status, result.unwrap_or(""));
        Ok(())
    }
    /// How many tickets beneath this one are still open: what an agent is on, wherever it is, and what waits or
    /// is blocked, unless a ticket between it and this one was closed (done or dropped): that is nobody's work
    /// any more, as `kfk exec` has it.
    pub fn open_children(&self, id: i64) -> Result<i64> {
        let below = "with recursive d(id, shut) as (select id, status in ('done','cancelled') from tasks where parent=?1 union select t.id, d.shut or t.status in ('done','cancelled') from tasks t join d on t.parent=d.id)";
        Ok(self.c.query_row(&format!("{below} select count(*) from tasks t where (t.status='running' and t.id in (select id from d)) or (t.status in ('todo','blocked') and t.id in (select id from d where not shut))"), [id], |r| r.get(0))?)
    }
}
