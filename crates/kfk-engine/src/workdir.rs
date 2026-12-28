//! where an agent works: a git worktree per task, or a plain directory
use crate::left::known_by;
use crate::prelude::*;
use kfk_store::Start;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

pub fn git(repo: &str, args: &[&str]) -> (bool, String) {
    git_with("git", repo, args)
}

/// (succeeded, what it printed) of `<bin> -C <repo> <args>`; one that could not be run did not succeed
pub fn git_with(bin: &str, repo: &str, args: &[&str]) -> (bool, String) {
    git_ran(bin, repo, args).map(|(code, out, err)| (code == Some(0), format!("{out}\n{err}").trim().to_string())).unwrap_or_else(|e| (false, e.to_string()))
}

/// The same, telling a git that could not be run from one that ran and failed, and what it printed from what it
/// had to say beside it.
pub fn git_ran(bin: &str, repo: &str, args: &[&str]) -> std::io::Result<(Option<i32>, String, String)> {
    let o = command(bin, repo, args).output()?;
    Ok((o.status.code(), String::from_utf8_lossy(&o.stdout).trim().to_string(), String::from_utf8_lossy(&o.stderr).trim().to_string()))
}

/// The same, asked in the git directory that a repository's worktrees share, of a git that is asked on its standard
/// input and has to write objects to answer: they go into the directory `aside`, and not into the repository.
pub fn git_aside(aside: &str, repo: &str, args: &[&str], input: &str) -> std::io::Result<(Option<i32>, String, String)> {
    // (from a file: a git that answers while it is still being asked would wait for a pipe to be read)
    let ask = format!("{aside}/ask");
    fs::write(&ask, input)?;
    let objects = format!("\"{}/objects\"", repo.replace('\\', "\\\\").replace('"', "\\\""));
    let mut c = command("git", repo, args);
    let o = c.stdin(File::open(&ask)?).env("GIT_OBJECT_DIRECTORY", aside).env("GIT_ALTERNATE_OBJECT_DIRECTORIES", objects).output()?;
    Ok((o.status.code(), String::from_utf8_lossy(&o.stdout).trim().to_string(), String::from_utf8_lossy(&o.stderr).trim().to_string()))
}

/// what git answers, where it succeeds and has an answer (and not what it has to say beside it)
pub fn git_says(repo: &str, args: &[&str]) -> Option<String> {
    git_ran("git", repo, args).ok().filter(|(code, out, _)| *code == Some(0) && !out.is_empty()).map(|(_, out, _)| out)
}

