//! The worktrees of closed tasks are removed: what `kfk tidy` does, and diwan once a day where the setting `tidy`
//! is on. A worktree stays for as long as its task is open, and for some days after the task was closed. Then git
//! is asked to remove it, and git refuses one that holds what was not committed. The task's branch stays: nothing
//! that was committed goes, and a task that is opened again gets its worktree back from its branch.
use crate::prelude::*;
use std::collections::HashMap;
use std::path::Path;

/// one directory under `<data home>/wt`, by what the store says of it
#[derive(Debug, Clone, PartialEq)]
pub struct Tree {
    /// its name there: `T12`, `T12-2`
    pub name: String,
    /// the task it is a worktree of, where it is one
    pub task: Option<i64>,
    /// why it stays; none where it is due to be removed
    pub stays: Option<String>,
}

fn closed(status: &str) -> bool {
    status == "done" || status == "cancelled"
}

/// in words: `3 days`, `1 day`, `0.5 days`
pub fn in_days(n: f64) -> String {
    format!("{n} day{}", if n == 1.0 { "" } else { "s" })
}

/// Why the worktrees of a task stay at `t`; none where they are due: the task was closed (done, or cancelled)
/// `after_days` ago or longer, no attempt of it is on record as running, and no review that is open reads it.
pub fn stays(s: &Store, k: &Task, t: f64, after_days: f64) -> Result<Option<String>> {
    Ok(if !closed(&k.status) {
        Some(format!("its task is {}", k.status))
    } else if s.running()?.iter().any(|r| r.task == k.id) {
        Some("an attempt of its task is on record as running".to_string())
    } else if s.reviews_of(k.id)?.iter().any(|r| !closed(&r.status)) {
        Some("a review of its task is open".to_string())
    } else if t - k.updated < after_days * 86400.0 {
        Some(format!("its task was closed less than {} ago", in_days(after_days)))
    } else {
        None
    })
}

/// Every directory under `<data home>/wt` at `t`, by name. (What is there by another name than the worktree of a
/// task or sub task has, or is no directory, is nobody's to remove here: kfk makes a worktree for those two kinds
/// of ticket only.) Git is not asked: `remove` asks it.
pub fn trees(s: &Store, t: f64, after_days: f64) -> Result<Vec<Tree>> {
    let there = |d: fs::ReadDir| d.filter_map(|e| e.ok()).filter(|e| e.file_type().is_ok_and(|f| f.is_dir())).filter_map(|e| e.file_name().into_string().ok()).collect::<Vec<String>>();
    let mut names = fs::read_dir(format!("{}/wt", s.kh)).map(there).unwrap_or_default();
    names.sort();
    let tasks = s.all_tasks()?;
    let runs = |k: &&Task| matches!(k.kind.as_str(), "task" | "sub");
    let whose: HashMap<String, &Task> = tasks.iter().filter(runs).flat_map(|k| (0..=k.tree).map(move |i| (tree_name(k, i), k))).collect();
    let tree = |name: String| match whose.get(&name) {
        Some(k) => Ok(Tree { stays: stays(s, k, t, after_days)?, task: Some(k.id), name }),
        None => Ok(Tree { name, task: None, stays: Some("it is not the worktree of a task".to_string()) }),
    };
    names.into_iter().map(tree).collect()
}

/// What became of a worktree that was due: none where it is gone, else why it stays.
///
/// Git removes it (`git worktree remove`, never forced), and refuses one with changes to what it tracks, with
/// files that it neither knows nor ignores, with submodules, or that is locked. What git ignores there goes with
/// the worktree: what was installed and built. Git would also remove a worktree whose HEAD is on no branch. That
/// loses nothing where the commit it is at is on a branch or under a tag all the same (a task that looked at
/// another one's work). Where it is on none, what was committed there would be lost: that one stays, and so does
/// one that is not whole.
pub fn remove(s: &Store, name: &str) -> Option<String> {
    let wt = format!("{}/wt/{name}", s.kh);
    if let Some(NotWhole(why)) = not_whole(&wt) {
        return Some(why);
    }
    let Some(repo) = git_says(&wt, &["rev-parse", "--path-format=absolute", "--git-common-dir"]) else {
        return Some("git could not say which repository it is of".to_string());
    };
    let held = ["for-each-ref", "--contains", "HEAD", "--count=1", "--format=%(refname)", "refs/heads", "refs/remotes", "refs/tags"];
    if git_says(&wt, &["symbolic-ref", "-q", "HEAD"]).is_none() && git_says(&wt, &held).is_none() {
        return Some("its HEAD is on no branch, and neither is the commit it is at: what was committed there would be lost".to_string());
    }
    let (ok, said) = git(&repo, &["worktree", "remove", &wt]);
    if ok && !Path::new(&wt).exists() {
        return None;
    }
    // (git's own words name the way to force it, which is not kfk's to advise)
    Some(if said.contains("modified or untracked files") { "it holds changes or files that were not committed".to_string() } else { format!("git did not remove it: {}", why(&said)) })
}

