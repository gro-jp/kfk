//! finished milestones that have no branch on record, and work that is not in the main branch
use crate::git::{named_in, Git};
use crate::history::Left;
use crate::list::Asked;
use crate::row::tip_of;
use anyhow::{anyhow, Result};
use kfk_engine::{found_at, to_record};
use kfk_store::Task;
use serde::Serialize;
use std::collections::BTreeMap;

/// a milestone, and the tickets beneath it and over it
pub(crate) struct Loose {
    pub mile: Task,
    pub below: Vec<Task>,
    pub above: Vec<Task>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Unrecorded {
    pub milestone: String,
    pub title: String,
    pub owner: String,
    /// what puts the branch on record; with the branch, where the milestone's result names one
    pub command: String,
    /// how the milestone stands, where it is not closed; and what is to be known before the command is run
    pub notes: Vec<String>,
}

impl Asked<'_> {
    /// whether a milestone counts here: it is closed, or everything beneath it is, and it was not dropped
    pub(crate) fn is_over(&self, l: &Loose) -> Result<bool> {
        let dropped = std::iter::once(&l.mile).chain(&l.above).any(|t| t.status == "cancelled");
        Ok(!dropped && (l.mile.status == "done" || (self.s.open_children(l.mile.id)? == 0 && l.below.iter().any(|t| t.status == "done"))))
    }

    /// what there is of one milestone, by repository
    pub(crate) fn unrecorded(&self, l: &Loose, unasked: &mut Vec<String>) -> Result<Vec<Unrecorded>> {
        let m = &l.mile;
        // (its own repository too: a clean-up may have left nothing of its tasks' branches)
        let work = self.s.work_beneath(&l.below)?;
        let dirs = work.iter().map(|t| &t.repo).chain((m.status == "done").then_some(&m.repo)).filter(|d| !d.is_empty());
        let mut repos: BTreeMap<String, String> = BTreeMap::new();
        for dir in dirs {
            match self.repository(dir) {
                Ok(Some((top, repo))) => { repos.entry(repo).or_insert(top); }
                Ok(None) => {}
                Err(e) => unasked.push(format!("{}: {e}", m.label)),
            }
        }
        let mut out = vec![];
        for (repo, top) in repos {
            if self.records.get(&repo).is_some_and(|all| all.iter().any(|l| l.task == m.id)) {
                continue;
            }
            let found = self.git(&repo).and_then(|g| self.not_landed(&g, l, &work, &top));
            match found {
                Ok(found) => out.extend(found),
                Err(e) => unasked.push(format!("{}: {e}", m.label)),
            }
        }
        Ok(out)
    }

    /// what a milestone's work lands on in a repository: the name of the branch, and what git knows it by
    pub(crate) fn lands_on(&self, g: &Git, m: &Task) -> Option<(String, String)> {
        g.lands_on(if self.is_in(g, m) { &m.base } else { "" })
    }
    /// what its tasks' work is at there
    pub(crate) fn tips(&self, g: &Git, work: &[&Task]) -> Vec<String> {
        work.iter().filter(|t| self.is_in(g, t)).filter_map(|t| tip_of(g, t)).collect()
    }

    fn not_landed(&self, g: &Git, l: &Loose, work: &[&Task], top: &str) -> Result<Option<Unrecorded>> {
        let m = &l.mile;
        let tips = self.tips(g, work);
        let heads: Vec<&str> = g.heads.keys().map(String::as_str).collect();
        let named = named_in(&m.result, &heads);
        let Some((name, base)) = self.lands_on(g, m) else {
            let unknown = || if g.origin.is_some() { g.no_base() } else { format!("which branch is the main one of {} is not known: kfk task set {} base=<branch>", g.repo, m.label) };
            return if tips.is_empty() && named.is_empty() { Ok(None) } else { Err(anyhow!(unknown())) };
        };
        let named: Vec<String> = named.into_iter().filter(|b| *b != name).collect();
        let not_in = |shas: Vec<&str>| -> Result<Vec<String>> {
            let left = g.left(&base, &shas)?;
            Ok(shas.into_iter().zip(left).filter(|(_, l)| *l != Left::Nothing).map(|(sha, _)| sha.to_string()).collect())
        };
        // whether some commits have everything that is left of the tasks' work
        let made = g.commits(&base, &tips.iter().map(String::as_str).collect::<Vec<_>>(), &[])?;
        let left = if made.iter().any(|c| self.is_its(g, c, m)) { not_in(tips.iter().map(String::as_str).collect())? } else { vec![] };
        let is_in = |all: &[&str]| -> Result<bool> { Ok(!left.is_empty() && g.commits(&base, &left.iter().map(String::as_str).collect::<Vec<_>>(), all)?.is_empty()) };

        let at: Vec<&str> = named.iter().map(|b| g.heads[b].as_str()).collect();
        let still = not_in(at.clone())?;
        let named_left: Vec<&str> = named.iter().map(String::as_str).filter(|b| still.contains(&g.heads[*b])).collect();
        // (where all its tasks' branches are there, they say whether its work landed, and not what it names)
        let all_there = tips.len() == work.iter().filter(|t| self.is_in(g, t)).count();
        if left.is_empty() && (named_left.is_empty() || (all_there && !tips.is_empty())) {
            return Ok(None);
        }
        let mut notes: Vec<String> = self.against(l)?.into_iter().collect();
        if named_left.is_empty() && !named.is_empty() {
            if is_in(&at)? {
                return Ok(None);
            }
            notes.push(format!("its result names {}, which is in {name}", named.join(", ")));
        }
        if named_left.len() > 1 {
            notes.push(format!("its result names {}", named_left.join(", ")));
        }
        if g.origin.is_some() && g.heads.get(&name).is_some_and(|main| is_in(&[main]).unwrap_or(false)) {
            notes.push(format!("its work is on your {name} already, which origin does not have yet"));
        }
        let branch = named_left.first().filter(|_| named_left.len() == 1).copied();
        Ok(Some(Unrecorded { milestone: m.label.clone(), title: m.title.clone(), owner: m.owner.clone(), command: to_record(&m.label, branch, &found_at(&g.repo, top)), notes }))
    }
}
