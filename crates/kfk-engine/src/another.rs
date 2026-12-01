//! another worktree for a task whose own cannot be worked in
use crate::prelude::*;
use std::path::Path;

/// Whether another worktree helps where the task's cannot be made: something is in its place, or git has that place or
/// its branch on record for a worktree already. Where git cannot list the worktrees, no other can be made either.
pub fn taken(t: &Task, wt: &str, top: &str) -> Result<bool> {
    let (code, list, said) = git_ran("git", top, &["worktree", "list", "--porcelain"])?;
    if code != Some(0) {
        return Err(anyhow!("git cannot list the worktrees of {top}: {}", why(&said)));
    }
    let (dir, name) = (Path::new(wt).parent().unwrap_or(Path::new("/")), Path::new(wt).file_name().unwrap_or_default());
    let on_record = [wt.to_string(), fs::canonicalize(dir).unwrap_or_default().join(name).display().to_string()].map(|at| format!("worktree {at}"));
    let branch = format!("branch refs/heads/{}", branch_of(t, t.tree));
    Ok(fs::symlink_metadata(wt).is_ok() || list.lines().any(|l| l == branch || on_record.iter().any(|r| r == l)))
}

/// Where the branch of another worktree begins, for git and in words: where the branch is that an attempt of the task
/// worked on last; where that branch is gone, at what its worktree is on; or at the task's base.
///
/// By what is on record of the attempts that had a process, not by a name that happens to be there: another data home's
/// tasks have the same names. So not a branch of a worktree that is seen to be of another repository than the task
/// names now.
fn begins_at(s: &Store, t: &Task, top: &str, common: &Path) -> Result<(String, String)> {
    for r in s.runs_of(t.id)?.iter().rev().filter(|r| r.pid.is_some()) {
        let Some(n) = (0..=t.tree).find(|n| r.wd.ends_with(&format!("/wt/{}", tree_name(t, *n)))) else { continue };
        let (wt, br) = (tree_at(s, t, n), branch_of(t, n));
        if another_repositorys(&wt, common) {
            continue;
        }
        if has_branch(top, &br)? {
            return Ok((format!("refs/heads/{br}"), br));
        }
        let (ok, head) = git(&wt, &["rev-parse", "HEAD"]);
        if ok && its_own(&wt) {
            return Ok((head.clone(), format!("{head}, where {wt} is")));
        }
    }
    Ok((base(t).to_string(), format!("its base, {}", base(t))))
}

/// Give the task another worktree, with a branch of its own, which is made here: its next attempt works there. What
/// there was stays as it is, with whatever is in it. Not while an attempt of the task is running; and only where the
/// worktree the task has cannot be worked in or made.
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
    let (common, at) = (common_dir(&top)?, worktree_of(s, &t));
    if !taken(&t, &at, &top)? {
        return Err(anyhow!("nothing is in the way of the worktree of {l}, {at}: its next attempt makes it"));
    }
    if Path::new(&at).is_dir() && whole(&t, &at, &common).is_ok() {
        return Err(anyhow!("the worktree of {l}, {at}, is whole: its next attempt works there"));
    }
    let (begin, words) = begins_at(s, &t, &top, &common)?;
    let mut next = t.tree + 1;
    while fs::symlink_metadata(tree_at(s, &t, next)).is_ok() || has_branch(&top, &branch_of(&t, next))? {
        next += 1;
    }
    // (made here, not by the attempt: the name is taken, and where it begins is settled)
    let branch = branch_of(&t, next);
    let (ok, said) = git(&top, &["branch", "--no-track", &branch, &begin]);
    if !ok {
        return Err(anyhow!("git could not make the branch {branch} at {words}: {}", why(&said)));
    }
    let was: Vec<String> = (0..=t.tree).map(|n| branch_of(&t, n)).collect();
    let based = s.next_tree(&t, next, &was, &branch)?.ok_or(anyhow!("{l} was given another worktree, or an attempt of it began, just now"))?;
    s.event(Some(t.id), "new-worktree", &format!("{} ({branch})", tree_at(s, &t, next)));
    let based = if based.is_empty() { String::new() } else { format!(" Based on it now, as on the branch before it: {}.", based.join(", ")) };
    Ok(format!("{l}: its next attempt works in {}, on a branch of its own, {branch}, which begins at {words}. What is in {at} stays as it is; what was not committed there is not in the new one.{based}", tree_at(s, &t, next)))
}
