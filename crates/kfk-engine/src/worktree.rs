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
/// The index of a worktree is the last thing that `git worktree add` writes, once every file is in place. Until then, and
/// for a moment longer, it holds a lock of its own on the worktree, which says `initializing`. A git that is killed
/// outright leaves that lock; one that is asked to stop takes apart what it made, the lock and the other administrative
/// files first, and may be cut short over that. So a worktree is whole when that lock is off and none of `HEAD`,
/// `commondir`, `gitdir` and `index` among its administrative files is missing or empty. Any other lock is somebody's,
/// who wants the worktree kept, and does not matter here. (`HEAD` can be a link that leads nowhere from there:
/// `core.preferSymlinkRefs`.)
///
/// (A worktree of which some files are gone because a `git worktree remove` was cut short has all four: that cannot be
/// told from an agent's own deletions.)
pub fn not_whole(wt: &str) -> Option<NotWhole> {
    let Some(admin) = admin_of(wt) else {
        return Some(NotWhole(format!("{wt} is not a worktree that git has made: there is no `.git` in it that names one")));
    };
    if fs::read_to_string(admin.join("locked")).is_ok_and(|why| why.trim() == "initializing") {
        return Some(NotWhole(format!("git has not finished making the worktree {wt}, or was stopped while it did")));
    }
    let gone: Vec<&str> = ["HEAD", "commondir", "gitdir", "index"].into_iter().filter(|f| fs::symlink_metadata(admin.join(f)).map(|m| m.len() == 0).unwrap_or(true)).collect();
    (!gone.is_empty()).then(|| NotWhole(format!("{wt} is not a whole worktree: of its administrative files in {} these are missing or empty: {}", admin.display(), gone.join(", "))))
}

/// what one of a worktree's administrative files names, if it names anything
fn named(wt: &str, file: &str) -> Option<PathBuf> {
    let admin = admin_of(wt)?;
    let names = fs::read_to_string(admin.join(file)).ok()?;
    (!names.trim().is_empty()).then(|| admin.join(names.trim()))
}

/// what is at a path, by what it is and not by the path
pub fn same(p: &Path) -> Option<(u64, u64)> {
    fs::metadata(p).ok().map(|m| (m.dev(), m.ino()))
}

/// the repository of a worktree is seen to be another one
pub fn another_repositorys(wt: &str, common: &Path) -> bool {
    named(wt, "commondir").and_then(|c| same(&c)).is_some_and(|c| Some(c) != same(common))
}

/// The administrative files of a worktree are its own, and not those of another that it is a copy of. One that was moved,
/// with its data home, is named by where it was, where nothing is now: its name is the same.
pub fn its_own(wt: &str) -> bool {
    let (names, own) = (named(wt, "gitdir").unwrap_or_default(), Path::new(wt).join(".git"));
    let name = |p: &Path| p.parent().and_then(|d| d.file_name().map(|n| n.to_os_string()));
    if same(&names).is_some() { same(&names) == same(&own) } else { name(&names) == name(&own) }
}

/// A worktree of the task's that is whole, and its own: with the administrative files of no other worktree (a copy has
/// the original's, and work in it would go to the original's index and branch), in the repository the task names now
/// (it may have been filed against another one).
pub fn whole(t: &Task, wt: &str, common: &Path) -> Result<()> {
    if let Some(NotWhole(why)) = not_whole(wt) {
        return Err(NotWhole(format!("{why}. {}", another(t))).into());
    }
    if !its_own(wt) {
        return Err(anyhow!("{wt} has the administrative files of another worktree ({}). {}", named(wt, "gitdir").unwrap_or_default().display(), another(t)));
    }
    if another_repositorys(wt, common) {
        return Err(anyhow!("{wt} is a worktree of another repository than the task names now ({}). {}", named(wt, "commondir").unwrap_or_default().display(), another(t)));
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
