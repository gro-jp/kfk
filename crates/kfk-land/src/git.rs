//! a repository, and the questions to git about commits that are to land
use crate::history::History;
use crate::logs::{self, Logs};
use anyhow::{anyhow, Result};
use kfk_engine::{git_ran, git_says, why};
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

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
    pub(crate) refs: HashSet<String>,
    /// by the base they are read against
    pub(crate) histories: RefCell<HashMap<String, History>>,
    pub logs: Logs,
    /// `owner/name` of the repository work is sent to; none where there is none
    pub origin: Option<String>,
    /// the addresses that a push there goes to
    pub(crate) to: Vec<String>,
    /// and of the one it is fetched from, which can be another
    pub(crate) from: String,
    /// the default branch of that, where it is known
    default: String,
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
        let to = sent_to(repo);
        let origin = to.first().map(|url| slug(url));
        let from = git_says(repo, &["remote", "get-url", "origin"]).map(|url| slug(&url)).unwrap_or_default();
        let default = git_says(repo, &["symbolic-ref", "--short", "refs/remotes/origin/HEAD"]).unwrap_or_default().trim_start_matches("origin/").to_string();
        let mut g = Git {
            repo: repo.into(), aside: aside.into(), heads: HashMap::new(), remotes: vec![], gone: HashSet::new(), refs: HashSet::new(), histories: Default::default(), logs: Logs::default(), origin, to, from, default,
            bases: Default::default(), hooks: Default::default(),
        };
        for l in g.lines(&["for-each-ref", "--format=%(objectname) %(refname)", "refs/heads/", "refs/remotes/origin/"])? {
            match l.split_once(" refs/heads/") {
                Some((sha, name)) => { g.heads.insert(name.into(), sha.into()); }
                None => g.remotes.extend(l.split(' ').next().map(String::from)),
            }
        }
        g.logs = Logs::read(&g.lines(&["reflog", "show", "--all", "--date=unix", logs::FORMAT])?);
        // (what a branch has been at may be there still, and so may a commit on record that no branch has)
        let ask: BTreeSet<&str> = g.heads.values().chain(&g.remotes).map(String::as_str).chain(g.logs.all_places()).chain(commits.iter().copied()).collect();
        let there = g.asked(&["cat-file", "--batch-check"], &ask.iter().map(|c| format!("{c}\n")).collect::<String>())?;
        let there: HashSet<&str> = there.lines().filter_map(|l| l.split_once(" commit ")).map(|(sha, _)| sha).collect();
        g.gone = commits.iter().filter(|c| !there.contains(*c)).map(|c| c.to_string()).collect();
        g.refs = there.into_iter().map(String::from).collect();
        Ok(g)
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
        let names = [own, &self.default, "main", "master"].map(|n| n.strip_prefix("origin/").unwrap_or(n).to_string());
        names.into_iter().filter(|n| !n.is_empty()).find(|n| self.is(&of_origin(n)).is_some())
    }
    /// what a branch is at and has been at, where that is there still
    pub fn been<'a>(&'a self, branch: &str) -> impl Iterator<Item = &'a str> + 'a {
        self.logs.places(branch).iter().chain(self.heads.get(branch)).map(String::as_str).filter(|sha| self.refs.contains(*sha))
    }
    /// what a branch is at, also where it was renamed since
    pub fn head(&self, branch: &str) -> Option<&String> {
        self.heads.get(branch).or_else(|| self.heads.get(self.logs.renamed(branch)?))
    }
    /// the commit a branch began at, where that is known and there
    pub fn began(&self, branch: &str) -> Option<&str> {
        self.logs.began(branch).filter(|sha| self.refs.contains(*sha))
    }
    /// what the branches of `origin` are at that no branch here is at
    pub fn others_have(&self) -> impl Iterator<Item = &str> {
        let own: HashSet<&String> = self.heads.values().collect();
        self.remotes.iter().filter(move |sha| !own.contains(sha)).map(String::as_str)
    }
    /// whether work lands on the branch of that name, or can
    pub fn is_main(&self, branch: &str) -> bool {
        [&self.default, "main", "master"].contains(&branch)
    }
    /// that, and what git knows it by. Where there is none the work goes no further than the main branch here.
    pub fn lands_on(&self, own: &str) -> Option<(String, String)> {
        let there = self.base(own).map(|b| (of_origin(&b), b));
        let here = || [own, "main", "master"].into_iter().find(|b| self.heads.contains_key(*b)).map(|b| (format!("refs/heads/{b}"), b.to_string()));
        there.or_else(here).map(|(at, name)| (name, at))
    }
    /// what to do where that is not known
    pub fn no_base(&self) -> String {
        let at = kfk_util::word(&self.repo);
        if !git_says(&self.repo, &["config", "--get-all", "remote.origin.fetch"]).is_some_and(|all| all.contains("refs/heads/*:")) {
            return format!("not all of what origin has is kept here: git -C {at} config --replace-all remote.origin.fetch '+refs/heads/*:refs/remotes/origin/*' && git -C {at} fetch origin");
        }
        if self.remotes.is_empty() {
            return format!("origin was never fetched here: git -C {at} fetch origin");
        }
        format!("the main branch of origin is not known here: git -C {at} remote set-head origin --auto")
    }
    /// when that branch of `origin` was fetched last, where git has noted it: a fetch is noted in the worktree it is
    /// done in, and one that failed leaves an empty note
    pub fn fetched(&self, base: &str) -> Option<f64> {
        let trees = std::fs::read_dir(format!("{}/worktrees", self.repo)).into_iter().flatten().flatten().map(|e| e.path());
        let notes = trees.chain([Path::new(&self.repo).to_path_buf()]).map(|d| d.join("FETCH_HEAD"));
        let line = format!("branch '{base}' of ");
        let is_it = |text: String| text.lines().filter_map(|l| l.split_once(&line)).any(|(_, of)| slug(of) == self.from);
        let of_it = notes.filter(|n| std::fs::read_to_string(n).is_ok_and(is_it));
        let times = of_it.filter_map(|n| std::fs::metadata(n).ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok());
        times.map(|d| d.as_secs_f64()).reduce(f64::max)
    }

    /// whether a push from there would run a hook of the repository's (its place may be relative to the checkout)
    pub fn has_hook(&self, top: &str) -> bool {
        let runs = |hook: PathBuf| std::fs::metadata(hook).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0);
        let at = if Path::new(top).is_dir() { top } else { &self.repo };
        let there = || git_says(at, &["rev-parse", "--git-path", "hooks/pre-push"]).is_some_and(|hook| runs(Path::new(at).join(hook)));
        *self.hooks.borrow_mut().entry(top.into()).or_insert_with(there)
    }
}

