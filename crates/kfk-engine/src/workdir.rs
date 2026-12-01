//! where an agent works: a git worktree per task
use crate::prelude::*;

pub fn git(repo: &str, args: &[&str]) -> (bool, String) {
    git_with("git", repo, args)
}

/// (succeeded, what it printed) of `<bin> -C <repo> <args>`; one that could not be run did not succeed
pub fn git_with(bin: &str, repo: &str, args: &[&str]) -> (bool, String) {
    git_ran(bin, repo, args).map(|(ok, out, err)| (ok, format!("{out}\n{err}").trim().to_string())).unwrap_or_else(|e| (false, e.to_string()))
}

/// The same, telling a git that could not be run from one that ran and failed, and what it printed from what it
/// had to say beside it. The repository is the one that is named: whatever the caller's environment says of
/// another (a kfk that was started from inside a git hook has `GIT_DIR` set) is not handed on.
fn git_ran(bin: &str, repo: &str, args: &[&str]) -> std::io::Result<(bool, String, String)> {
    let o = Command::new(bin).arg("-C").arg(repo).args(args).env_remove("GIT_DIR").env_remove("GIT_WORK_TREE").env_remove("GIT_INDEX_FILE").output()?;
    Ok((o.status.success(), String::from_utf8_lossy(&o.stdout).trim().to_string(), String::from_utf8_lossy(&o.stderr).trim().to_string()))
}

/// The top of the git repository a directory is in; none when it is in none, which makes it a plain directory.
///
/// A repository must not be taken for a plain directory: the agent would then work on the repository's own files,
/// with no branch of its own. So these are errors, with git's words: git cannot be run; git knows a repository
/// here that has no work tree (a bare one, the inside of a `.git`); git does not accept a directory that is in a
/// repository by the look of it (a `.git` in it or above it, or the layout of a bare repository).
fn toplevel(dir: &str) -> Result<Option<String>> {
    let ask = |what: &str| git_ran("git", dir, &["rev-parse", what]).map_err(|e| anyhow!("git could not be run ({e}), so {dir} cannot be told from a plain directory"));
    let (ok, top, said) = ask("--show-toplevel")?;
    if ok {
        return Ok(Some(top));
    }
    // (the start of what git said is kept: its first line is the reason)
    let said: String = said.chars().take(600).collect();
    if ask("--git-dir")?.0 {
        return Err(anyhow!("{dir} is in a git repository that has no work tree (a bare one, or the inside of a `.git`): {said}"));
    }
    // by the look of it: a `.git` in the directory or above it, or the directory or one above it is itself laid out
    // as a repository without a work tree is
    let looks = |d: &std::path::Path| d.join(".git").exists().then(|| d.join(".git")).or_else(|| (d.join("HEAD").is_file() && d.join("objects").is_dir() && d.join("refs").is_dir()).then(|| d.to_path_buf()));
    match fs::canonicalize(dir).ok().and_then(|d| d.ancestors().find_map(looks)) {
        Some(found) => Err(anyhow!("{dir} is in a git repository by {}, and git does not accept it: {said}", found.display())),
        None => Ok(None),
    }
}

/// Why a directory is not a worktree to work in, if it is not; and whether that is because git's lock is on it.
///
/// `git worktree add` keeps a lock on the worktree it is making (a file `locked` among the worktree's
/// administrative files, which the `.git` in the worktree names) from before the directory is there until the
/// last file is in place; the index of the worktree is the last thing it writes, just before it takes the lock
/// off. A git that is killed outright in between leaves the lock, and the worktree half-made. A git that is asked
/// to stop in between takes apart what it made, the lock first and then the other administrative files, and may
/// be cut short over that, or leave what another of its processes was still writing: a directory whose `.git`
/// names administrative files of which some are gone, or which never got an index. None of these is worked in:
/// a worktree is whole when no lock is on it and all of `HEAD`, `commondir`, `gitdir` and `index` are there. Nor
/// is a directory without a `.git` that names any. A worktree that someone has locked by hand has the same
/// lock, and is not worked in either.
///
/// (Git takes its lock off before it runs the repository's `post-checkout` hook, if there is one: the files are
/// all there then, and the hook is not waited for.)
fn state(wt: &str) -> Option<(String, bool)> {
    let names = fs::read_to_string(format!("{wt}/.git")).unwrap_or_default();
    let Some(admin) = names.trim().strip_prefix("gitdir: ").map(|a| std::path::Path::new(wt).join(a)) else {
        return Some((format!("{wt} is not a worktree that git has made: there is no `.git` in it that names one"), false));
    };
    if admin.join("locked").exists() {
        return Some((format!("git has not finished making the worktree {wt}, or was stopped while it did: {} is there", admin.join("locked").display()), true));
    }
    let gone: Vec<&str> = ["HEAD", "commondir", "gitdir", "index"].into_iter().filter(|f| !admin.join(f).exists()).collect();
    (!gone.is_empty()).then(|| (format!("{wt} is not a whole worktree: of its administrative files in {} these are not there: {}", admin.display(), gone.join(", ")), false))
}

