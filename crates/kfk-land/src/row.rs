//! the work of one milestone in one repository: what its commit on record holds, and what it lacks
use crate::git::{of_origin, Git};
use crate::history::{Commit, Key, Left};
use crate::list::{commits, Asked};
use crate::State;
use anyhow::Result;
use kfk_engine::{to_record, work_at, work_rev};
use kfk_store::{some_labels, Landing, Task};
use serde::Serialize;
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Row {
    #[serde(skip)]
    pub id: i64,
    pub milestone: String,
    pub title: String,
    pub owner: String,
    pub branch: String,
    /// the commit on record, whole
    pub commit: String,
    pub state: State,
    /// the branch of `origin` it is to land on
    pub base: Option<String>,
    /// how many commits that branch does not have, without the merges
    pub commits: usize,
    /// it does not merge there as it is
    pub conflicts: bool,
    /// why it is in that state, and what else is to be known about it
    pub notes: Vec<String>,
    /// the commits, where the milestone was asked for by name: `3f2a91c who@wrote.it its subject`
    pub log: Vec<String>,
    /// it is held for something that a merge does not settle
    #[serde(skip)]
    pub(crate) lacks: bool,
    /// what it has on record is merged into its base on GitHub
    #[serde(skip)]
    pub(crate) merged: bool,
    /// the work of others that is on it
    #[serde(skip)]
    pub(crate) others: Vec<Other>,
    /// the milestones whose commit on record is on it
    #[serde(skip)]
    pub(crate) records: Vec<i64>,
    /// its commits, by what they keep when they are copied
    #[serde(skip)]
    pub(crate) keys: HashMap<Key, Vec<Commit>>,
}

/// a commit that a ticket of another milestone made, or one of none
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Other {
    pub mile: Option<i64>,
    pub label: String,
    pub commit: Commit,
}

impl Row {
    pub(crate) fn new(l: &Landing, m: &Task, (state, why): (State, Option<String>)) -> Row {
        Row {
            id: m.id, milestone: m.label.clone(), title: m.title.clone(), owner: m.owner.clone(), branch: l.branch.clone(), commit: l.sha.clone(), state,
            base: None, commits: 0, conflicts: false, notes: why.into_iter().collect(), log: vec![], lacks: state == State::Held, merged: false, others: vec![], records: vec![], keys: HashMap::new(),
        }
    }
    /// something that a person is to look at first: what is ready is so no longer
    pub(crate) fn hold(&mut self, why: String) {
        self.lacks = true;
        self.hold_till_merged(why);
    }
    /// the same for what is on it, and not for what it lacks: who merges it has decided about that
    fn hold_till_merged(&mut self, why: String) {
        if matches!(self.state, State::Ready | State::InReview | State::InMain) {
            self.state = State::Held;
        }
        self.notes.retain(|n| *n != why);
        self.notes.push(why);
    }
    /// How it stands on GitHub: what is held here stays so, unless it is merged there and that settles it.
    pub(crate) fn is_there(&mut self, state: State, why: String) {
        self.merged |= state == State::InMain;
        if self.state == State::Ready || (state == State::InMain && !self.lacks) {
            self.state = state;
        }
        self.notes.push(why);
    }
}

/// the commit a task's work is at in a repository, by what was read of it already where that is enough
pub(crate) fn tip_of(g: &Git, t: &Task) -> Option<String> {
    let rev = work_rev(t);
    rev.strip_prefix("refs/heads/").and_then(|b| g.head(b).cloned()).or_else(|| work_at(&g.repo, t))
}

