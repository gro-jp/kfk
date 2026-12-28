//! Whose commits a milestone's branch holds. A task's branch begins at what was checked out at the time, so work that
//! nobody meant to send can be on it: the owner's own, or another milestone's. What tells is the commit each of its
//! tasks' branches began at, and not the branches there are now: the owner may have amended theirs since, or deleted it.
use crate::Git;
use anyhow::Result;
use kfk_engine::{began, branches_of};
use kfk_store::{Landing, Task};
use std::collections::HashSet;

/// work of others on a branch: what another milestone has on record, or the branch of one of its tasks
#[derive(Debug, Clone, PartialEq)]
pub enum Other {
    Milestone(i64),
    Branch(String),
}

/// what is on a branch beside the work of its milestone
#[derive(Debug, Default, PartialEq)]
pub struct Beside {
    /// commits that were there before the milestone's tasks began, newest first: `3f2a91c its subject`
    pub before: Vec<String>,
    pub others: Vec<Other>,
    /// tasks of which git does not know any longer where their branch began
    pub unknown: Vec<String>,
}

/// What is beside the work of milestone `m` on the commit `l` has on record; `below` is what is beneath it, and
/// `records` is what is on record in the same repository. Only what `origin` does not have is looked at: the rest is
/// known there already.
pub fn beside(g: &Git, m: &Task, below: &[Task], l: &Landing, records: &[Landing]) -> Result<Beside> {
    let (heads, mut out) = (g.heads()?, Beside::default());
    let new = |args: &[&str]| g.lines(&[&["rev-list"], args, &["--not", "--remotes=origin"]].concat());
    let (mut own, mut starts, mut names): (HashSet<String>, Vec<String>, HashSet<String>) = Default::default();
    // (what was merged into a branch is not what was done on it)
    let done_on = |b: &str, at: &str| new(&["--first-parent", &format!("refs/heads/{b}"), &format!("^{at}")]);
    for t in below {
        for b in branches_of(t).into_iter().filter(|b| heads.contains(b)) {
            match began(&g.repo, &b) {
                Some(at) => {
                    own.extend(done_on(&b, &at)?);
                    starts.push(at);
                }
                None => out.unknown.push(t.label.clone()),
            }
            names.insert(b);
        }
    }
    let starts: Vec<&str> = starts.iter().map(String::as_str).collect();
    let earlier: HashSet<String> = if starts.is_empty() { HashSet::new() } else { new(&starts)?.into_iter().collect() };
    let held: HashSet<String> = new(&[&l.sha])?.into_iter().collect();

    let mut theirs: HashSet<String> = HashSet::new();
    // (one on record at the same commit is no earlier than this one: its tasks tell)
    for r in records.iter().filter(|r| r.task != l.task && r.sha != l.sha && held.contains(&r.sha)) {
        theirs.extend(new(&[&r.sha])?);
        out.others.push(Other::Milestone(r.task));
    }
    for line in g.lines(&["for-each-ref", "--format=%(objectname) %(refname:lstrip=2)", "refs/heads/kfk/"])? {
        let (tip, name) = line.split_once(' ').unwrap_or_default();
        if held.contains(tip) && !names.contains(name) {
            match began(&g.repo, name) {
                // (nothing was committed on it: it is at a commit of somebody else's)
                Some(at) if at == tip => continue,
                Some(at) => theirs.extend(done_on(name, &at)?),
                None if own.contains(tip) => continue,
                None => {}
            }
            out.others.push(Other::Branch(name.to_string()));
        }
    }
    for line in g.lines(&["log", "--no-merges", "--format=%H %ct %h %s", &l.sha, "--not", "--remotes=origin"])? {
        let mut parts = line.splitn(3, ' ');
        let (sha, made, said) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""), parts.next().unwrap_or(""));
        let old = made.parse::<f64>().is_ok_and(|made| made < m.created);
        if !own.contains(sha) && !theirs.contains(sha) && (old || earlier.contains(sha)) {
            out.before.push(said.to_string());
        }
    }
    Ok(out)
}
