//! landings: the branch that a milestone's work was integrated on, one in each repository it touched, and the commit
//! that was said to hold it. "Integrated" is said of a commit: what is on the branch later is not on record.
use crate::{Store, Task};
use anyhow::Result;
use rusqlite::params;
use std::collections::{HashMap, HashSet};
use std::path::Path;

/// A branch on record. `repo` is what the repository is known by, whichever of its worktrees it is asked in (the git
/// directory they share); `top` is where a person finds it.
#[derive(Debug, Clone, PartialEq)]
pub struct Landing {
    pub task: i64,
    pub repo: String,
    pub top: String,
    pub branch: String,
    pub sha: String,
    pub at: f64,
}

impl Landing {
    /// the commit, as it is said to people
    pub fn commit(&self) -> &str {
        self.sha.get(..7).unwrap_or(&self.sha)
    }
}

/// Where a branch of a task's began, by the repository as in `Landing`: the commit it was at when kfk made it. What
/// the branch had then did not come with the task; but a second branch of the task's (`kfk/T1-2`) begins at the work on
/// the one before, whose own start says what of that did.
#[derive(Debug, Clone, PartialEq)]
pub struct Start {
    pub task: i64,
    pub repo: String,
    pub branch: String,
    pub sha: String,
    pub at: f64,
}

/// some labels in a line: the first ten, and how many more
pub fn some_labels(tasks: &[&Task]) -> String {
    let more = tasks.len().saturating_sub(10);
    let first = tasks.iter().take(10).map(|t| t.label.as_str()).collect::<Vec<_>>().join(", ");
    if more == 0 { first } else { format!("{first} and {more} more") }
}

/// the mark in the old `config` table that says since when kfk notes where the branches of tasks begin
pub(crate) const NOTED: &str = "_starts_noted_since";

/// how it went when a ticket was to be closed last
#[derive(Debug, Clone, PartialEq)]
pub struct Closing {
    pub at: f64,
    /// what its check said, where that refused it: `check exit 1`
    pub refused: Option<String>,
}