/// why a directory is not a worktree to work in, if it is not (see `state`)
pub fn unfinished(wt: &str) -> Option<String> {
    state(wt).map(|(why, _)| why)
}

/// the task's repository, if it is a git repository, and where the task's worktree of it is or will be
fn worktree(s: &Store, t: &Task) -> Result<Option<(String, String)>> {
    if t.repo.is_empty() {
        return Ok(None);
    }
    if !std::path::Path::new(&t.repo).is_dir() {
        return Err(anyhow!("the task's repository is not there: {}", t.repo));
    }
    Ok(toplevel(&t.repo)?.map(|top| (top, format!("{}/wt/{}", s.kh, t.slug()))))
}

/// Why the task's worktree, if there is one already, is not one to work in (see `state`); and what to do about it
/// when nothing is at work on it any more. The two are apart because the second is for someone who has looked:
/// it is not left standing on a task whose worktree git is busy with.
pub fn worktree_unfinished(s: &Store, t: &Task) -> Option<(String, String)> {
    let (top, wt) = worktree(s, t).ok().flatten().filter(|(_, wt)| std::path::Path::new(wt).is_dir())?;
    state(&wt).map(|(why, locked)| (why, what_to_do(locked, &top, &wt)))
}

/// (The first removes the worktree with what is in it. The second is for what git took apart or never finished,
/// which `git worktree remove` refuses; a worktree whose repository was moved is in that state too, and is
/// mended by `git worktree repair`.)
fn what_to_do(locked: bool, top: &str, wt: &str) -> String {
    match locked {
        true => format!("If no git is at work on it any more, and nothing in it is to be kept: git -C '{top}' worktree remove --force --force '{wt}'"),
        false => format!("If nothing is at work in it: move '{wt}' away (it may hold work that was not committed) and run git -C '{top}' worktree prune; or, if the repository was moved, git -C '{top}' worktree repair '{wt}'"),
    }
}

/// a worktree of the task's repo on a branch named after its label (`kfk/T12`, `kfk/T12.1`), kept across attempts;
/// or a plain directory: the task's own, where it names no repository, or the directory it names, where that is
/// not a git repository
pub fn workdir(s: &Store, t: &Task) -> Result<String> {
    match worktree(s, t)? {
        Some((top, wt)) => {
            let br = format!("kfk/{}", t.slug());
            if let Some((why, locked)) = std::path::Path::new(&wt).is_dir().then(|| state(&wt)).flatten() {
                return Err(anyhow!("{why}. {}", what_to_do(locked, &top, &wt)));
            }
            if !std::path::Path::new(&wt).is_dir() {
                fs::create_dir_all(format!("{}/wt", s.kh))?;
                let base = if t.base.is_empty() { "HEAD" } else { &t.base };
                if !git(&top, &["worktree", "add", "-b", &br, &wt, base]).0 {
                    let (ok, err) = git(&top, &["worktree", "add", &wt, &br]);
                    if !ok {
                        return Err(anyhow!("git worktree add failed: {}", tail_lines(&err, 3, 300)));
                    }
                }
            }
            Ok(wt)
        }
        None if !t.repo.is_empty() => Ok(t.repo.clone()),
        None => {
            let d = format!("{}/work/{}", s.kh, t.slug());
            fs::create_dir_all(&d)?;
            Ok(d)
        }
    }
}
