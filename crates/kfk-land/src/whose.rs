//! Whose commits a milestone's branch holds. A task's branch begins at what was checked out at the time, so work that
//! nobody meant to send can be on it: the owner's own, or another milestone's.
use crate::Git;
use anyhow::Result;
use kfk_engine::branches_of;
use kfk_store::Task;
use std::collections::HashSet;

/// what is on a branch beside the work of its milestone
#[derive(Debug, Default, PartialEq)]
pub struct Beside {
    /// commits that were there before the milestone's tasks began, newest first: `3f2a91c its subject`
    pub before: Vec<String>,
    /// the branches of other milestones' tasks that were merged into it
    pub tasks: Vec<String>,
    /// tasks of which git does not know any longer where their branch began
    pub unknown: Vec<String>,
}

/// The commit a branch began at: git keeps it in the branch's log, for 90 days unless it is told otherwise. (The name
/// of the branch may have changed since; the owner's branch it began on may be gone, or hold other commits now.)
fn began(g: &Git, branch: &str) -> Option<String> {
    let log = g.lines(&["reflog", "show", "--format=%H %gs", &format!("refs/heads/{branch}")]).ok()?;
    log.last()?.split_once(' ').filter(|(_, how)| how.starts_with("branch: Created from")).map(|(at, _)| at.to_string())
}

/// `sha` is on record for milestone `m`, and `below` is what is beneath it. Only what `origin` does not have is looked
/// at: the rest is known there already.
pub fn beside(g: &Git, m: &Task, below: &[Task], sha: &str) -> Result<Beside> {
    let (heads, mut out) = (g.heads()?, Beside::default());
    let (mut own, mut starts): (HashSet<String>, Vec<String>) = Default::default();
    let mut names: HashSet<String> = HashSet::new();
    for t in below {
        for b in branches_of(t).into_iter().filter(|b| heads.contains(b)) {
            match began(g, &b) {
                Some(at) => {
                    own.extend(g.lines(&["rev-list", &format!("refs/heads/{b}"), "--not", &at, "--remotes=origin"])?);
                    starts.push(at);
                }
                None => out.unknown.push(t.label.clone()),
            }
            names.insert(b);
        }
    }
    let ask: Vec<&str> = ["rev-list"].into_iter().chain(starts.iter().map(String::as_str)).chain(["--not", "--remotes=origin"]).collect();
    let earlier: HashSet<String> = if starts.is_empty() { HashSet::new() } else { g.lines(&ask)?.into_iter().collect() };
    let mut held: HashSet<String> = HashSet::new();
    for line in g.lines(&["log", "--format=%H %ct %p%x09%h %s", sha, "--not", "--remotes=origin"])? {
        let (known, said) = line.split_once('\t').unwrap_or((&line, ""));
        let known: Vec<&str> = known.split(' ').collect();
        let old = known[1].parse::<f64>().is_ok_and(|made| made < m.created);
        // (a merge brings nothing of its own: what it merged is asked about by itself)
        if known.len() < 4 && !own.contains(known[0]) && (old || earlier.contains(known[0])) {
            out.before.push(said.to_string());
        }
        held.insert(known[0].to_string());
    }
    for line in g.lines(&["for-each-ref", "--format=%(objectname) %(refname:lstrip=2)", "refs/heads/kfk/"])? {
        let (tip, name) = line.split_once(' ').unwrap_or_default();
        // (a branch that nothing was committed on is at a commit of somebody else's)
        if held.contains(tip) && !own.contains(tip) && !names.contains(name) && began(g, name).is_none_or(|at| at != tip) {
            out.tasks.push(name.to_string());
        }
    }
    Ok(out)
}
