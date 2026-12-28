//! Which ticket made a commit. A milestone's branch can hold work that nobody meant to send: a task's branch begins at
//! what was checked out at the time, and more comes with every merge and rebase. So it is asked of every commit on
//! which branches it was made, by the logs git keeps of them, and which ticket those branches are of.
use crate::git::Git;
use crate::history::Commit;
use anyhow::Result;
use kfk_engine::branches_of;
use kfk_store::{Landing, Store, Task};
use std::collections::HashMap;

/// a ticket whose branch it is, and the milestone it is under; that itself, where the branch is on record for it
#[derive(Debug, Clone, PartialEq)]
pub struct Owner {
    pub mile: Option<i64>,
    pub label: String,
    /// what was done on the branch before the ticket was there is not the ticket's
    since: f64,
}

#[derive(Default)]
pub struct Owners {
    tasks: HashMap<String, Vec<Owner>>,
    /// the branches on record, by repository
    records: HashMap<(String, String), Vec<Owner>>,
}

impl Owners {
    pub fn read(s: &Store, records: &[Landing]) -> Result<Owners> {
        let all = s.all_tasks()?;
        let by: HashMap<i64, &Task> = all.iter().map(|t| (t.id, t)).collect();
        let above = |t: &Task| t.parent.and_then(|p| by.get(&p).copied());
        let mut out = Owners::default();
        for t in all.iter().filter(|t| t.kind == "task" || t.kind == "sub") {
            let mile = std::iter::successors(above(t), |a| above(a)).take(all.len()).find(|a| a.kind == "milestone").map(|m| m.id);
            for b in branches_of(t) {
                out.tasks.entry(b).or_default().push(Owner { mile, label: t.label.clone(), since: t.created });
            }
        }
        for (l, m) in records.iter().filter_map(|l| by.get(&l.task).map(|m| (l, m))) {
            out.records.entry((l.repo.clone(), l.branch.clone())).or_default().push(Owner { mile: Some(m.id), label: m.label.clone(), since: m.created });
        }
        Ok(out)
    }

    /// the tickets that made a commit; none where no ticket's branch says so
    pub fn of(&self, g: &Git, c: &Commit) -> Vec<&Owner> {
        let made = g.made.get(&c.key).map(Vec::as_slice).unwrap_or_default();
        // (git notes whole seconds)
        let on = |(branch, at): &(String, f64)| {
            let all = self.tasks.get(branch).into_iter().chain(self.records.get(&(g.repo.clone(), branch.clone()))).flatten();
            let at = at + 1.0;
            all.filter(move |o| at > o.since).collect::<Vec<_>>()
        };
        made.iter().flat_map(on).collect()
    }
    pub fn is_of(&self, g: &Git, c: &Commit, m: &Task) -> bool {
        self.of(g, c).iter().any(|o| o.mile == Some(m.id))
    }
}