impl Asked<'_> {
    /// Fill the row of a milestone in. An error is what git could not answer.
    pub(crate) fn look(&self, g: &Git, l: &Landing, m: &Task, below: &[Task], r: &mut Row) -> Result<()> {
        if g.gone.contains(&l.sha) {
            r.hold(format!("commit {} is not in the repository any more, so whether it landed cannot be told: {} takes it off the record", l.commit(), to_record(&m.label, Some(""), &l.top)));
            return Ok(());
        }
        if g.origin.is_none() {
            r.state = if r.state == State::NotYet { State::NotYet } else { State::NoRemote };
            r.notes.push("the repository has no remote called origin, so there is nowhere to send it".into());
            return Ok(());
        }
        // (where that is not known the base is not to be guessed)
        if let Some(e) = self.repository(&m.repo).err().filter(|_| !m.base.is_empty() && !m.repo.is_empty()) {
            r.hold(format!("where it lands cannot be told: {e}"));
            return Ok(());
        }
        let Some(name) = g.base(if self.is_in(g, m) { &m.base } else { "" }) else {
            r.hold(g.no_base());
            return Ok(());
        };
        let base = of_origin(&name);
        r.base = Some(name.clone());
        let all = g.commits(&base, &[&l.sha], &[])?;
        let on_it: Vec<&Commit> = all.iter().filter(|c| !c.merge).collect();
        r.commits = on_it.len();
        on_it.iter().for_each(|c| r.keys.entry(c.key.clone()).or_default().push((*c).clone()));
        if self.only == Some(m.id) {
            r.log = on_it.iter().take(50).map(|c| format!("{} {} {}", c.short, c.who, c.subject)).collect();
        }
        let left = g.left(&base, &[&l.sha])?[0];
        r.conflicts = left == Left::Conflicts;
        if r.state == State::NotYet {
            if left == Left::Nothing {
                r.notes.push(format!("nothing of what is on record is left to land: it is in {name}"));
            }
            return Ok(());
        }

        // (one whose directory is gone may have been here)
        let work: Vec<&Task> = self.s.work_beneath(below)?.into_iter().filter(|t| self.is_in(g, t) || self.repository(&t.repo).is_err()).collect();
        let tips: Vec<(&Task, String)> = work.iter().filter_map(|t| tip_of(g, t).map(|tip| (*t, tip))).collect();
        let missing = self.missing(g, m, l, &tips, &base, r)?;
        if !missing.is_empty() {
            r.hold(missing);
        }
        if left == Left::Nothing {
            r.state = if r.state == State::Ready { State::InMain } else { r.state };
            return Ok(());
        }
        let brought = self.brought(g, m, l, below, &tips, r)?;
        self.explain(g, m, &base, on_it.iter().copied().chain(&brought).collect(), r)?;
        let gone = self.gone(g, &work)?;
        if !gone.is_empty() {
            let by_hand = |c: &&Commit| { let who = self.owners.of(g, c); !who.is_empty() && who.iter().all(|o| !o.is_task) };
            let why = format!("the branch of {} is gone", some_labels(&gone));
            if on_it.iter().any(by_hand) { r.hold_till_merged(format!("{why}, so what else a squash of it brought cannot be told")) } else { r.notes.push(format!("{why}, so whether its work is on it cannot be told")) }
        }
        // (each task by itself, and what was made on the branch: then the rest is most likely what main changed since)
        let each: Vec<&str> = tips.iter().map(|(_, tip)| tip.as_str()).chain(on_it.iter().map(|c| c.sha.as_str())).collect();
        if r.state == State::Ready && g.left(&base, &each)?.iter().all(|l| *l == Left::Nothing) {
            r.hold_till_merged(format!("every part of it is in {name} by itself: look whether anything is left to land"));
        }
        let (shas, on) = self.records[&l.repo].iter().filter(|o| o.task != m.id && all.iter().any(|c| c.sha == o.sha)).map(|o| (o.sha.as_str(), o.task)).unzip::<_, _, Vec<_>, Vec<_>>();
        r.records = on.into_iter().zip(g.left(&base, &shas)?).filter(|(_, left)| *left != Left::Nothing).map(|(m, _)| m).collect();
        self.remarks(g, l, m, &name, r)
    }

    /// the tasks that an agent worked on and whose work is nowhere
    pub(crate) fn gone<'a>(&self, g: &Git, work: &[&'a Task]) -> Result<Vec<&'a Task>> {
        let mut out = vec![];
        for t in work.iter().filter(|t| tip_of(g, t).is_none()) {
            if !self.s.runs_of(t.id)?.is_empty() {
                out.push(*t);
            }
        }
        Ok(out)
    }

    /// Every commit is to be one that the milestone's tickets made. What others made is looked at once all rows are
    /// there; what no ticket made is named here.
    fn explain(&self, g: &Git, m: &Task, base: &str, all: Vec<&Commit>, r: &mut Row) -> Result<()> {
        let mut nobody: Vec<&Commit> = vec![];
        for c in all {
            match self.owners.of(g, c).as_slice() {
                [] => nobody.push(c),
                who if who.iter().any(|o| o.mile == Some(m.id)) => {}
                who => r.others.extend(who.iter().map(|o| Other { mile: o.mile, label: o.label.clone(), commit: c.clone() })),
            }
        }
        let shas: Vec<&str> = nobody.iter().map(|c| c.sha.as_str()).collect();
        let mut left = g.left(base, &shas)?.into_iter();
        nobody.retain(|_| left.next() != Some(Left::Nothing));
        if nobody.is_empty() {
            return Ok(());
        }
        let shas: Vec<&str> = nobody.iter().map(|c| c.sha.as_str()).collect();
        let private = g.commits(base, &shas, &g.remotes.iter().map(String::as_str).collect::<Vec<_>>())?;
        let known = if nobody.iter().any(|c| private.contains(c)) { "" } else { " (origin has them on another branch)" };
        r.hold_till_merged(format!("{} on it that none of its tasks made{known}: {}", commits(nobody.len()), first(&nobody)));
        Ok(())
    }

    /// what does not hold it, and is to be known
    fn remarks(&self, g: &Git, l: &Landing, m: &Task, base: &str, r: &mut Row) -> Result<()> {
        if r.conflicts {
            r.notes.push(format!("it does not merge into {base} as it is: there are conflicts"));
        }
        match g.heads.get(&l.branch) {
            Some(now) if *now == l.sha => {}
            Some(now) => r.notes.push(format!("the branch is at {} now: what is on record is what is meant here", now.chars().take(7).collect::<String>())),
            None => r.notes.push("the branch is gone, and its commit is still there".into()),
        }
        if self.closed.get(&m.id).is_some_and(|c| l.at > c.at + 1.0) {
            r.notes.push(format!("put on record after it was closed: its check has not run since (kfk task done {} runs it)", m.label));
        }
        if let Some(main) = g.heads.get(base) {
            if g.commits(&of_origin(base), &[&l.sha], &[main])?.is_empty() {
                r.notes.push(format!("it is on your {base} already, which origin does not have yet"));
            }
        }
        if g.has_hook(&self.top(&l.repo)) {
            r.notes.push("a push runs a hook of the repository's (pre-push)".into());
        }
        Ok(())
    }
}

/// the first three of some commits
pub(crate) fn first(all: &[&Commit]) -> String {
    let more = if all.len() > 3 { format!(", and {} more", all.len() - 3) } else { String::new() };
    format!("{}{more}", all.iter().take(3).map(|c| format!("{} {}", c.short, c.subject)).collect::<Vec<_>>().join(", "))
}
