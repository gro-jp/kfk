//! whether what is in the place of a task's worktree is one to work in; and another worktree when it is not
use crate::prelude::*;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

/// A worktree that is not whole: git is making it, or did not get to the end. It may become whole, so it is waited
/// for before it is given up on.
#[derive(Debug, Clone, PartialEq)]
pub struct NotWhole(pub String);
impl std::fmt::Display for NotWhole {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for NotWhole {}

/// the administrative files that the `.git` in a worktree names
pub fn admin_of(wt: &str) -> Option<PathBuf> {
    let names = fs::read_to_string(format!("{wt}/.git")).ok()?;
    names.trim().strip_prefix("gitdir: ").map(|a| Path::new(wt).join(a))
}

/// Why what is in the place of a worktree is not a whole one, if it is not.
///
/// The index of a worktree is the last thing that `git worktree add` writes, once every file is in place. Until then
/// it holds a lock on the worktree. A git that is killed outright leaves the lock; one that is asked to stop takes
/// apart what it made, the administrative files first, and may be cut short over that. So a worktree is whole when
/// none of `HEAD`, `commondir`, `gitdir` and `index` among its administrative files is missing or empty. A lock on one
/// that has all four is somebody's, who wants it kept, and does not matter here. (`HEAD` can be a link that leads
/// nowhere from there: `core.preferSymlinkRefs`.)
///
/// (A worktree of which some files are gone because a `git worktree remove` was cut short has all four: that cannot be
/// told from an agent's own deletions.)
pub fn not_whole(wt: &str) -> Option<NotWhole> {
    let Some(admin) = admin_of(wt) else {
        return Some(NotWhole(format!("{wt} is not a worktree that git has made: there is no `.git` in it that names one")));
    };
    let gone: Vec<&str> = ["HEAD", "commondir", "gitdir", "index"].into_iter().filter(|f| fs::symlink_metadata(admin.join(f)).map(|m| m.len() == 0).unwrap_or(true)).collect();
    if gone.is_empty() {
        return None;
    }
    Some(NotWhole(match admin.join("locked").exists() {
        true => format!("git has not finished making the worktree {wt}, or was stopped while it did"),
        false => format!("{wt} is not a whole worktree: of its administrative files in {} these are missing or empty: {}", admin.display(), gone.join(", ")),
    }))
}

/// A worktree of the task's that is whole, and its own: with the administrative files of no other worktree (a copy has
/// the original's, and work in it would go to the original's index and branch), in the repository the task names now
/// (it may have been filed against another one). Files and directories are compared by what they are, not by a path.
pub fn whole(t: &Task, wt: &str, common: &Path) -> Result<()> {
    if let Some(NotWhole(why)) = not_whole(wt) {
        return Err(NotWhole(format!("{why}. {}", another(t))).into());
    }
    let admin = admin_of(wt).unwrap_or_default();
    let named = |file: &str| admin.join(fs::read_to_string(admin.join(file)).unwrap_or_default().trim());
    let id = |p: &Path| fs::metadata(p).ok().map(|m| (m.dev(), m.ino()));
    // (one that was moved, with its data home, is named by where it was, where nothing is now: it is still the one)
    let (names, own) = (named("gitdir"), Path::new(wt).join(".git"));
    if id(&names).is_some() && id(&names) != id(&own) {
        return Err(anyhow!("{wt} has the administrative files of another worktree ({}). {}", names.display(), another(t)));
    }
    if id(&named("commondir")) != id(common) {
        return Err(anyhow!("{wt} is a worktree of another repository than the task names now ({}). {}", named("commondir").display(), another(t)));
    }
    Ok(())
}

/// what can be done about a worktree that cannot be worked in
pub fn another(t: &Task) -> String {
    format!("kfk task new-worktree {0} gives the task another one and leaves this as it is; then kfk task reopen {0}", t.label)
}

/// Why the task's worktree, if there is one already, is not a whole one. Asked often, by a runner that waits for it:
/// git is asked only when there is something to say, whether the task's directory is a repository at all. Where git
/// cannot be asked just then, a runner that is `waiting` already has no other answer than it had.
pub fn worktree_unfinished(s: &Store, t: &Task, waiting: bool) -> Option<NotWhole> {
    let wt = worktree_of(s, t);
    let why = if t.repo.is_empty() || !Path::new(&wt).is_dir() { None } else { not_whole(&wt) };
    why.filter(|_| repository(s, t).map(|top| top.is_some()).unwrap_or(waiting))
}

/// Give the task another worktree, with a branch of its own: its next attempt makes it, from where the branch is that
/// an attempt of it worked on last. What there was stays as it is, with whatever is in it. Not while an attempt of the
/// task is running.
pub fn new_worktree(s: &Store, t: &Task) -> Result<String> {
    let _ = recover(s); // (an attempt whose runner died is not running)
    let (t, l) = (s.task(t.id)?, &t.label);
    if t.repo.is_empty() {
        return Err(anyhow!("{l} has no repository, and so no worktree"));
    }
    let at = |n: i64| worktree_of(s, &Task { tree: n, ..t.clone() });
    let free = |n: &i64| fs::symlink_metadata(at(*n)).is_err() && !has_branch(&t.repo, &branch_of(&t, *n));
    let next = (t.tree + 1..).find(free).unwrap_or(t.tree + 1);
    if !s.next_tree(t.id, t.tree, next)? {
        return Err(anyhow!("an attempt of {l} is running (kfk task pause {l} --stop ends it)"));
    }
    s.event(Some(t.id), "new-worktree", &tree_name(&t, next));
    Ok(format!("{l}: its next attempt works in {}, on a branch of its own, {}, which begins at {}. What is in {} stays as it is.", at(next), branch_of(&t, next), begins_at(s, &t, &t.repo, next)?, at(t.tree)))
}