/// Git, about the repository that is named: whatever the caller's environment says of another (a kfk that was started
/// from inside a git hook has `GIT_DIR` set) is not handed on. In git's own words, not a translation of them: some are
/// looked at here.
fn command(bin: &str, repo: &str, args: &[&str]) -> Command {
    let mut c = Command::new(bin);
    GIT_ELSEWHERE.iter().for_each(|k| { c.env_remove(k); });
    c.env("LANGUAGE", "en").arg("-C").arg(repo).args(args);
    c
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
    let (code, top, said) = ask("--show-toplevel")?;
    let here = fs::canonicalize(dir).unwrap_or(PathBuf::from(dir));
    // (whether something is there by that name: a link to a git directory on a volume that is away is)
    let there = |p: PathBuf| fs::symlink_metadata(&p).is_ok().then_some(p);
    if code == Some(0) {
        let outer = fs::canonicalize(&top).unwrap_or_default();
        let nearer = here.ancestors().take_while(|a| here.starts_with(&outer) && *a != outer).find_map(|a| there(a.join(".git")));
        return nearer.map_or(Ok(Some(top)), |g| Err(anyhow!("{dir} is in a git repository by {}, which git passes over for the one around it: is it whole?", g.display())));
    }
    let said = why(&said);
    if ask("--git-dir")?.0 == Some(0) {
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
    let (code, common, said) = git_ran("git", top, &["rev-parse", "--git-common-dir"])?;
    (code == Some(0)).then_some(Path::new(top).join(common)).ok_or(anyhow!("git could not say where the repository of {top} is: {}", why(&said)))
}

/// whether a repository has a branch of that name; an error where git could not be asked
pub fn has_branch(repo: &str, branch: &str) -> Result<bool> {
    let (code, _, said) = git_ran("git", repo, &["rev-parse", "--verify", "--quiet", &format!("refs/heads/{branch}")])?;
    [Some(0), Some(1)].contains(&code).then_some(code == Some(0)).ok_or(anyhow!("git could not say whether {repo} has a branch {branch}: {}", why(&said)))
}

/// The name of a task's worktree, by which worktree of its own the task is on: `T12`, then `T12-2`.
pub fn tree_name(t: &Task, tree: i64) -> String {
    if tree == 0 { t.slug() } else { format!("{}-{}", t.slug(), tree + 1) }
}

/// the branch of that worktree
pub fn branch_of(t: &Task, tree: i64) -> String {
    format!("kfk/{}", tree_name(t, tree))
}

/// where that worktree is or will be
pub fn tree_at(s: &Store, t: &Task, tree: i64) -> String {
    format!("{}/wt/{}", s.kh, tree_name(t, tree))
}

/// where a task's worktree is or will be, if it gets one: the one it is on
pub fn worktree_of(s: &Store, t: &Task) -> String {
    tree_at(s, t, t.tree)
}

/// What an attempt's work is on: the branch, or the commit where there is none, that the worktree it worked in is on
/// now, followed by a comma. Nothing where it worked in no worktree of the task's.
pub fn work_is_on(s: &Store, t: &Task, wd: &str) -> String {
    if !(0..=t.tree).any(|n| tree_at(s, t, n) == wd) {
        return String::new();
    }
    let branch = git_says(wd, &["branch", "--show-current"]).map(|b| format!("branch {b}, "));
    branch.or(git_says(wd, &["rev-parse", "--short", "HEAD"]).map(|c| format!("commit {c}, "))).unwrap_or_default()
}

/// The top of the task's repository; none where the task names none, or a plain directory.
///
/// A directory that is plain now is not worked in when the task has a worktree whose repository has gone: it was moved,
/// its volume is away, and the agent would work beside what earlier attempts did. (Where that repository is still
/// there, the task was corrected to the plain directory.)
pub fn repository(s: &Store, t: &Task) -> Result<Option<String>> {
    if t.repo.is_empty() {
        return Ok(None);
    }
    if !Path::new(&t.repo).is_dir() {
        return Err(anyhow!("the task's repository is not there: {}", t.repo));
    }
    let top = toplevel(&t.repo)?;
    // (its administrative files are in <repository>/worktrees/<name>)
    let orphan = |wt: &String| top.is_none() && admin_of(wt).is_some_and(|a| !a.ancestors().nth(2).is_some_and(|r| r.exists()));
    if let Some(wt) = (0..=t.tree).rev().map(|n| tree_at(s, t, n)).find(orphan) {
        return Err(anyhow!("{} is not a git repository now, and the task has a worktree whose repository has gone: {wt}. Is its volume there?", t.repo));
    }
    Ok(top)
}

/// how long a worktree is tried to be made: several that are made at once in one repository can fail over one another
const TRIES: Duration = Duration::from_secs(10);

/// A worktree of the task's repo on a branch of its own name (`kfk/T12`, `kfk/T12.1`, `kfk/T12-2`), kept across
/// attempts; or a plain directory: the task's own, where it names no repository, or the directory it names, where
/// that is not a git repository.
pub fn workdir(s: &Store, t: &Task) -> Result<String> {
    workdir_while(s, t, &|| true)
}

/// the same, while it is wanted: a worktree that cannot be made is not tried again for an attempt that was stopped
pub fn workdir_while(s: &Store, t: &Task, wanted: &dyn Fn() -> bool) -> Result<String> {
    let Some(top) = repository(s, t)? else {
        let d = if t.repo.is_empty() { format!("{}/work/{}", s.kh, t.slug()) } else { t.repo.clone() };
        fs::create_dir_all(&d)?;
        return Ok(d);
    };
    let wt = worktree_of(s, t);
    // (One that failed and is there all the same is whole, or it is not: over a hook of the repository's it fails once
    // everything is in place, and another runner's git may be making it.)
    let (began, mut said) = (Instant::now(), String::new());
    for wait in [0, 200, 400, 800, 1600] {
        std::thread::sleep(Duration::from_millis(wait));
        if Path::new(&wt).is_dir() || !wanted() || began.elapsed() > TRIES {
            break;
        }
        said = match add(s, t, &top, &wt) { Ok(said) => said, Err(e) => e.to_string() };
        if Path::new(&wt).is_dir() {
            break;
        }
    }
    if !Path::new(&wt).is_dir() {
        return Err(anyhow!("git worktree add failed: {}{}", why(&said), advice(t, &wt, &top)));
    }
    whole(t, &wt, &common_dir(&top)?).map(|_| wt)
}

/// Make the task's worktree; returns what git said. The branch has no upstream: one that follows its base would be
/// pushed there, and several that are made at once would contend for the repository's configuration.
///
/// Git writes into a file, not into a pipe: a pipe breaks when the runner that reads it dies, and a git whose pipe
/// breaks takes apart what it has made; and what a hook leaves in the background would hold a pipe open.
fn add(s: &Store, t: &Task, top: &str, wt: &str) -> Result<String> {
    let (br, log) = (branch_of(t, t.tree), format!("{}/log/{}.worktree.log", s.kh, tree_name(t, t.tree)));
    fs::create_dir_all(format!("{}/wt", s.kh))?;
    fs::create_dir_all(format!("{}/log", s.kh))?;
    let begin = if has_branch(top, &br)? { None } else { Some(begins_at(s, t, top)?.0) };
    // (a name that is no branch here is not handed to git: it would take a remote's of that name)
    // (the commit and not the name: that can be at another one by the time git asks)
    let sha = begin.as_ref().and_then(|b| commit_at(top, b));
    let how: &[&str] = match &begin { None => &[wt, &br], Some(begin) => &["--no-track", "-b", &br, wt, sha.as_ref().unwrap_or(begin)] };
    let out = File::create(&log)?;
    command("git", top, &[&["worktree", "add"], how].concat()).stdin(Stdio::null()).stdout(out.try_clone()?).stderr(out).status()?;
    if let Some(sha) = sha {
        note_start(s, t, top, &br, sha)?;
    }
    Ok(String::from_utf8_lossy(&fs::read(&log)?).into_owned())
}

fn commit_at(top: &str, rev: &str) -> Option<String> {
    git_says(top, &["rev-parse", "--verify", "--quiet", &format!("{rev}^{{commit}}")])
}

/// Put on record at which commit a branch of the task's was made. Only where it is at that: another git may have made
/// it in the meantime, and then nobody knows.
pub fn note_start(s: &Store, t: &Task, top: &str, branch: &str, sha: String) -> Result<()> {
    if commit_at(top, &format!("refs/heads/{branch}")).is_some_and(|at| at == sha) {
        s.start_put(&Start { task: t.id, repo: known_by(top)?, branch: branch.into(), sha, at: now() })?;
    }
    Ok(())
}

/// where a task's branch begins
pub fn base(t: &Task) -> &str {
    if t.base.is_empty() { "HEAD" } else { &t.base }
}

/// what git said was wrong, without what it advises: that is about its own records and settings, and can cost other
/// worktrees
pub fn why(said: &str) -> String {
    let wrong: Vec<&str> = said.split(['\n', '\r']).filter(|l| l.starts_with("fatal:") || l.starts_with("error:")).collect();
    tail_lines(&if wrong.is_empty() { said.trim().to_string() } else { wrong.join("\n") }, 3, 300)
}

/// What can be done where git did not make the task's worktree, told by what is there: give it another, where its place
/// or its branch is taken; or another base. Nothing where neither would help.
fn advice(t: &Task, wt: &str, top: &str) -> String {
    let there = |rev: &str| git_says(top, &["rev-parse", "--verify", "--quiet", rev]).is_some();
    if taken(t, wt, top).unwrap_or(false) {
        return format!(". {}", another(t));
    }
    if there(&format!("{}^{{commit}}", base(t))) || there(&format!("refs/heads/{}", branch_of(t, t.tree))) {
        return String::new();
    }
    match git_says(top, &["for-each-ref", "--count=1"]) {
        Some(_) => format!(". Its base, {}, is not there: kfk task set {1} base=<a branch or a commit>; then kfk task reopen {1}", base(t), t.label),
        None => format!(". There is no commit in {top} yet"),
    }
}
