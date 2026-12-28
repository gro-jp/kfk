//! another worktree for a task whose own cannot be worked in
use crate::prelude::*;
use crate::start::{commit_at, forget_start};
use std::path::Path;

/// Whether another worktree helps where the task's was not made: something is in its place, or git has that place or
/// its branch on record for a worktree already. Where git cannot list the worktrees, no other can be made either.
pub fn taken(t: &Task, wt: &str, top: &str) -> Result<bool> {
    let (code, list, said) = git_ran("git", top, &["worktree", "list", "--porcelain"])?;
    if code != Some(0) {
        return Err(anyhow!("git cannot list the worktrees of {top}: {} (docs/troubleshooting.md, `git worktree` commands fail)", why(&said)));
    }
    let (dir, name) = (Path::new(wt).parent().unwrap_or(Path::new("/")), Path::new(wt).file_name().unwrap_or_default());
    let on_record = [wt.to_string(), fs::canonicalize(dir).unwrap_or_default().join(name).display().to_string()].map(|at| format!("worktree {at}"));
    let branch = format!("branch refs/heads/{}", branch_of(t, t.tree));
    Ok(fs::symlink_metadata(wt).is_ok() || list.lines().any(|l| l == branch || on_record.iter().any(|r| r == l)))
}

/// Where the branch of the worktree a task is on begins, for git and in words: where the branch is that an attempt of the
/// task worked on last; where that branch is gone, at what its worktree is on; or at the task's base.
///
/// By what is on record of the attempts that had a process, not by a name that happens to be there: another data home's
/// tasks have the same names. So not a branch of a worktree that is seen to be of another repository than the task
/// names now.
pub fn begins_at(s: &Store, t: &Task, top: &str) -> Result<(String, String)> {
    let common = common_dir(top)?;
    let tree = |wd: &str| (0..=t.tree).find(|n| wd.ends_with(&format!("/wt/{}", tree_name(t, *n))));
    let worked = s.runs_of(t.id)?.iter().rev().filter(|r| r.pid.is_some()).filter_map(|r| tree(&r.wd)).find(|n| !another_repositorys(&tree_at(s, t, *n), &common));
    if let Some(n) = worked {
        let (wt, br) = (tree_at(s, t, n), branch_of(t, n));
        if has_branch(top, &br)? {
            return Ok((format!("refs/heads/{br}"), br));
        }
        if let Some(head) = git_says(&wt, &["rev-parse", "HEAD"]).filter(|_| its_own(&wt)) {
            return Ok((head.clone(), format!("{head}, where {wt} is")));
        }
    }
    Ok((as_git_knows(top, base(t)), format!("its base, {}", base(t))))
}

/// A task's base as git is to be told it. A branch that only remotes have is said by its full name: the one that
/// `checkout.defaultRemote` names comes first, as for git, then `origin`, then the only one that has it. A name that
/// nobody has is said in full as well, and git refuses it: of a short one it would make a branch here, from a remote
/// that it guesses, and put the worktree on that and not on the task's own.
pub(crate) fn as_git_knows(top: &str, base: &str) -> String {
    let is_a_name = || !["HEAD", "-"].contains(&base) && git(top, &["check-ref-format", &format!("refs/heads/{base}")]).0;
    if commit_at(top, base).is_some() || !is_a_name() {
        return base.into();
    }
    let (first, remotes) = (git_says(top, &["config", "--get", "checkout.defaultRemote"]).unwrap_or_default(), git_says(top, &["remote"]).unwrap_or_default());
    let has = |remote: &&str| commit_at(top, &format!("refs/remotes/{remote}/{base}")).is_some();
    let all: Vec<&str> = remotes.lines().filter(has).collect();
    let one = [first.as_str(), "origin"].into_iter().find(|r| all.contains(r)).or(all.first().copied().filter(|_| all.len() == 1));
    one.map_or(format!("refs/heads/{base}"), |remote| format!("refs/remotes/{remote}/{base}"))
}

/// The open tasks that are to begin where the task's branch was, in the same repository: those that would begin there
/// now (their own work, if they had any, is not on record or gone), and the others, which have begun already, or whose
/// repository could not be asked. Not by a branch name: another data home's tasks have the same names.
fn based_on(s: &Store, t: &Task, top: &str) -> Result<(Vec<Task>, Vec<Task>)> {
    let (was, ours) = ((0..=t.tree).map(|n| branch_of(t, n)).collect::<Vec<_>>(), same(&common_dir(top)?));
    let (mut movable, mut not) = (vec![], vec![]);
    for b in s.based_on(&was)? {
        let its = repository(s, &b).ok().flatten();
        match its.as_deref().map(|its| (common_dir(its).ok().map(|c| same(&c) == ours), its)) {
            Some((Some(false), _)) => {}
            Some((Some(true), its)) if begins_at(s, &b, its).is_ok_and(|(_, words)| words.starts_with("its base")) => movable.push(b),
            _ => not.push(b),
        }
    }
    Ok((movable, not))
}

