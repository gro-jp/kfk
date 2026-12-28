//! what the tasks beneath a milestone left in git: which of their commits a branch does not hold, and in which
//! repositories there is work to integrate at all
use crate::prelude::*;
use std::collections::{BTreeMap, HashMap};
use std::path::Path;

/// what a repository is known by, whichever of its worktrees it is asked in: the git directory that they share
pub(crate) fn known_by(top: &str) -> Result<String> {
    Ok(fs::canonicalize(common_dir(top)?)?.to_string_lossy().into_owned())
}

/// Where a person finds that repository: its main checkout, and not the worktree somebody integrated in, which is
/// removed one day. Where it has none (a bare one, whatever its name), the worktree all the same.
pub fn found_at(repo: &str, top: &str) -> String {
    let main = repo.strip_suffix("/.git").filter(|main| toplevel(main).is_ok_and(|t| t.as_deref() == Some(*main)));
    main.unwrap_or(top).to_string()
}

/// of the branches with these names, here and as last fetched, those that there are
pub(crate) fn there(repo: &str, names: &[String]) -> Vec<String> {
    let all: Vec<String> = names.iter().filter(|n| !n.is_empty()).flat_map(|n| [format!("refs/heads/{n}"), format!("refs/remotes/origin/{n}")]).collect();
    let args: Vec<&str> = ["for-each-ref", "--format=%(refname)"].into_iter().chain(all.iter().map(String::as_str)).collect();
    git_says(repo, &args).unwrap_or_default().lines().filter(|l| all.iter().any(|a| a == l)).map(String::from).collect()
}

/// The commit a branch began at: git keeps it in the branch's log, for 90 days unless it is told otherwise, and also
/// when the branch is given another name.
pub fn began(repo: &str, branch: &str) -> Option<String> {
    let log = git_says(repo, &["reflog", "show", "--format=%H %gs", &format!("refs/heads/{branch}")])?;
    log.lines().last()?.split_once(' ').filter(|(_, how)| how.starts_with("branch: Created from")).map(|(at, _)| at.to_string())
}

/// whether a commit holds something that none of `than` holds
fn ahead(repo: &str, sha: &str, than: &[&str]) -> bool {
    git_says(repo, &[&["rev-list", "--max-count=1", sha, "--not"], than].concat()).is_some()
}

/// what a task's result says its work is on, as `work_is_on` writes it
fn named<'a>(t: &'a Task, what: &str) -> Option<&'a str> {
    t.result.strip_prefix(what).and_then(|r| r.split_once(", ")).map(|(name, _)| name).filter(|n| !n.contains(' '))
}

/// the branches a task has worked on: those of all the worktrees it has had, and the one its result names
pub fn branches_of(t: &Task) -> Vec<String> {
    let own: Vec<String> = (0..=t.tree).map(|n| branch_of(t, n)).collect();
    let other = named(t, "branch ").map(String::from).filter(|b| !own.contains(b));
    own.into_iter().chain(other).collect()
}

/// What a task's work is at: the branch its result names, or the commit (an agent may have renamed its branch, or left
/// it), else the task's own branch.
pub fn work_rev(t: &Task) -> String {
    named(t, "branch ").map(|b| format!("refs/heads/{b}")).or(named(t, "commit ").map(String::from)).unwrap_or(format!("refs/heads/{}", branch_of(t, t.tree)))
}
/// the commit that is; none where there is no such one
pub fn work_at(repo: &str, t: &Task) -> Option<String> {
    git_says(repo, &["rev-parse", "--verify", "--quiet", &format!("{}^{{commit}}", work_rev(t))])
}

/// The repository a directory is in: its top there, and what it is known by. None for a plain directory; an error
/// where that cannot be told, or the directory is gone.
pub fn repository_at(dir: &str) -> Result<Option<(String, String)>> {
    let top = if Path::new(dir).is_dir() { toplevel(dir)? } else { return Err(anyhow!("{dir} is not there")) };
    top.map(|t| known_by(&t).map(|k| (t, k))).transpose()
}

/// A repository in which tasks beneath a milestone left commits that are not in what the work lands on there: the
/// tasks, each with the commit its work is at.
pub struct Place<'a> {
    pub repo: String,
    pub top: String,
    pub tasks: Vec<(&'a Task, String)>,
}

/// those repositories, and why git could not be asked in others that tasks worked in
#[derive(Default)]
pub struct Places<'a> {
    pub all: Vec<Place<'a>>,
    pub unasked: Vec<String>,
}

pub fn places<'a>(s: &Store, m: &Task, below: &'a [Task]) -> Result<Places<'a>> {
    let mut at: BTreeMap<&str, Vec<&Task>> = BTreeMap::new();
    s.work_beneath(below)?.into_iter().filter(|t| !t.repo.is_empty()).for_each(|t| at.entry(&t.repo).or_default().push(t));
    let (mut found, mut out): (HashMap<String, Place>, Places) = Default::default();
    for (dir, tasks) in at {
        let (top, repo) = match repository_at(dir) {
            Ok(Some(both)) => both,
            // (a plain directory: there is nothing to integrate)
            Ok(None) => continue,
            Err(e) => { out.unasked.push(e.to_string()); continue }
        };
        let lands = there(&repo, &lands_on(s, m, &repo));
        let lands: Vec<&str> = lands.iter().map(String::as_str).collect();
        // (a task's branch may begin at something that is not in the main one: what was there before is not its work)
        let left = |t: &Task| work_at(&repo, t).filter(|sha| ahead(&repo, sha, &lands) && began(&repo, &branch_of(t, t.tree)).is_none_or(|b| ahead(&repo, sha, &[&b])));
        let left: Vec<(&Task, String)> = tasks.into_iter().filter_map(|t| left(t).map(|sha| (t, sha))).collect();
        if !left.is_empty() {
            let top = found_at(&repo, &top);
            found.entry(repo.clone()).or_insert(Place { repo, top, tasks: vec![] }).tasks.extend(left);
        }
    }
    out.all = found.into_values().collect();
    out.all.sort_by(|a, b| a.top.cmp(&b.top));
    Ok(out)
}

/// the tasks of a place whose commits are not all in this one
pub(crate) fn missing<'a>(p: &Place<'a>, sha: &str) -> Vec<&'a Task> {
    p.tasks.iter().filter(|(_, at)| ahead(&p.repo, at, &[sha])).map(|(t, _)| *t).collect()
}

/// whether that is the milestone's own repository, and not another one its tasks worked in
fn is_own(s: &Store, m: &Task, repo: &str) -> bool {
    repository(s, m).ok().flatten().and_then(|top| known_by(&top).ok()).is_some_and(|k| k == repo)
}

/// The branches that the milestone's work goes to in the end, and is not integrated on: the repository's main one, and,
/// in the milestone's own repository, the one it starts from.
pub(crate) fn lands_on(s: &Store, m: &Task, repo: &str) -> Vec<String> {
    let own = is_own(s, m, repo);
    let default = git_says(repo, &["symbolic-ref", "--short", "refs/remotes/origin/HEAD"]).unwrap_or_default();
    [if own { m.base.as_str() } else { "" }, &default, "main", "master"].iter().map(|b| b.strip_prefix("origin/").unwrap_or(b).to_string()).collect()
}
