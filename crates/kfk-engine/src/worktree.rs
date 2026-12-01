//! whether what is in the place of a task's worktree is one to work in; and clearing it away when it is not
use crate::prelude::*;
use std::path::{Path, PathBuf};

/// What is in the place of a worktree. With the words for it, where it is not a whole worktree.
///
/// `git worktree add` keeps a lock on the worktree it is making (a file `locked` among the worktree's
/// administrative files, which the `.git` in the worktree names) from before the directory is there until the
/// last file is in place; the index of the worktree is the last thing it writes, just before it takes the lock
/// off. A git that is killed outright in between leaves the lock, and the worktree half-made. A git that is asked
/// to stop in between takes apart what it made, the lock first and then the other administrative files, and may
/// be cut short over that, or leave what another of its processes was still writing. So a worktree is whole when
/// no lock is on it and none of `HEAD`, `commondir`, `gitdir` and `index` is missing or empty.
///
/// (Git takes its lock off before it runs the repository's `post-checkout` hook, if there is one: the files are
/// all there then, and the hook is not waited for. And a worktree that `git worktree remove` was cut short over
/// has all of this, and not all of its files: that cannot be told from an agent's own deletions.)
#[derive(Debug, Clone, PartialEq)]
pub enum State {
    Whole,
    /// git is making it, or was killed outright while it did
    Making(String),
    /// whole, and locked: by someone, or by a git that was killed just before it took its own lock off
    Locked(String),
    /// anything else: what git took apart or never finished, what is no worktree, or not this one, or not this
    /// repository's
    Other(String),
}

/// Why a worktree is not one to work in; what can be done about it, by someone who has looked; and how long it is
/// worth waiting for it to become whole by itself (the longest, in seconds; none: as long as is configured).
#[derive(Debug, Clone, PartialEq)]
pub struct Unfinished {
    pub why: String,
    pub what_to_do: String,
    pub at_most: Option<f64>,
}

/// what nothing but a git that is busy with it for a moment would mend
const A_MOMENT: f64 = 10.0;

/// the administrative files that the `.git` in a worktree names
pub fn admin_of(wt: &str) -> Option<PathBuf> {
    let names = fs::read_to_string(format!("{wt}/.git")).ok()?;
    names.trim().strip_prefix("gitdir: ").map(|a| Path::new(wt).join(a))
}

/// The path that a file among the administrative files names, as git reads it: relative to them.
fn named(admin: &Path, file: &str) -> PathBuf {
    admin.join(fs::read_to_string(admin.join(file)).unwrap_or_default().trim())
}

/// What is in the place of a worktree (see `State`). With `common`, the git directory of the repository it is to be
/// a worktree of: one of another repository is not it.
pub fn state(wt: &str, common: Option<&Path>) -> State {
    let Some(admin) = admin_of(wt) else {
        return State::Other(format!("{wt} is not a worktree that git has made: there is no `.git` in it that names one"));
    };
    let gone: Vec<&str> = ["HEAD", "commondir", "gitdir", "index"].into_iter().filter(|f| fs::metadata(admin.join(f)).map(|m| m.len() == 0).unwrap_or(true)).collect();
    match (admin.join("locked"), gone.is_empty()) {
        (lock, true) if lock.exists() => return State::Locked(format!("the worktree {wt} is whole, and locked ({} is there)", lock.display())),
        (lock, false) if lock.exists() => return State::Making(format!("git has not finished making the worktree {wt}, or was stopped while it did: {} is there", lock.display())),
        (_, false) => return State::Other(format!("{wt} is not a whole worktree: of its administrative files in {} these are missing or empty: {}", admin.display(), gone.join(", "))),
        _ => {}
    }
    // Whose they are. A worktree that was moved, with its data home, is named by where it was, where nothing is now:
    // it is still the one. And one `.git` may be reached by more than one path.
    let real = |p: &Path| fs::canonicalize(p).ok();
    let (names, own) = (real(&named(&admin, "gitdir")), real(&Path::new(wt).join(".git")));
    if names.is_some() && names != own {
        return State::Other(format!("{wt} has the administrative files of another worktree: {} names {}", admin.display(), names.unwrap_or_default().display()));
    }
    let of = real(&named(&admin, "commondir"));
    if common.is_some() && of.as_deref() != common {
        return State::Other(format!("{wt} is a worktree of another repository: {}", of.unwrap_or_default().display()));
    }
    State::Whole
}

impl State {
    /// why it is not one to work in, if it is not
    pub fn unfinished(self, t: &Task, top: &str, wt: &str) -> Option<Unfinished> {
        let q = |p: &str| format!("'{}'", p.replace('\'', "'\\''"));
        let clear = format!("kfk task clear-worktree {} moves it away (nothing is deleted)", t.label);
        let (why, what_to_do, at_most) = match self {
            State::Whole => return None,
            State::Making(why) => (why, format!("If no git is at work on it any more: {clear}"), None),
            State::Locked(why) => (why, format!("To unlock it: git -C {} worktree unlock {}", q(top), q(wt)), Some(A_MOMENT)),
            State::Other(why) => (why, format!("{clear}; or, if its repository was moved: git -C {} worktree repair {}", q(top), q(wt)), Some(A_MOMENT)),
        };
        Some(Unfinished { why, what_to_do: format!("{what_to_do}. Then: kfk task reopen {}", t.label), at_most })
    }
}