/// Give the task another worktree, with a branch of its own. Where an attempt of it worked before, the branch is made here,
/// at that work, so that what is based on it now has it; otherwise the next attempt makes it, at the task's base as it is
/// then. What there was stays as it is, with whatever is in it. Not while an attempt of the task is running, and not where
/// the worktree it has is whole.
pub fn new_worktree(s: &Store, t: &Task) -> Result<String> {
    let _ = recover(s); // (an attempt whose runner died is not running)
    let (t, l) = (s.task(t.id)?, &t.label);
    if !["task", "sub"].contains(&t.kind.as_str()) || ["done", "cancelled"].contains(&t.status.as_str()) {
        return Err(anyhow!("{l} is a {} that is {}: no attempt of it needs a worktree", t.kind_name(), t.status));
    }
    if s.runs_of(t.id)?.iter().any(|r| r.status == "running") {
        return Err(anyhow!("an attempt of {l} is running (kfk task pause {l} --stop ends it, and kfk task resume {l} lets the task go on)"));
    }
    let top = repository(s, &t)?.ok_or(anyhow!("{l} works in no git repository, and so in no worktree"))?;
    let at = worktree_of(s, &t);
    taken(&t, &at, &top)?; // (no worktree can be made where git cannot list them)
    if Path::new(&at).is_dir() && whole(&t, &at, &common_dir(&top)?).is_ok() {
        return Err(anyhow!("the worktree of {l}, {at}, is whole: its next attempt works there"));
    }
    let (begin, words) = begins_at(s, &t, &top)?;
    let mut next = t.tree + 1;
    while fs::symlink_metadata(tree_at(s, &t, next)).is_ok() || has_branch(&top, &branch_of(&t, next))? {
        next += 1;
    }
    let (branch, (movable, not)) = (branch_of(&t, next), based_on(s, &t, &top)?);
    if !words.starts_with("its base") {
        forget_start(s, &t, &top, &branch)?;
        let sha = commit_at(&top, &begin);
        let (ok, said) = git(&top, &["branch", "--no-track", &branch, &begin]);
        if !ok {
            return Err(anyhow!("git could not make the branch {branch} at {words}: {}", why(&said)));
        }
        note_start(s, &t, &top, &branch, sha)?;
    }
    if !s.next_tree(&t, next, &movable, &branch)? {
        return Err(anyhow!("{l} was given another worktree, or an attempt of it began, just now"));
    }
    s.event(Some(t.id), "new-worktree", &format!("{} ({branch})", tree_at(s, &t, next)));
    let (made, left) = match words.starts_with("its base") {
        true => (format!("its next attempt makes it, at {words}"), "the new one does not begin at it"),
        false => (format!("made now, at {words}; what is committed there from now on is not in it"), "what was not committed there is not in the new one"),
    };
    let mut said = format!("{l}: its next attempt works in {}, on a branch of its own, {branch}: {made}. What is in {at} stays as it is; {left}.", tree_at(s, &t, next));
    let on = work_is_on(s, &t, &at);
    if its_own(&at) && !on.is_empty() && on != format!("branch {}, ", branch_of(&t, t.tree)) && !words.ends_with(&format!("where {at} is")) {
        said += &format!(" It is on {}: that is not in the new one either.", on.trim_end_matches(", "));
    }
    let labels = |of: &[Task]| of.iter().map(|b| b.label.clone()).collect::<Vec<_>>().join(", ");
    // (one whose first branch is there already, left by an earlier data home, is worked on as that branch is)
    let own = |b: &Task| repository(s, b).ok().flatten().is_some_and(|its| has_branch(&its, &branch_of(b, b.tree)).unwrap_or(true));
    let (has, fresh): (Vec<Task>, Vec<Task>) = movable.into_iter().partition(own);
    for (of, what) in [(&fresh, "Based on it now, as on the branch before it"), (&has, "Based on it now, but with a branch of its own already, which is worked on as it is"), (&not, "Based on the branch before it, and begun already")] {
        if !of.is_empty() {
            said += &format!(" {what}: {}.", labels(of));
        }
    }
    Ok(said)
}
