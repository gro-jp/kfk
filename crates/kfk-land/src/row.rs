//! the work of one milestone in one repository: what its commit on record holds, and what it lacks
use crate::git::{of_origin, Git};
use crate::history::{Commit, Key, Left};
use crate::judge::closed_at;
use crate::list::{commits, Asked};
use crate::State;
use anyhow::Result;
use kfk_engine::{to_record, work_at, work_rev};
use kfk_store::{some_labels, Landing, Task};
use serde::Serialize;
use std::collections::{BTreeMap, HashSet};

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
    /// the work of other tickets on it: the milestone each is under, its label, and the commit
    #[serde(skip)]
    pub(crate) others: Vec<(Option<i64>, String, Commit)>,
    /// the milestones whose commit on record is on it
    #[serde(skip)]
    pub(crate) records: Vec<i64>,
    #[serde(skip)]
    pub(crate) keys: HashSet<Key>,
}

impl Row {
    pub(crate) fn new(l: &Landing, m: &Task, (state, why): (State, Option<String>)) -> Row {
        Row {
            id: m.id, milestone: m.label.clone(), title: m.title.clone(), owner: m.owner.clone(), branch: l.branch.clone(), commit: l.sha.clone(), state,
            base: None, commits: 0, conflicts: false, notes: why.into_iter().collect(), log: vec![], others: vec![], records: vec![], keys: HashSet::new(),
        }
    }
    /// what is on it of others, and would go along: the milestone it is under, and what it is
    fn goes_along<'a>(&'a self, lands: &'a BTreeMap<i64, HashSet<Key>>) -> impl Iterator<Item = (Option<i64>, String)> + 'a {
        let not = |o: &&(Option<i64>, String, Commit)| !o.0.and_then(|m| lands.get(&m)).is_some_and(|keys| keys.contains(&o.2.key));
        let records = self.records.iter().filter(|m| !lands.contains_key(m)).map(|m| (Some(*m), ON_RECORD.to_string()));
        self.others.iter().filter(not).map(|o| (o.0, o.1.clone())).chain(records)
    }
    /// something that a person is to look at first: what is ready is so no longer
    pub(crate) fn hold(&mut self, why: String) {
        if matches!(self.state, State::Ready | State::InMain) {
            self.state = State::Held;
        }
        self.notes.push(why);
    }
}