/// a branch of `origin`, as it was fetched last
pub fn of_origin(branch: &str) -> String {
    format!("refs/remotes/origin/{branch}")
}

/// the addresses that a push to `origin` from there goes to: each of them
pub(crate) fn sent_to(dir: &str) -> Vec<String> {
    git_says(dir, &["remote", "get-url", "--push", "--all", "origin"]).map(|all| all.lines().map(String::from).collect()).unwrap_or_default()
}

/// `owner/name`, where an address is one of github.com beyond doubt: in one of the forms that GitHub gives, with
/// nothing in it that git could read in another way. A host that ssh knows by another name is none.
pub fn on_github(url: &str) -> Option<String> {
    let (host, at) = match url.split_once("://") {
        Some(("https" | "ssh", rest)) => rest.split_once('/')?,
        Some(_) => return None,
        None => url.split_once(':')?,
    };
    let (user, host) = host.rsplit_once('@').unwrap_or(("", host));
    let (host, port) = host.split_once(':').unwrap_or((host, ""));
    let is_plain = user.chars().all(|c| c.is_ascii_alphanumeric() || "-_.:".contains(c)) && port.chars().all(|c| c.is_ascii_digit());
    let at = at.strip_suffix('/').unwrap_or(at);
    let (owner, name) = at.strip_suffix(".git").unwrap_or(at).split_once('/')?;
    let is_it = is_plain && ["github.com", "ssh.github.com"].contains(&host.to_lowercase().as_str()) && is_name(owner, "") && is_name(name, ".");
    is_it.then(|| format!("{owner}/{name}"))
}

/// the name of an owner or a login, or that of a repository with a dot as well, as GitHub has them
pub(crate) fn is_name(name: &str, more: &str) -> bool {
    !name.is_empty() && !name.starts_with('-') && name.chars().all(|c| c.is_ascii_alphanumeric() || "-_".contains(c) || more.contains(c)) && name.chars().any(|c| c != '.')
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
