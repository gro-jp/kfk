//! where an agent works: a git worktree per task, or a plain directory
use crate::prelude::*;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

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
/// with no branch of its own. Nor one repository for another around it. So these are errors, with git's words:
/// git cannot be run; git knows a repository here that has no work tree (a bare one, the inside of a `.git`); git
/// does not accept, or passes over, what is a repository by the look of it (a `.git` in the directory or above
/// it, or the layout of a bare repository). Above it: as far up as git itself looks.
pub fn toplevel(dir: &str) -> Result<Option<String>> {
    let ask = |what: &str| git_ran("git", dir, &["rev-parse", what]).map_err(|e| anyhow!("git could not be run ({e}), so {dir} cannot be told from a plain directory"));
    let (ok, top, said) = ask("--show-toplevel")?;
    let here = fs::canonicalize(dir).unwrap_or(PathBuf::from(dir));
    // (whether something is there by that name: a link to a git directory on a volume that is away is)
    let there = |p: PathBuf| fs::symlink_metadata(&p).is_ok().then_some(p);
    if ok {
        let outer = fs::canonicalize(&top).unwrap_or_default();
        let nearer = here.ancestors().take_while(|a| here.starts_with(&outer) && *a != outer).find_map(|a| there(a.join(".git")));
        return nearer.map_or(Ok(Some(top)), |g| Err(anyhow!("{dir} is in a git repository by {}, which git passes over for the one around it: is it whole?", g.display())));
    }
    // (the start of what git said is kept: its first line is the reason)
    let said: String = said.chars().take(600).collect();
    if ask("--git-dir")?.0 {
        return Err(anyhow!("{dir} is in a git repository that has no work tree (a bare one, or the inside of a `.git`): {said}"));
    }
    let ceilings: Vec<PathBuf> = std::env::var("GIT_CEILING_DIRECTORIES").unwrap_or_default().split(':').filter_map(|c| fs::canonicalize(c).ok()).collect();
    let device = |p: &Path| fs::metadata(p).map(|m| m.dev()).ok();
    let id = |p: &Path| fs::read_to_string(p).map(|h| h.starts_with("ref: ") || (h.trim().len() >= 40 && h.trim().chars().all(|c| c.is_ascii_hexdigit()))).unwrap_or(false);
    let bare = |d: &Path| (id(&d.join("HEAD")) && d.join("objects").is_dir() && d.join("refs").is_dir()).then(|| d.to_path_buf());
    let found = here.ancestors().take_while(|a| *a == here || (!ceilings.iter().any(|c| c == a) && device(a) == device(&here))).find_map(|a| there(a.join(".git")).or_else(|| bare(a)));
    match found {
        Some(found) => Err(anyhow!("{dir} is in a git repository by {}, and git does not accept it: {said}", found.display())),
        None => Ok(None),
    }
}

/// The git directory that all worktrees of a repository share, by the repository's top.
pub fn common_dir(top: &str) -> Option<PathBuf> {
    let (ok, common, _) = git_ran("git", top, &["rev-parse", "--git-common-dir"]).ok()?;
    fs::canonicalize(Path::new(top).join(common)).ok().filter(|_| ok)
}

/// where a task's worktree is or will be, if it gets one
pub fn worktree_of(s: &Store, t: &Task) -> String {
    format!("{}/wt/{}", s.kh, t.slug())
}

/// The top of the task's repository; none where the task names none, or a plain directory.
///
/// A directory that is plain now is not worked in when the task has a worktree already, which was made from a
/// repository: the repository has gone from there (it was moved, its volume is away), and the agent would work
/// beside what earlier attempts did.
pub fn repository(s: &Store, t: &Task) -> Result<Option<String>> {
    if t.repo.is_empty() {
        return Ok(None);
    }
    if !Path::new(&t.repo).is_dir() {
        return Err(anyhow!("the task's repository is not there: {}", t.repo));
    }
    let (top, wt) = (toplevel(&t.repo)?, worktree_of(s, t));
    if top.is_none() && admin_of(&wt).is_some() {
        return Err(anyhow!("{} is not a git repository now, and the task has a worktree that was made from one: {wt}. If the task is to work in the plain directory: kfk task clear-worktree {} --anyway", t.repo, t.label));
    }
    Ok(top)
}

/// a worktree of the task's repo on a branch named after its label (`kfk/T12`, `kfk/T12.1`), kept across attempts;
/// or a plain directory: the task's own, where it names no repository, or the directory it names, where that is
/// not a git repository
pub fn workdir(s: &Store, t: &Task) -> Result<String> {
    let Some(top) = repository(s, t)? else {
        let d = if t.repo.is_empty() { format!("{}/work/{}", s.kh, t.slug()) } else { t.repo.clone() };
        fs::create_dir_all(&d)?;
        return Ok(d);
    };
    let (wt, br) = (worktree_of(s, t), format!("kfk/{}", t.slug()));
    let found = || Path::new(&wt).is_dir().then(|| state(&wt, common_dir(&top).as_deref()));
    if let Some(u) = found().and_then(|st| st.unfinished(t, &top, &wt)) {
        return Err(anyhow!("{}. {}", u.why, u.what_to_do));
    }
    if !Path::new(&wt).is_dir() {
        fs::create_dir_all(format!("{}/wt", s.kh))?;
        // one form or the other: what git says is then about what was asked of it
        let there = git(&top, &["rev-parse", "--verify", "--quiet", &format!("refs/heads/{br}")]).0;
        let base = if t.base.is_empty() { "HEAD" } else { &t.base };
        let (ok, said) = if there { git(&top, &["worktree", "add", &wt, &br]) } else { git(&top, &["worktree", "add", "-b", &br, &wt, base]) };
        // (a hook of the repository's that fails once everything is in place makes git's status a failure)
        if !ok && found() != Some(State::Whole) {
            return Err(anyhow!("git worktree add failed: {}", tail_lines(&said, 3, 300)));
        }
    }
    Ok(wt)
}
