//! the questions to git about a commit that is to land
use anyhow::{anyhow, Result};
use kfk_engine::{git_aside, git_ran, git_says, why};
use std::path::Path;

/// how many commits of the main branch are looked at for a squash merge
const LOOKED_AT: &str = "--max-count=20";

/// A repository, by the git directory that its worktrees share. What git has to write to answer goes into `aside`.
pub struct Git {
    pub repo: String,
    pub aside: String,
}

/// what of a commit is not in the main branch
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Left {
    Nothing,
    Some,
    /// some, and it does not merge as it is
    Conflicts,
}

impl Git {
    pub fn lines(&self, args: &[&str]) -> Result<Vec<String>> {
        let (code, out, said) = git_ran("git", &self.repo, args)?;
        (code == Some(0)).then(|| out.lines().map(String::from).collect()).ok_or(anyhow!("git in {}: {}", self.repo, why(&said)))
    }
    fn is(&self, rev: &str) -> Option<String> {
        git_says(&self.repo, &["rev-parse", "--verify", "--quiet", rev])
    }
    /// the names of its branches
    pub fn heads(&self) -> Result<Vec<String>> {
        self.lines(&["for-each-ref", "--format=%(refname:lstrip=2)", "refs/heads/"])
    }
    /// `owner/name` of the repository work is sent to; none where there is none
    pub fn origin(&self) -> Option<String> {
        git_says(&self.repo, &["remote", "get-url", "origin"]).map(|url| slug(&url))
    }
    /// The branch of `origin` that the work lands on, as it was fetched last: the one it started from, where `origin`
    /// has that, else its default one.
    pub fn base(&self, own: &str) -> Option<String> {
        let own = own.strip_prefix("origin/").unwrap_or(own);
        let default = git_says(&self.repo, &["symbolic-ref", "--short", "refs/remotes/origin/HEAD"]).unwrap_or_default();
        let names = [own, default.strip_prefix("origin/").unwrap_or(""), "main", "master"];
        names.iter().filter(|n| !n.is_empty()).find(|n| self.is(&format!("refs/remotes/origin/{n}")).is_some()).map(|n| n.to_string())
    }
    /// when `origin` was fetched last, where that is known
    pub fn fetched(&self) -> Option<f64> {
        let at = std::fs::metadata(Path::new(&self.repo).join("FETCH_HEAD")).and_then(|m| m.modified()).ok()?;
        at.duration_since(std::time::UNIX_EPOCH).ok().map(|d| d.as_secs_f64())
    }
    /// what merging the commit into another one would give; none where the two do not merge as they are
    fn merged(&self, at: &str, sha: &str) -> Result<Option<String>> {
        let (code, out, said) = git_aside(&self.aside, &self.repo, &["merge-tree", "--write-tree", at, sha])?;
        match code {
            Some(0) => Ok(out.lines().next().map(String::from)),
            Some(1) => Ok(None),
            _ => Err(anyhow!("git in {}: {}", self.repo, why(&said))),
        }
    }
    /// Whether anything of a commit is not in the base yet. Asked by what merging it would change, so that a rebase or
    /// a squash merge counts as well.
    pub fn left(&self, base: &str, sha: &str) -> Result<Left> {
        let holds = |at: &str| self.merged(at, sha).map(|tree| tree.is_some() && tree == self.is(&format!("{at}^{{tree}}")));
        if holds(base)? {
            return Ok(Left::Nothing);
        }
        // (a squash merge whose lines were changed again since: it held all of the work when it was made)
        let paths = self.lines(&["diff", "--name-only", "-z", &format!("{base}...{sha}")])?.concat();
        let touched = format!(":(literal){}", paths.split('\0').next().unwrap_or(""));
        for at in self.lines(&["rev-list", "--first-parent", LOOKED_AT, base, "--not", sha, "--", &touched])? {
            if holds(&at)? {
                return Ok(Left::Nothing);
            }
        }
        Ok(if self.merged(base, sha)?.is_some() { Left::Some } else { Left::Conflicts })
    }
    /// Whether a push from there would run a hook of the repository's. (Its place may be relative to the checkout.)
    pub fn has_hook(&self, top: &str) -> bool {
        git_says(top, &["rev-parse", "--git-path", "hooks/pre-push"]).is_some_and(|hook| Path::new(top).join(hook).exists())
    }
}

/// `owner/name` of a repository's address. The rest is not to be shown: it can hold a user and a password.
pub fn slug(url: &str) -> String {
    let url = url.trim_end_matches('/');
    let mut parts = url.strip_suffix(".git").unwrap_or(url).rsplit(['/', ':', '@']).filter(|p| !p.is_empty());
    let name = parts.next().unwrap_or_default();
    parts.next().map(|owner| format!("{owner}/{name}")).unwrap_or(name.to_string())
}

/// The branches that a text names, of these. A plain word is none, though a branch may be called that; nor is the
/// branch of a task.
pub fn named_in(text: &str, heads: &[String]) -> Vec<String> {
    let words: Vec<&str> = text.split(|c: char| c.is_whitespace() || "\"'`()[]<>,;:".contains(c)).map(|w| w.trim_end_matches('.')).collect();
    let like_one = |h: &&String| !h.starts_with("kfk/") && h.contains(|c: char| "/-_.".contains(c) || c.is_ascii_digit());
    heads.iter().filter(like_one).filter(|h| words.contains(&h.as_str())).cloned().collect()
}
