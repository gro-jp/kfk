//! Which ticket made a commit. A milestone's branch can hold work that nobody meant to send: a task's branch begins at
//! what was checked out at the time, and more comes with every merge and rebase. So it is asked of every commit on
//! which branches it was made, by the logs git keeps of them, and which ticket those branches are of.
use crate::git::Git;
use crate::history::Commit;
use anyhow::Result;
use kfk_engine::{branch_of, branches_of};
use kfk_store::{Landing, Store, Task};
use std::collections::{HashMap, HashSet};

/// a ticket whose branch it is, and the milestone it is under; that itself, where the branch is on record for it
#[derive(Debug, Clone, PartialEq)]
pub struct Owner {
    pub mile: Option<i64>,
    pub label: String,
    pub is_task: bool,
    /// what was done on the branch before the ticket was there is not the ticket's
    since: f64,
    until: f64,
    /// Of a branch that is not kfk's own and that a task's result names: the repository. A branch of that name in
    /// another one is not the task's, nor is one that work lands on.
    only_in: Option<String>,
    base: String,
}

#[derive(Default)]
pub struct Owners {
    tasks: HashMap<String, Vec<Owner>>,
    /// the branches on record, by repository
    records: HashMap<(String, String), Vec<Owner>>,
}

impl Owners {
    /// `repository` says what the repository a directory is in is known by
    pub fn read(s: &Store, records: &[Landing], repository: &dyn Fn(&str) -> Option<String>) -> Result<Owners> {
        let all = s.all_tasks()?;
        let by: HashMap<i64, &Task> = all.iter().map(|t| (t.id, t)).collect();
        let above = |t: &Task| t.parent.and_then(|p| by.get(&p).copied());
        let base = |t: &Task| t.base.trim_start_matches("origin/").to_string();
        let mut out = Owners::default();
        for t in all.iter().filter(|t| t.kind == "task" || t.kind == "sub") {
            let mile = std::iter::successors(above(t), |a| above(a)).take(all.len()).find(|a| a.kind == "milestone");
            for b in branches_of(t) {
                let own = (0..=t.tree).any(|n| branch_of(t, n) == b);
                let only_in = if own { None } else { Some(repository(&t.repo).unwrap_or_default()) };
                // (somebody else can go on working on such a branch)
                let runs = if own { vec![] } else { s.runs_of(t.id)? };
                let since = runs.iter().map(|r| r.started).reduce(f64::min).unwrap_or(t.created);
                let until = runs.iter().filter_map(|r| r.ended).reduce(f64::max).unwrap_or(f64::INFINITY);
                out.tasks.entry(b).or_default().push(Owner { mile: mile.map(|m| m.id), label: t.label.clone(), is_task: true, since, until, only_in, base: mile.map(base).unwrap_or_default() });
            }
        }
        for (l, m) in records.iter().filter_map(|l| by.get(&l.task).map(|m| (l, m))) {
            out.records.entry((l.repo.clone(), l.branch.clone())).or_default().push(Owner { mile: Some(m.id), label: m.label.clone(), is_task: false, since: m.created, until: f64::INFINITY, only_in: None, base: base(m) });
        }
        Ok(out)
    }

    /// whose a branch was at some time (git notes whole seconds)
    fn at(&self, g: &Git, branch: &str, at: f64) -> Vec<&Owner> {
        let there = |o: &&Owner| o.only_in.as_ref().is_none_or(|repo| *repo == g.repo && branch != o.base && !g.is_main(branch));
        let all = self.tasks.get(branch).into_iter().chain(self.records.get(&(g.repo.clone(), branch.to_string()))).flatten();
        all.filter(there).filter(|o| at + 1.0 > o.since && at <= o.until).collect()
    }

    /// The tickets that made a commit; none where no ticket's branch says so. One that was amended on a ticket's branch
    /// is still of those who made it.
    pub fn of(&self, g: &Git, c: &Commit) -> Vec<&Owner> {
        let (mut out, mut todo, mut seen) = (vec![], vec![c.key.as_str()], HashSet::new());
        while let Some(key) = todo.pop() {
            if seen.insert(key) {
                g.logs.made(key).iter().for_each(|(b, at)| out.extend(self.at(g, b, *at)));
                todo.extend(g.logs.amended(key).iter().filter(|(b, at, _)| !self.at(g, b, *at).is_empty()).map(|(_, _, was)| was.as_str()));
            }
        }
        out.sort_by(|a, b| (a.mile, &a.label).cmp(&(b.mile, &b.label)));
        out.dedup();
        out
    }
    pub fn is_of(&self, g: &Git, c: &Commit, m: &Task) -> bool {
        self.of(g, c).iter().any(|o| o.mile == Some(m.id))
    }
    /// what the branches of tickets that are not under a milestone are at, or have been
    pub fn beside<'a>(&'a self, g: &'a Git, m: &'a Task) -> impl Iterator<Item = &'a str> + 'a {
        let not_its = move |o: &Owner| o.mile != Some(m.id) && o.only_in.as_ref().is_none_or(|repo| *repo == g.repo);
        self.tasks.iter().filter(move |(b, all)| all.iter().all(not_its) && !g.is_main(b)).flat_map(|(b, _)| g.been(b))
    }
}
