//! a repository, and the questions to git about commits that are to land
use crate::history::{History, Key};
use anyhow::{anyhow, Result};
use kfk_engine::{git_ran, git_says, why};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::Path;

/// A repository, by the git directory that its worktrees share, with what is asked of it once.
pub struct Git {
    pub repo: String,
    pub(crate) aside: String,
    /// its branches, and the commit each is at
    pub heads: HashMap<String, String>,
    /// what the branches of `origin` are at, as they were fetched last
    pub remotes: Vec<String>,
    /// of the commits that were asked for when it was opened, those that it does not have any more
    pub gone: HashSet<String>,
    /// all of these commits
    pub(crate) refs: Vec<String>,
    /// by the base they are read against
    pub(crate) histories: RefCell<HashMap<String, History>>,
    /// on which branches a commit was made, and when: as the logs of the branches have it
    pub made: HashMap<Key, Vec<(String, f64)>>,
    /// `owner/name` of the repository work is sent to; none where there is none
    pub origin: Option<String>,
    /// what `base` said, by what it was asked for
    bases: RefCell<HashMap<String, Option<String>>>,
    hooks: RefCell<HashMap<String, bool>>,
}

/// kfk asks `git merge-tree --stdin`, which came with 2.39.
pub fn git_is_enough(version: &str) -> Result<()> {
    let mut n = version.split(' ').nth(2).unwrap_or("").split('.').map(|n| n.parse::<u32>().unwrap_or(0));
    let is = (n.next().unwrap_or(0), n.next().unwrap_or(0));
    (is >= (2, 39)).then_some(()).ok_or(anyhow!("kfk land needs git 2.39 or later, and this is {}", version.trim_start_matches("git version ")))
}

impl Git {
    /// with some commits that are asked for, whether a branch has them or not
    pub fn open(repo: &str, aside: &str, commits: &[&str]) -> Result<Git> {
        if !Path::new(repo).is_dir() {
            return Err(anyhow!("the repository is not there: {repo}"));
        }
        let origin = git_says(repo, &["remote", "get-url", "origin"]).map(|url| slug(&url));
        let mut g = Git {
            repo: repo.into(), aside: aside.into(), heads: HashMap::new(), remotes: vec![], gone: HashSet::new(), refs: vec![], histories: Default::default(), made: HashMap::new(), origin,
            bases: Default::default(), hooks: Default::default(),
        };
        for l in g.lines(&["for-each-ref", "--format=%(objectname) %(refname)", "refs/heads/", "refs/remotes/origin/"])? {
            match l.split_once(" refs/heads/") {
                Some((sha, name)) => { g.heads.insert(name.into(), sha.into()); }
                None => g.remotes.extend(l.split(' ').next().map(String::from)),
            }
        }
        let known: HashSet<&str> = g.heads.values().chain(&g.remotes).map(String::as_str).collect();
        let others: Vec<&str> = commits.iter().copied().filter(|c| !known.contains(c)).collect();
        let there = g.asked(&["cat-file", "--batch-check"], &others.iter().map(|c| format!("{c}\n")).collect::<String>())?;
        let there: HashSet<&str> = there.lines().filter_map(|l| l.split_once(" commit ")).map(|(sha, _)| sha).collect();
        let (there, gone): (Vec<&str>, Vec<&str>) = others.iter().partition(|c| there.contains(*c));
        let refs = known.into_iter().chain(there).map(String::from).collect();
        g.gone = gone.into_iter().map(String::from).collect();
        g.refs = refs;
        g.read_logs()?;
        Ok(g)
    }

