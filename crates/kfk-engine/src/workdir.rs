//! where an agent works: a git worktree per task
use crate::prelude::*;

pub fn git(repo: &str, args: &[&str]) -> (bool, String) {
    git_with("git", repo, args)
}

/// (succeeded, what it printed) of `<bin> -C <repo> <args>`; one that could not be run did not succeed
pub fn git_with(bin: &str, repo: &str, args: &[&str]) -> (bool, String) {
    git_ran(bin, repo, args).unwrap_or_else(|e| (false, e.to_string()))
}

/// the same, telling a git that could not be run from one that ran and failed
fn git_ran(bin: &str, repo: &str, args: &[&str]) -> std::io::Result<(bool, String)> {
    let o = Command::new(bin).arg("-C").arg(repo).args(args).output()?;
    Ok((o.status.success(), format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)).trim().to_string()))
}

/// The top of the git repository a directory is in; none when it is in none, which makes it a plain directory.
///
/// A repository must not be taken for a plain directory: the agent would then work on the repository's own files,
/// with no branch of its own. So when git cannot be run, or does not accept a directory that is in a repository
/// by the look of it (a `.git` in it or above it), that is an error, with git's words.
fn toplevel(dir: &str) -> Result<Option<String>> {
    let (ok, said) = git_ran("git", dir, &["rev-parse", "--show-toplevel"]).map_err(|e| anyhow!("git could not be run ({e}), so {dir} cannot be told from a plain directory"))?;
    let above = || fs::canonicalize(dir).map(|d| d.ancestors().any(|a| a.join(".git").exists())).unwrap_or(false);
    match ok {
        true => Ok(Some(said)),
        false if above() => Err(anyhow!("{dir} is in a git repository that git does not accept: {}", tail_lines(&said, 3, 300))),
        false => Ok(None),
    }
}

/// Why a directory is not a worktree to work in, if it is not: git has not finished making it.
///
/// `git worktree add` keeps a lock on the worktree it is making (a file `locked` beside the worktree's
/// administrative files) from before the first file is put there until the last one is in place. A git that is
/// killed in between leaves the lock, and the worktree half-made. A worktree that someone has locked by hand has
/// the same file, and is not worked in either: the reason says where the lock is.
pub fn unfinished(wt: &str) -> Option<String> {
    let names = fs::read_to_string(format!("{wt}/.git")).unwrap_or_default();
    let Some(admin) = names.trim().strip_prefix("gitdir: ").map(|a| std::path::Path::new(wt).join(a)) else {
        return Some(format!("{wt} is not a worktree that git has made: there is no `.git` in it that names one"));
    };
    admin.join("locked").exists().then(|| format!("git has not finished making the worktree {wt}, or was stopped while it did: {} is there", admin.join("locked").display()))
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

/// Why the task's worktree, if there is one already, is not one to work in yet (see `unfinished`); with what to do
/// about it if no git is at work on it any more.
pub fn worktree_unfinished(s: &Store, t: &Task) -> Option<String> {
    let (top, wt) = worktree(s, t).ok().flatten().filter(|(_, wt)| std::path::Path::new(wt).is_dir())?;
    unfinished(&wt).map(|why| with_what_to_do(&why, &top, &wt))
}

fn with_what_to_do(why: &str, top: &str, wt: &str) -> String {
    format!("{why}. If no git is at work on it any more: git -C {top} worktree remove --force --force {wt}")
}

/// a worktree of the task's repo on a branch named after its label (`kfk/T12`, `kfk/T12.1`), kept across attempts;
/// or a plain directory: the task's own, where it names no repository, or the directory it names, where that is
/// not a git repository
pub fn workdir(s: &Store, t: &Task) -> Result<String> {
    match worktree(s, t)? {
        Some((top, wt)) => {
            let br = format!("kfk/{}", t.slug());
            if let Some(why) = std::path::Path::new(&wt).is_dir().then(|| unfinished(&wt)).flatten() {
                return Err(anyhow!("{}", with_what_to_do(&why, &top, &wt)));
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
