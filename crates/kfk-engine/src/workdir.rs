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
    let mut c = Command::new(bin);
    GIT_ELSEWHERE.iter().for_each(|k| { c.env_remove(k); });
    let o = c.arg("-C").arg(repo).args(args).output()?;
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

/// the git directory that all worktrees of a repository share, by the repository's top
pub fn common_dir(top: &str) -> Result<PathBuf> {
    let (ok, common, said) = git_ran("git", top, &["rev-parse", "--git-common-dir"]).unwrap_or((false, String::new(), "it could not be run".into()));
    ok.then_some(Path::new(top).join(common)).ok_or_else(|| anyhow!("git could not say where the repository of {top} is: {said}"))
}

/// The name of a task's worktree and of its branch, by which worktree of its own the task is on: `T12`, then `T12-2`.
pub fn tree_name(t: &Task, tree: i64) -> String {
    if tree == 0 { t.slug() } else { format!("{}-{}", t.slug(), tree + 1) }
}

/// where a task's worktree is or will be, if it gets one
pub fn worktree_of(s: &Store, t: &Task) -> String {
    format!("{}/wt/{}", s.kh, tree_name(t, t.tree))
}

/// the places of all the worktrees a task has had, the one it is on first
fn trees<'a>(s: &'a Store, t: &'a Task) -> impl Iterator<Item = String> + 'a {
    (0..=t.tree).rev().map(|n| format!("{}/wt/{}", s.kh, tree_name(t, n)))
}

/// the branch of a task's worktree
pub fn branch_of(t: &Task, tree: i64) -> String {
    format!("kfk/{}", tree_name(t, tree))
}

/// whether a repository has a branch of that name
pub fn has_branch(repo: &str, branch: &str) -> bool {
    git(repo, &["rev-parse", "--verify", "--quiet", &format!("refs/heads/{branch}")]).0
}

/// Where the branch of a task's worktree begins: the first, at the task's base; another one, where the branch is that
/// an attempt of the task worked on last. (By what is on record of the attempts, not by a name that happens to be
/// there: another data home's tasks have the same names.)
pub fn begins_at(s: &Store, t: &Task, repo: &str, tree: i64) -> Result<String> {
    let runs = s.runs_of(t.id)?;
    let of = |wd: &str| (0..tree).find(|n| wd.ends_with(&format!("/wt/{}", tree_name(t, *n))));
    let before = runs.iter().rev().find_map(|r| of(&r.wd)).map(|n| branch_of(t, n)).filter(|b| has_branch(repo, b));
    Ok(before.unwrap_or(if t.base.is_empty() { "HEAD".to_string() } else { t.base.clone() }))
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
    let top = toplevel(&t.repo)?;
    if let Some(wt) = trees(s, t).find(|wt| top.is_none() && admin_of(wt).is_some()) {
        return Err(anyhow!("{} is not a git repository now, and the task has a worktree that was made from one: {wt}. Is the volume of the repository there?", t.repo));
    }
    Ok(top)
}

/// A worktree of the task's repo on a branch of its own name (`kfk/T12`, `kfk/T12.1`, `kfk/T12-2`), kept across
/// attempts; or a plain directory: the task's own, where it names no repository, or the directory it names, where
/// that is not a git repository.
pub fn workdir(s: &Store, t: &Task) -> Result<String> {
    let Some(top) = repository(s, t)? else {
        let d = if t.repo.is_empty() { format!("{}/work/{}", s.kh, t.slug()) } else { t.repo.clone() };
        fs::create_dir_all(&d)?;
        return Ok(d);
    };
    let wt = worktree_of(s, t);
    // (more than once: several that are made at once in one repository can fail over one another's first moment in
    // git. One that failed and is there all the same is whole, or it is not: over a hook of the repository's it fails
    // once everything is in place, and another runner's git may be making it.)
    let mut again = [200, 400, 800, 1600].into_iter();
    while !Path::new(&wt).is_dir() {
        let (ok, said) = add(s, t, &top, &wt)?;
        if ok || Path::new(&wt).is_dir() {
            break;
        }
        let Some(ms) = again.next() else { return Err(anyhow!("git worktree add failed: {}. {}", why(&said), another(t))) };
        std::thread::sleep(Duration::from_millis(ms));
    }
    whole(t, &wt, &common_dir(&top)?).map(|_| wt)
}

/// make the task's worktree: (git did, what it said)
fn add(s: &Store, t: &Task, top: &str, wt: &str) -> Result<(bool, String)> {
    let br = branch_of(t, t.tree);
    fs::create_dir_all(format!("{}/wt", s.kh))?;
    if has_branch(top, &br) {
        return Ok(git(top, &["worktree", "add", wt, &br]));
    }
    // (with no upstream: a branch that follows its base would be pushed there, and several that are made at once would
    // contend for the repository's configuration)
    Ok(git(top, &["worktree", "add", "--no-track", "-b", &br, wt, &begins_at(s, t, top, t.tree)?]))
}

/// what git said was wrong, without what it advises: that is about its own records, and can cost other worktrees
fn why(said: &str) -> String {
    let wrong: Vec<&str> = said.lines().filter(|l| l.starts_with("fatal:") || l.starts_with("error:")).collect();
    tail_lines(&if wrong.is_empty() { said.to_string() } else { wrong.join("\n") }, 3, 300)
}