impl Store {
    /// when each ticket was closed last, or its check refused that, by its id; asked once for all of them (the events
    /// have no index)
    pub fn closings(&self) -> Result<HashMap<i64, Closing>> {
        let last = "select max(id) from events where kind in ('done','done-refused') and task is not null group by task";
        let all = format!("select task, ts, case kind when 'done' then null else data end from events where id in ({last})");
        let all = self.list(&all, [], |r| Ok((r.get(0)?, Closing { at: r.get(1)?, refused: r.get(2)? })))?;
        Ok(all.into_iter().collect())
    }
    /// the milestone's work in this repository is on that branch, at that commit: in the place of what was on record
    pub fn landing_put(&self, l: &Landing) -> Result<()> {
        self.tx(|| {
            self.c.execute(
                "insert into landings(task, repo, top, branch, sha, at) values(?1,?2,?3,?4,?5,?6) on conflict(task, repo) do update set top=?3, branch=?4, sha=?5, at=?6",
                params![l.task, l.repo, l.top, l.branch, l.sha, l.at],
            )?;
            self.record(Some(l.task), "branch", &format!("{} at {} in {}", l.branch, l.commit(), l.top))
        })
    }
    /// a branch of a task's was made at that commit: in the place of what one of that name began at before
    pub fn start_put(&self, b: &Start) -> Result<()> {
        self.c.execute("insert or replace into starts(task, repo, branch, sha, at) values(?1, ?2, ?3, ?4, ?5)", params![b.task, b.repo, b.branch, b.sha, b.at])?;
        Ok(())
    }
    pub fn start_drop(&self, task: i64, repo: &str, branch: &str) -> Result<()> {
        self.c.execute("delete from starts where task=?1 and repo=?2 and branch=?3", params![task, repo, branch])?;
        Ok(())
    }
    /// where the branches of a task began, the first one first
    pub fn starts_of(&self, task: i64) -> Result<Vec<Start>> {
        self.list("select task, repo, branch, sha, at from starts where task=?1 order by at, branch", [task], |r| Ok(Start { task: r.get(0)?, repo: r.get(1)?, branch: r.get(2)?, sha: r.get(3)?, at: r.get(4)? }))
    }
    /// Since when kfk notes where the branches of tasks begin: since it opened this store first in a version that does.
    pub fn starts_since(&self) -> Result<f64> {
        Ok(self.c.query_row("select cast(v as real) from config where k=?1", [NOTED], |r| r.get(0))?)
    }
    /// the tasks of which it is on record where a branch of theirs began
    pub fn started(&self) -> Result<HashSet<i64>> {
        Ok(self.list("select distinct task from starts", [], |r| r.get(0))?.into_iter().collect())
    }
    /// The tasks beneath a milestone whose commits belong to its work: those that are done, and no reviews, not under a
    /// ticket that was dropped, and none that was split and done in its parts (what its own attempts left had failed).
    pub fn work_beneath<'a>(&self, below: &'a [Task]) -> Result<Vec<&'a Task>> {
        let by: HashMap<i64, &Task> = below.iter().map(|t| (t.id, t)).collect();
        let over = |t: &Task| t.parent.and_then(|p| by.get(&p).copied());
        let dropped = |t: &Task| std::iter::successors(over(t), |a| over(a)).take(below.len()).any(|a| a.status == "cancelled");
        let mut out = vec![];
        for t in below.iter().filter(|t| t.status == "done" && t.reviews.is_none() && !dropped(t)) {
            if !below.iter().any(|k| k.parent == Some(t.id) && k.status == "done") || self.passed_at(t)?.is_some() {
                out.push(t);
            }
        }
        Ok(out)
    }
    /// when an attempt of a task passed last
    pub fn passed_at(&self, t: &Task) -> Result<Option<f64>> {
        Ok(self.runs_of(t.id)?.iter().filter(|r| r.status == "pass").filter_map(|r| r.ended).reduce(f64::max))
    }
    /// The tasks beneath the milestone that were done since a branch was put on record: their work may not be on it.
    /// Said behind the branch; nothing where there is none, and nothing of a task that worked in another repository
    /// with a branch on record.
    pub fn since_then(&self, l: &Landing, below: &[Task]) -> Result<String> {
        let elsewhere: Vec<String> = self.landings_of(l.task)?.into_iter().filter(|o| o.repo != l.repo).map(|o| o.top).collect();
        let mut late = vec![];
        for t in self.work_beneath(below)?.into_iter().filter(|t| t.updated > l.at) {
            let within = |top: &String| Path::new(&t.repo).starts_with(top);
            if self.passed_at(t)?.unwrap_or(t.updated) > l.at && (within(&l.top) || !elsewhere.iter().any(within)) {
                late.push(t);
            }
        }
        Ok(if late.is_empty() { String::new() } else { format!("; done since: {}", some_labels(&late)) })
    }
    /// that branch is on record no longer
    pub fn landing_drop(&self, l: &Landing) -> Result<()> {
        self.tx(|| {
            self.c.execute("delete from landings where task=?1 and repo=?2", params![l.task, l.repo])?;
            self.record(Some(l.task), "branch", &format!("{} in {} taken off the record", l.branch, l.top))
        })
    }
    /// the branches on record for a ticket, by where their repositories are
    pub fn landings_of(&self, task: i64) -> Result<Vec<Landing>> {
        Ok(self.landings()?.into_iter().filter(|l| l.task == task).collect())
    }
    /// every branch on record, by where its repository is
    pub fn landings(&self) -> Result<Vec<Landing>> {
        self.list("select task, repo, top, branch, sha, at from landings order by top, repo, task", [], |r| Ok(Landing { task: r.get(0)?, repo: r.get(1)?, top: r.get(2)?, branch: r.get(3)?, sha: r.get(4)?, at: r.get(5)? }))
    }
}