/// the commit a task's work is at in a repository, by what was read of it already where that is enough
pub(crate) fn tip_of(g: &Git, t: &Task) -> Option<String> {
    let rev = work_rev(t);
    rev.strip_prefix("refs/heads/").and_then(|b| g.heads.get(b).cloned()).or_else(|| work_at(&g.repo, t))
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
        let Some(name) = g.base(if self.is_in(m, &l.repo) { &m.base } else { "" }) else {
            r.hold(g.no_base());
            return Ok(());
        };
        let base = of_origin(&name);
        r.base = Some(name.clone());
        let all = g.commits(&base, &[&l.sha], &[])?;
        let on_it: Vec<&Commit> = all.iter().filter(|c| !c.merge).collect();
        r.commits = on_it.len();
        r.keys = on_it.iter().map(|c| c.key.clone()).collect();
        if self.only == Some(m.id) {
            r.log = on_it.iter().take(50).map(|c| format!("{} {} {}", c.short, c.who, c.subject)).collect();
        }
        let left = g.left(&base, &[&l.sha])?[0];
        if r.state == State::NotYet {
            if left == Left::Nothing {
                r.notes.push(format!("nothing of what is on record is left to land: it is in {name}"));
            }
            return Ok(());
        }
        // what its tasks left: is it on it, or in the base? And did a squash bring what a task's branch began on?
        let tips: Vec<(&Task, String)> = self.s.work_beneath(below)?.into_iter().filter(|t| self.is_in(t, &l.repo)).filter_map(|t| tip_of(g, t).map(|tip| (t, tip))).collect();
        let beside = g.commits(&base, &tips.iter().map(|(_, tip)| tip.as_str()).collect::<Vec<_>>(), &[&l.sha])?;
        let beside: Vec<&Commit> = beside.iter().filter(|c| !c.merge && !r.keys.contains(&c.key)).collect();
        if beside.iter().any(|c| self.owners.is_of(g, c, m)) {
            let missing = self.missing(g, m, &tips, &l.sha, &base, &r.keys)?;
            if !missing.is_empty() {
                r.hold(format!("the work of {} is neither on it nor in {name}: merge it, then {}", some_labels(&missing), to_record(&m.label, Some(&l.branch), &l.top)));
            }
        }
        if left == Left::Nothing {
            r.state = if r.state == State::Ready { State::InMain } else { r.state };
            return Ok(());
        }
        let strange: Vec<&Commit> = beside.into_iter().filter(|c| !self.owners.is_of(g, c, m)).collect();
        let shas: Vec<&str> = strange.iter().map(|c| c.sha.as_str()).collect();
        let on = g.left_beside(&base, &l.sha, &shas)?.into_iter().zip(g.left(&base, &shas)?);
        let brought = strange.into_iter().zip(on).filter(|(_, (beside, left))| *beside == Left::Nothing && *left != Left::Nothing).map(|(c, _)| c);
        self.explain(g, m, &base, on_it.iter().copied().chain(brought).collect(), r)?;
        let on: HashSet<&str> = all.iter().map(|c| c.sha.as_str()).collect();
        r.records = self.records[&l.repo].iter().filter(|o| o.task != m.id && on.contains(o.sha.as_str())).map(|o| o.task).collect();
        self.remarks(g, l, m, left, &name, r)
    }

    fn missing<'a>(&self, g: &Git, m: &Task, tips: &[(&'a Task, String)], sha: &str, base: &str, keys: &HashSet<Key>) -> Result<Vec<&'a Task>> {
        let mut own = vec![];
        for (t, tip) in tips {
            if g.commits(base, &[tip], &[sha])?.into_iter().any(|c| !c.merge && !keys.contains(&c.key) && self.owners.is_of(g, &c, m)) {
                own.push((*t, tip.as_str()));
            }
        }
        let shas: Vec<&str> = own.iter().map(|o| o.1).collect();
        let left = g.left_beside(base, sha, &shas)?.into_iter().zip(g.left(base, &shas)?);
        Ok(own.iter().zip(left).filter(|(_, (beside, left))| *beside != Left::Nothing && *left != Left::Nothing).map(|((t, _), _)| *t).collect())
    }

    /// Every commit is to be one that the milestone's tickets made. What others made is looked at once all rows are
    /// there; what no ticket made is named here.
    fn explain(&self, g: &Git, m: &Task, base: &str, all: Vec<&Commit>, r: &mut Row) -> Result<()> {
        let mut nobody: Vec<&Commit> = vec![];
        for c in all {
            match self.owners.of(g, c).as_slice() {
                [] => nobody.push(c),
                who if who.iter().any(|o| o.mile == Some(m.id)) => {}
                who => r.others.extend(who.iter().map(|o| (o.mile, o.label.clone(), c.clone()))),
            }
        }
        if nobody.is_empty() {
            return Ok(());
        }
        // (what origin has on another branch is known there: that is said, and is no reason to hold it)
        let tips: Vec<&str> = nobody.iter().map(|c| c.sha.as_str()).collect();
        let private: HashSet<String> = g.commits(base, &tips, &g.remotes.iter().map(String::as_str).collect::<Vec<_>>())?.into_iter().map(|c| c.sha).collect();
        let (private, known): (Vec<&Commit>, Vec<&Commit>) = nobody.into_iter().partition(|c| private.contains(&c.sha));
        if !private.is_empty() {
            r.hold(format!("{} on it that none of its tasks made: {}", commits(private.len()), first(&private)));
        }
        if !known.is_empty() {
            r.notes.push(format!("{} on it that none of its tasks made, and that origin has on another branch: {}", commits(known.len()), first(&known)));
        }
        Ok(())
    }

    /// what does not hold it, and is to be known
    fn remarks(&self, g: &Git, l: &Landing, m: &Task, left: Left, base: &str, r: &mut Row) -> Result<()> {
        if left == Left::Conflicts {
            r.conflicts = true;
            r.notes.push(format!("it does not merge into {base} as it is: there are conflicts"));
        }
        match g.heads.get(&l.branch) {
            Some(now) if *now == l.sha => {}
            Some(now) => r.notes.push(format!("the branch is at {} now: what is on record is what is meant here", now.chars().take(7).collect::<String>())),
            None => r.notes.push("the branch is gone, and its commit is still there".into()),
        }
        if l.at > closed_at(self.s, m)? + 1.0 {
            r.notes.push(format!("put on record after it was closed: its check has not run since (kfk task done {} runs it)", m.label));
        }
        if let Some(main) = g.heads.get(base) {
            if g.commits(&of_origin(base), &[&l.sha], &[main])?.is_empty() {
                r.notes.push(format!("it is on your {base} already, which origin does not have yet"));
            }
        }
        if g.has_hook(&l.top) {
            r.notes.push("a push runs a hook of the repository's (pre-push)".into());
        }
        Ok(())
    }
}