/// what a tidy did
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Tidied {
    /// the worktrees that are gone
    pub removed: Vec<String>,
    /// what was due and stays, each with why
    pub refused: Vec<(String, String)>,
    /// what was not due: why, and how many
    pub kept: Vec<(String, usize)>,
}

impl Tidied {
    /// in a line
    pub fn summary(&self) -> String {
        let stay = self.refused.len() + self.kept.iter().map(|k| k.1).sum::<usize>();
        let refused = if self.refused.is_empty() { String::new() } else { format!(", {} of them due and not removed: they hold what was not committed, or git would not", self.refused.len()) };
        format!("removed {} worktree(s) of closed tasks; {stay} stay{refused}", self.removed.len())
    }
}

/// the file that names the tidy at work on a data home: its process, and when that process started
fn mark(kh: &str) -> String {
    format!("{kh}/tidy.pid")
}

/// the process of the tidy that is at work on a data home, if one is
pub fn tidy_at_work(kh: &str) -> Option<i64> {
    let said = fs::read_to_string(mark(kh)).ok()?;
    let mut words = said.split_whitespace().map(|w| w.parse::<i64>().ok());
    let (pid, born) = (words.next()??, words.next().flatten());
    kfk_util::alive_as(pid, born).then_some(pid)
}

/// Remove the worktrees that are due at `t` (`trees`), one after the other; `said` is told how it goes. One tidy
/// at a time works on a data home: a second one says so and leaves.
pub fn tidy(s: &Store, t: f64, after_days: f64, said: &mut dyn FnMut(String)) -> Result<Tidied> {
    if let Some(pid) = tidy_at_work(&s.kh) {
        return Err(anyhow!("a tidy is at work on this data home already (pid {pid}; its log is {}/log/tidy.log)", s.kh));
    }
    let me = std::process::id() as i64;
    fs::write(mark(&s.kh), format!("{me} {}", kfk_util::started(me).map(|at| at.to_string()).unwrap_or_default()))?;
    let done = sweep(s, t, after_days, said);
    let _ = fs::remove_file(mark(&s.kh));
    done
}

/// (Each task is looked at again a moment before its worktree goes: a tidy of thousands takes hours, and a task
/// may have been opened again meanwhile.)
fn sweep(s: &Store, t: f64, after_days: f64, said: &mut dyn FnMut(String)) -> Result<Tidied> {
    let (all, mut out) = (trees(s, t, after_days)?, Tidied::default());
    let due = all.iter().filter(|x| x.stays.is_none()).count();
    s.event(None, "tidy", &format!("began: {due} of {} worktrees are due", all.len()));
    said(format!("{due} of {} worktrees under {}/wt are due: their tasks were closed {} ago or longer", all.len(), s.kh, in_days(after_days)));
    for tree in all {
        let stays_now = match (tree.stays, tree.task) {
            (None, Some(id)) => stays(s, &s.task(id)?, t, after_days)?,
            (why, _) => why,
        };
        if let Some(why) = stays_now {
            match out.kept.iter_mut().find(|k| k.0 == why) {
                Some(k) => k.1 += 1,
                None => out.kept.push((why, 1)),
            }
            continue;
        }
        // (each one is said: what a tidy removed is on record in its log, by name)
        match remove(s, &tree.name) {
            Some(why) => {
                said(format!("{} stays: {why}", tree.name));
                out.refused.push((tree.name, why));
            }
            None => {
                said(format!("{} removed", tree.name));
                out.removed.push(tree.name);
            }
        }
    }
    s.event(None, "tidy", &out.summary());
    Ok(out)
}

/// Whether it is time for the day's tidy at `t`: the setting `tidy` is on, no tidy began within the last 24 hours,
/// and none is at work.
pub fn tidy_due(s: &Store, t: f64) -> Result<bool> {
    Ok(s.cfg("tidy") == "on" && tidy_at_work(&s.kh).is_none() && s.events(None, &["tidy"], 1)?.last().is_none_or(|last| t - last.0 >= 86400.0))
}