    /// The commits that were made on a branch, and not only came to be on it: by a merge, a rebase, a reset or a
    /// cherry-pick, or because the branch began there.
    fn read_logs(&mut self) -> Result<()> {
        // (what each branch was at, and whether that was made on it)
        let mut last: HashMap<String, (String, bool)> = HashMap::new();
        for line in self.lines(&["reflog", "show", "--all", "--date=unix", "--format=%gD%x1f%at %ae %s%x1f%gs"])?.iter().rev() {
            let mut parts = line.splitn(3, '\x1f');
            let (at, key, how) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""), parts.next().unwrap_or(""));
            let Some((branch, when)) = at.strip_prefix("refs/heads/").and_then(|b| b.strip_suffix('}')).and_then(|b| b.rsplit_once("@{")) else { continue };
            let was = last.get(branch).is_some_and(|w| w.1);
            let made = match how.split(':').next().unwrap_or("") {
                "commit" | "commit (initial)" | "commit (merge)" | "revert" | "am" => true,
                // (one that was made elsewhere stays what it was when it is amended)
                "commit (amend)" => was,
                _ => false,
            };
            if made {
                self.made.entry(key.to_string()).or_default().push((branch.to_string(), when.parse().unwrap_or(0.0)));
            }
            // (another name for the branch, or a rebase, changes nothing about the commit it is at)
            let here = made || (was && last.get(branch).is_some_and(|w| w.0 == key));
            last.insert(branch.to_string(), (key.to_string(), here));
        }
        Ok(())
    }

    pub fn lines(&self, args: &[&str]) -> Result<Vec<String>> {
        let (code, out, said) = git_ran("git", &self.repo, args)?;
        (code == Some(0)).then(|| out.lines().map(String::from).collect()).ok_or(anyhow!("git in {}: {}", self.repo, why(&said)))
    }
    pub fn is(&self, rev: &str) -> Option<String> {
        git_says(&self.repo, &["rev-parse", "--verify", "--quiet", rev])
    }

    /// The branch of `origin` that the work lands on, as it was fetched last: the one it started from, where `origin`
    /// has that, else its default one.
    pub fn base(&self, own: &str) -> Option<String> {
        self.bases.borrow_mut().entry(own.into()).or_insert_with(|| self.find_base(own)).clone()
    }
    fn find_base(&self, own: &str) -> Option<String> {
        let default = git_says(&self.repo, &["symbolic-ref", "--short", "refs/remotes/origin/HEAD"]).unwrap_or_default();
        let names = [own, &default, "main", "master"].map(|n| n.strip_prefix("origin/").unwrap_or(n).to_string());
        names.into_iter().filter(|n| !n.is_empty()).find(|n| self.is(&of_origin(n)).is_some())
    }
    /// that, and what git knows it by. Where there is none the work goes no further than the main branch here.
    pub fn lands_on(&self, own: &str) -> Option<(String, String)> {
        let there = self.base(own).map(|b| (of_origin(&b), b));
        let here = || [own, "main", "master"].into_iter().find(|b| self.heads.contains_key(*b)).map(|b| (format!("refs/heads/{b}"), b.to_string()));
        there.or_else(here).map(|(at, name)| (name, at))
    }
    /// what to do where that is not known
    pub fn no_base(&self) -> String {
        match self.lines(&["for-each-ref", "--count=1", "refs/remotes/origin/"]) {
            Ok(any) if !any.is_empty() => format!("the main branch of origin is not known here: git -C {} remote set-head origin --auto", kfk_util::word(&self.repo)),
            _ => format!("origin was never fetched here: git -C {} fetch origin", kfk_util::word(&self.repo)),
        }
    }
    /// when that branch of `origin` was fetched last, where git has noted it: a fetch is noted in the worktree it is
    /// done in, and one that failed leaves an empty note
    pub fn fetched(&self, base: &str) -> Option<f64> {
        let trees = std::fs::read_dir(format!("{}/worktrees", self.repo)).into_iter().flatten().flatten().map(|e| e.path());
        let notes = trees.chain([Path::new(&self.repo).to_path_buf()]).map(|d| d.join("FETCH_HEAD"));
        let of_it = notes.filter(|n| std::fs::read_to_string(n).is_ok_and(|t| t.contains(&format!("branch '{base}' of "))));
        let times = of_it.filter_map(|n| std::fs::metadata(n).ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok());
        times.map(|d| d.as_secs_f64()).reduce(f64::max)
    }

    /// whether a push from there would run a hook of the repository's (its place may be relative to the checkout)
    pub fn has_hook(&self, top: &str) -> bool {
        let there = || git_says(top, &["rev-parse", "--git-path", "hooks/pre-push"]).is_some_and(|hook| Path::new(top).join(hook).exists());
        *self.hooks.borrow_mut().entry(top.into()).or_insert_with(there)
    }
}

/// a branch of `origin`, as it was fetched last
pub fn of_origin(branch: &str) -> String {
    format!("refs/remotes/origin/{branch}")
}

/// `owner/name` of a repository's address. The rest is not to be shown: it can hold a user and a password.
pub fn slug(url: &str) -> String {
    let url = url.trim_end_matches('/');
    let mut parts = url.strip_suffix(".git").unwrap_or(url).rsplit(['/', ':', '@']).filter(|p| !p.is_empty());
    let name = parts.next().unwrap_or_default();
    parts.next().map(|owner| format!("{owner}/{name}")).unwrap_or(name.to_string())
}

/// The branches that a text names, of these, in order. A plain word is none, though a branch may be called that; nor is
/// the branch of a task.
pub fn named_in(text: &str, heads: &[&str]) -> Vec<String> {
    let words = text.split(|c: char| c.is_whitespace() || "\"'`()[]<>,;:".contains(c)).map(|w| w.trim_end_matches('.'));
    let like_one = |h: &&str| !h.starts_with("kfk/") && h.contains(|c: char| "/-_.".contains(c) || c.is_ascii_digit());
    let mut named: Vec<String> = vec![];
    for w in words.filter(|w| heads.contains(w)).filter(like_one) {
        if !named.iter().any(|n| n == w) {
            named.push(w.to_string());
        }
    }
    named
}
