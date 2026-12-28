//! landings: the branch that a milestone's work was integrated on, one in each repository it touched, and the commit
//! that was said to hold it. "Integrated" is said of a commit: what is on the branch later is not on record.
use crate::{Store, Task};
use anyhow::Result;
use rusqlite::params;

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
    /// The tasks beneath the milestone that were done, or changed after they were, since the branch was put on record:
    /// their work may not be on it. Said behind the branch; nothing where there is none.
    pub fn since_then(&self, below: &[Task]) -> String {
        let late: Vec<&Task> = below.iter().filter(|t| t.status == "done" && t.reviews.is_none() && t.updated > self.at).collect();
        if late.is_empty() { String::new() } else { format!("; done or changed since: {}", some_labels(&late)) }
    }
}

/// some labels in a line: the first ten, and how many more
pub fn some_labels(tasks: &[&Task]) -> String {
    let more = tasks.len().saturating_sub(10);
    let first = tasks.iter().take(10).map(|t| t.label.as_str()).collect::<Vec<_>>().join(", ");
    if more == 0 { first } else { format!("{first} and {more} more") }
}

impl Store {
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
    /// that branch is on record no longer
    pub fn landing_drop(&self, l: &Landing) -> Result<()> {
        self.tx(|| {
            self.c.execute("delete from landings where task=?1 and repo=?2", params![l.task, l.repo])?;
            self.record(Some(l.task), "branch", &format!("{} in {} taken off the record", l.branch, l.top))
        })
    }
    /// the branches on record for a ticket, by where their repositories are
    pub fn landings_of(&self, task: i64) -> Result<Vec<Landing>> {
        self.list("select task, repo, top, branch, sha, at from landings where task=?1 order by top, repo", [task], |r| Ok(Landing { task: r.get(0)?, repo: r.get(1)?, top: r.get(2)?, branch: r.get(3)?, sha: r.get(4)?, at: r.get(5)? }))
    }
}
