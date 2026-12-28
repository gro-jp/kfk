//! what the tasks beneath a milestone left in git: which of their commits a branch does not hold, and in which
//! repositories there is work to integrate at all
use crate::prelude::*;
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// what a repository is known by, whichever of its worktrees it is asked in: the git directory that they share
pub(crate) fn known_by(top: &str) -> Result<String> {
    Ok(fs::canonicalize(common_dir(top)?)?.to_string_lossy().into_owned())
}

/// Where a person finds that repository: its main checkout, and not the worktree somebody integrated in, which is
/// removed one day. Where it has none (a bare one, whatever its name), the worktree all the same.
pub(crate) fn found_at(repo: &str, top: &str) -> String {
    let main = repo.strip_suffix("/.git").filter(|main| toplevel(main).is_ok_and(|t| t.as_deref() == Some(*main)));
    main.unwrap_or(top).to_string()
}

/// the branches of a repository that hold commits which none of `than` holds
fn ahead(repo: &str, than: &[String]) -> BTreeSet<String> {
    let not: Vec<String> = than.iter().map(|r| format!("--no-merged={r}")).collect();
    let args: Vec<&str> = ["for-each-ref", "--format=%(refname:lstrip=2)"].into_iter().chain(not.iter().map(String::as_str)).chain(["refs/heads/"]).collect();
    git_says(repo, &args).unwrap_or_default().lines().map(String::from).collect()
}

/// of the branches with these names, here and as last fetched, those that there are
pub(crate) fn there(repo: &str, names: &[String]) -> Vec<String> {
    let all: Vec<String> = names.iter().filter(|n| !n.is_empty()).flat_map(|n| [format!("refs/heads/{n}"), format!("refs/remotes/origin/{n}")]).collect();
    let args: Vec<&str> = ["for-each-ref", "--format=%(refname)"].into_iter().chain(all.iter().map(String::as_str)).collect();
    git_says(repo, &args).unwrap_or_default().lines().filter(|l| all.iter().any(|a| a == l)).map(String::from).collect()
}

/// What a task's work is on: the branch or the commit its result names (an agent may have renamed its branch, or left
/// it), else the task's own branch.
enum On {
    Branch(String),
    Commit(String),
}
fn on(t: &Task) -> On {
    let named = |what: &str| t.result.strip_prefix(what).and_then(|r| r.split_once(", ")).map(|(name, _)| name.to_string()).filter(|n| !n.contains(' '));
    named("branch ").map(On::Branch).or(named("commit ").map(On::Commit)).unwrap_or(On::Branch(branch_of(t, t.tree)))
}

/// The tasks beneath a milestone whose commits belong to its work: those that are done, and no reviews, not under a
/// ticket that was dropped, and none that was split and done in its parts (what its own attempts left had failed).
fn work<'a>(s: &Store, below: &'a [Task]) -> Result<Vec<&'a Task>> {
    let by: HashMap<i64, &Task> = below.iter().map(|t| (t.id, t)).collect();
    let dropped = |t: &Task| std::iter::successors(t.parent.and_then(|p| by.get(&p)), |a| a.parent.and_then(|p| by.get(&p))).take(below.len()).any(|a| a.status == "cancelled");
    let mut out = vec![];
    for t in below.iter().filter(|t| t.status == "done" && !t.repo.is_empty() && t.reviews.is_none() && !dropped(t)) {
        if !below.iter().any(|k| k.parent == Some(t.id)) || s.runs_of(t.id)?.iter().any(|r| r.status == "pass") {
            out.push(t);
        }
    }
    Ok(out)
}

/// a repository in which tasks beneath a milestone left commits that are not in what the work lands on there
pub struct Place<'a> {
    pub repo: String,
    pub top: String,
    pub tasks: Vec<&'a Task>,
}

/// Those repositories, by where they are found. A directory that is gone, or a plain one, has nothing to integrate.
pub fn places<'a>(s: &Store, m: &Task, below: &'a [Task]) -> Result<Vec<Place<'a>>> {
    let mut at: BTreeMap<&str, Vec<&Task>> = BTreeMap::new();
    work(s, below)?.into_iter().for_each(|t| at.entry(&t.repo).or_default().push(t));
    let mut all: BTreeMap<String, Place> = BTreeMap::new();
    for (dir, tasks) in at {
        let Some((top, repo)) = toplevel(dir).ok().flatten().and_then(|t| known_by(&t).ok().map(|k| (t, k))) else { continue };
        let new = ahead(&repo, &there(&repo, &lands_on(s, m, &repo)));
        let left = tasks.into_iter().filter(|t| match on(t) { On::Branch(b) => new.contains(&b), On::Commit(_) => true });
        let left: Vec<&Task> = left.collect();
        if !left.is_empty() {
            let top = found_at(&repo, &top);
            all.entry(top.clone()).or_insert(Place { repo, top, tasks: vec![] }).tasks.extend(left);
        }
    }
    Ok(all.into_values().collect())
}

/// the tasks of a place whose commits are not all in this one
pub(crate) fn missing<'a>(p: &Place<'a>, sha: &str) -> Vec<&'a Task> {
    let not_in = ahead(&p.repo, &[sha.to_string()]);
    // (a commit that is not there any more cannot be told: git says so with another number than 1)
    let out = |t: &Task| match on(t) {
        On::Branch(b) => not_in.contains(&b),
        On::Commit(c) => git_ran("git", &p.repo, &["merge-base", "--is-ancestor", &c, sha]).is_ok_and(|(code, _, _)| code == Some(1)),
    };
    p.tasks.iter().filter(|t| out(t)).copied().collect()
}

/// whether that is the milestone's own repository, and not another one its tasks worked in
pub fn is_own(s: &Store, m: &Task, repo: &str) -> bool {
    repository(s, m).ok().flatten().and_then(|top| known_by(&top).ok()).is_some_and(|k| k == repo)
}

/// The branches that the milestone's work goes to in the end, and is not integrated on: the repository's main one, and,
/// in the milestone's own repository, the one it starts from.
pub(crate) fn lands_on(s: &Store, m: &Task, repo: &str) -> Vec<String> {
    let own = is_own(s, m, repo);
    let default = git_says(repo, &["symbolic-ref", "--short", "refs/remotes/origin/HEAD"]).unwrap_or_default();
    [if own { m.base.as_str() } else { "" }, &default, "main", "master"].iter().map(|b| b.strip_prefix("origin/").unwrap_or(b).to_string()).collect()
}