/// the first three of some commits
fn first(all: &[&Commit]) -> String {
    let more = if all.len() > 3 { format!(", and {} more", all.len() - 3) } else { String::new() };
    format!("{}{more}", all.iter().take(3).map(|c| format!("{} {}", c.short, c.subject)).collect::<Vec<_>>().join(", "))
}

/// The work of others that is on some rows of a repository: it goes along only where it lands with a milestone of its
/// own, as it is here, or has landed.
pub(crate) fn hold_for_others(asked: &Asked, g: &Git, rows: &mut [Row]) -> Result<()> {
    for r in rows.iter_mut() {
        let base = of_origin(r.base.as_deref().unwrap_or_default());
        if !r.others.is_empty() {
            let left = g.left(&base, &r.others.iter().map(|o| o.2.sha.as_str()).collect::<Vec<_>>())?;
            let mut left = left.into_iter();
            r.others.retain(|_| left.next() != Some(Left::Nothing));
        }
    }
    // (one that is held for another's work holds those that its own is on)
    loop {
        let lands = lands(rows);
        let held: Vec<i64> = rows.iter().filter(|r| r.state == State::Ready && r.goes_along(&lands).next().is_some()).map(|r| r.id).collect();
        rows.iter_mut().filter(|r| held.contains(&r.id)).for_each(|r| r.state = State::Held);
        if held.is_empty() {
            break;
        }
    }
    let lands = lands(rows);
    for r in rows.iter_mut().filter(|r| r.state == State::Held) {
        let mut why: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for (mile, what) in r.goes_along(&lands) {
            let of = match mile {
                Some(m) if lands.contains_key(&m) => format!("work on it that {} does not land", asked.s.task(m)?.label),
                Some(m) => format!("work of {} on it, which is not to land yet", asked.s.task(m)?.label),
                None => "work on it of tickets that are under no milestone".into(),
            };
            let all = why.entry(of).or_default();
            // (what is on record is said where no ticket's work is)
            if !all.contains(&what) && (what != ON_RECORD || all.is_empty()) {
                all.push(what);
            }
        }
        r.notes.extend(why.into_iter().map(|(of, all)| format!("{of}: {}", all.join(", "))));
    }
    Ok(())
}
const ON_RECORD: &str = "what it has on record";

/// the milestones that are to land, or have, and what each has on record
fn lands(rows: &[Row]) -> BTreeMap<i64, HashSet<Key>> {
    rows.iter().filter(|r| matches!(r.state, State::Ready | State::InMain)).map(|r| (r.id, r.keys.clone())).collect()
}