/// Why the task's worktree, if there is one already, is not one to work in. Asked often, by a runner that waits for
/// it: git is asked only when there is something to say. Where git cannot be asked just then, a runner that is
/// `waiting` already has no other answer than it had.
pub fn worktree_unfinished(s: &Store, t: &Task, waiting: bool) -> Option<Unfinished> {
    let wt = worktree_of(s, t);
    let state = Some(&t.repo).filter(|r| !r.is_empty() && Path::new(&wt).is_dir()).map(|_| state(&wt, None)).filter(|st| *st != State::Whole)?;
    let top = match repository(s, t) {
        Ok(top) => top?,
        Err(_) if waiting => t.repo.clone(),
        Err(_) => return None,
    };
    state.unfinished(t, &top, &wt)
}

/// everything in a directory, into another (administrative files: small)
fn copy_all(from: &Path, to: &Path) -> Result<()> {
    fs::create_dir_all(to)?;
    for e in fs::read_dir(from)?.flatten() {
        let (e, to) = (e.path(), to.join(e.file_name()));
        if e.is_dir() { copy_all(&e, &to)? } else { fs::copy(&e, &to).map(|_| ())? }
    }
    Ok(())
}

/// Clear the task's worktree away, so that its next attempt makes it again from the task's branch. Nothing is
/// deleted: the directory is moved to `cleared/` in the data home, and what git has on record of the worktree is
/// copied into it before it is taken from the repository (with its `.git` renamed: a git command in the moved
/// directory would otherwise act on the new worktree's index and branch). Nothing else of the repository is
/// touched: not `git worktree prune`, which forgets every worktree that is out of reach just then.
///
/// Not while anyone is at work on it: a runner or an attempt of the task, or any process of this user whose working
/// directory is in it (a git that is still making it, a shell). And not one that is whole, unless that is asked for.
pub fn clear_worktree(s: &Store, t: &Task, anyway: bool) -> Result<String> {
    let (wt, l) = (worktree_of(s, t), &t.label);
    if t.status == "running" || s.runs_of(t.id)?.iter().any(|r| r.status == "running") {
        return Err(anyhow!("{l} is being worked on (kfk task pause {l} --stop ends that)"));
    }
    let top = Some(&t.repo).filter(|r| Path::new(r).is_dir()).and_then(|r| toplevel(r).ok().flatten());
    let common = top.as_deref().and_then(common_dir);
    let there = Path::new(&wt).is_dir();
    let admin = admin_of(&wt).filter(|_| there).or_else(|| registered(common.as_deref()?, &wt)).filter(|a| a.is_dir() && mine(a, &wt));
    if !there && admin.is_none() {
        return Err(anyhow!("there is no worktree of {l} at {wt}"));
    }
    let at_work = kfk_util::inside(&wt);
    if !at_work.is_empty() {
        return Err(anyhow!("someone is at work in {wt}: process {}", at_work.iter().map(|p| p.to_string()).collect::<Vec<_>>().join(", ")));
    }
    if there && !anyway && matches!(state(&wt, common.as_deref()), State::Whole | State::Locked(_)) {
        return Err(anyhow!("the worktree {wt} is whole (--anyway clears it away all the same; git worktree unlock takes a lock off)"));
    }
    let aside = (1..).map(|n| format!("{}/cleared/{}-{n}", s.kh, t.slug())).find(|d| !Path::new(d).exists()).unwrap_or_default();
    fs::create_dir_all(format!("{}/cleared", s.kh))?;
    if there {
        fs::rename(&wt, &aside)?;
        let _ = fs::rename(format!("{aside}/.git"), format!("{aside}/git-was"));
    }
    if let Some(admin) = admin {
        copy_all(&admin, Path::new(&format!("{aside}/git-admin-was")))?;
        fs::remove_dir_all(&admin)?;
    }
    Ok(format!("{l}: its worktree was moved to {aside} (nothing was deleted; its `.git` is `git-was` there, and what git had on record of it is in `git-admin-was`). The next attempt makes it again from the branch kfk/{}, or from its base where there is no such branch", t.slug()))
}

/// The administrative files that a repository has for a worktree, by where they say it is.
fn registered(common: &Path, wt: &str) -> Option<PathBuf> {
    fs::read_dir(common.join("worktrees")).ok()?.flatten().map(|e| e.path()).find(|a| says(a, wt))
}

/// administrative files that name this worktree as theirs (it need not be there any more)
fn says(admin: &Path, wt: &str) -> bool {
    let (gitdir, wt) = (named(admin, "gitdir"), Path::new(wt));
    let real = |p: &Path| p.parent().and_then(|d| fs::canonicalize(d).ok()).map(|d| d.join(p.file_name().unwrap_or_default()));
    gitdir.ends_with(".git") && gitdir.parent().is_some_and(|d| d == wt || (real(d).is_some() && real(d) == real(wt)))
}

/// Administrative files that are this worktree's to clear away: they name it; or they name one of its name where
/// nothing is now (it was moved, with its data home), or none (git had not got that far).
fn mine(admin: &Path, wt: &str) -> bool {
    let (gitdir, name) = (named(admin, "gitdir"), Path::new(wt).file_name());
    let nameless = fs::metadata(admin.join("gitdir")).map(|m| m.len() == 0).unwrap_or(true);
    let of_its_name = if nameless { admin.file_name() == name } else { gitdir.parent().and_then(|d| d.file_name()) == name };
    admin.parent().is_some_and(|w| w.ends_with("worktrees")) && (says(admin, wt) || (of_its_name && !gitdir.is_file()))
}
