//! The commits that are not in a base, read once, and what is asked of them: which of them a commit has, and whether
//! something of it is missing in the base. (Git takes longer to start than to answer, so it is asked about all at once.)
use crate::git::Git;
use anyhow::{anyhow, Result};
use kfk_engine::{git_aside, why};
use std::collections::{BTreeSet, HashMap, HashSet};

/// how far back the main line is looked at for a squash merge, and how many commits of it are tried for one commit
const LOOKED_AT: &str = "--max-count=5000";
const TRIED: usize = 500;

/// What a commit keeps when it is rebased or cherry-picked: when it was written, by whom, and its subject.
pub type Key = String;

#[derive(Debug, Clone, PartialEq)]
pub struct Commit {
    pub sha: String,
    pub key: Key,
    pub merge: bool,
    pub short: String,
    pub who: String,
    pub subject: String,
}

/// what of a commit is not in another
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Left {
    Nothing,
    Some,
    /// some, and it does not merge as it is
    Conflicts,
}

#[derive(Default)]
pub struct History {
    commits: HashMap<String, Node>,
    /// the commits it was read from: one of them that is not in it is in the base
    asked: HashSet<String>,
    /// the main line of the base, newest first
    line: Vec<Step>,
    left: HashMap<String, Left>,
}
struct Node {
    at: usize,
    parents: Vec<String>,
    step: Step,
    commit: Commit,
}
/// a commit of a line that work lands on, by merges into it
#[derive(Clone)]
struct Step {
    sha: String,
    tree: String,
    files: HashSet<String>,
}

fn step(sha: &str, tree: &str, files: &str) -> Step {
    let files = files.split('\0').map(|f| f.trim_start_matches('\n')).filter(|f| !f.is_empty());
    Step { sha: sha.into(), tree: tree.into(), files: files.map(String::from).collect() }
}

impl History {
    fn add(&mut self, of: &str) {
        let (head, files) = of.split_once('\0').unwrap_or((of, ""));
        let p: Vec<&str> = head.splitn(7, '\x1f').collect();
        let [sha, tree, parents, when, who, short, subject] = p[..] else { return };
        let parents: Vec<String> = parents.split_whitespace().map(String::from).collect();
        let commit = Commit { sha: sha.into(), key: format!("{when} {who} {subject}"), merge: parents.len() > 1, short: short.into(), who: who.into(), subject: subject.into() };
        let at = self.commits.len();
        self.commits.entry(sha.into()).or_insert(Node { at, parents, step: step(sha, tree, files), commit });
    }
    /// everything in it that some commits have; and with it the commits of the base that these come right after
    fn reach<'a>(&'a self, of: &[&'a str]) -> HashSet<&'a str> {
        let (mut seen, mut todo) = (HashSet::new(), of.to_vec());
        while let Some(sha) = todo.pop() {
            if seen.insert(sha) {
                todo.extend(self.commits.get(sha).into_iter().flat_map(|n| n.parents.iter().map(String::as_str)));
            }
        }
        seen
    }
    /// the commits that some have and others do not, newest first
    fn between(&self, of: &[&str], not: &[&str]) -> Vec<&Node> {
        let hidden = self.reach(not);
        let mut out: Vec<&Node> = self.reach(of).into_iter().filter(|sha| !hidden.contains(sha)).filter_map(|sha| self.commits.get(sha)).collect();
        out.sort_by_key(|n| n.at);
        out
    }
    /// The commits of a line, newest first, that could have brought what a commit changed: they came to it later than
    /// what that has of the line, and changed one of the files. Those that changed all of them are in front.
    fn could_have<'a>(&self, line: &[&'a Step], sha: &str) -> (Vec<&'a Step>, Vec<&'a Step>) {
        let has = self.reach(&[sha]);
        let own = line.first().map(|s| s.sha.as_str()).unwrap_or_default();
        let files: HashSet<&String> = self.between(&[sha], &[own]).into_iter().flat_map(|n| &n.step.files).collect();
        let later = line.iter().take_while(|s| !has.contains(s.sha.as_str())).copied();
        let any: Vec<&Step> = later.filter(|s| files.is_empty() || files.iter().any(|f| s.files.contains(*f))).take(TRIED).collect();
        any.into_iter().partition(|s| files.iter().all(|f| s.files.contains(*f)))
    }
}

impl Git {
    /// Read what there is that a base does not have; and what some commits have, which no branch may have.
    fn read(&self, base: &str, and: &[&str]) -> Result<()> {
        let mut all = self.histories.borrow_mut();
        let h = all.entry(base.into()).or_default();
        if h.line.is_empty() {
            let line = self.asked(&["log", "--first-parent", "-m", "--name-only", "-z", LOOKED_AT, "--format=%x1e%H%x1f%T", base], "")?;
            let parts = |c: &str| c.split_once('\0').unwrap_or((c, "")).0.split_once('\x1f').map(|(sha, tree)| step(sha, tree, c.split_once('\0').map_or("", |f| f.1)));
            h.line = line.split('\x1e').filter_map(parts).collect();
        }
        let refs = self.refs.iter().filter(|_| h.asked.is_empty()).map(String::as_str);
        let new: BTreeSet<String> = refs.chain(and.iter().copied()).filter(|sha| !h.asked.contains(*sha)).map(String::from).collect();
        if !new.is_empty() {
            let from: String = new.iter().map(|sha| format!("{sha}\n")).chain([format!("^{base}\n")]).collect();
            let found = self.asked(&["log", "--stdin", "--date-order", "--name-only", "-z", "--format=%x1e%H%x1f%T%x1f%P%x1f%at%x1f%ae%x1f%h%x1f%s"], &from)?;
            for c in found.split('\x1e') {
                h.add(c);
            }
            h.asked.extend(new);
        }
        Ok(())
    }

    /// what git answers to what it is asked on its standard input
    pub(crate) fn asked(&self, args: &[&str], input: &str) -> Result<String> {
        let (code, out, said) = git_aside(&self.aside, &self.repo, args, input)?;
        (code == Some(0)).then_some(out).ok_or(anyhow!("git in {}: {}", self.repo, why(&said)))
    }

    /// the commits that some have, and others and the base do not, newest first
    pub fn commits(&self, base: &str, of: &[&str], not: &[&str]) -> Result<Vec<Commit>> {
        self.read(base, &[of, not].concat())?;
        Ok(self.histories.borrow()[base].between(of, not).into_iter().map(|n| n.commit.clone()).collect())
    }

    /// what merging one commit into another would give, for each pair: the tree, and whether it merges as it is
    fn merges(&self, pairs: &[(&str, &str)]) -> Result<Vec<(String, bool)>> {
        if pairs.is_empty() {
            return Ok(vec![]);
        }
        let ask: String = pairs.iter().map(|(at, sha)| format!("{at} {sha}\n")).collect();
        let (_, out, said) = git_aside(&self.aside, &self.repo, &["merge-tree", "--write-tree", "--no-messages", "--name-only", "--stdin"], &ask)?;
        // (`1`, a tree and an end; or `0`, a tree, the files that conflict and an end)
        let (mut all, mut words) = (vec![], out.split('\0'));
        while let (Some(clean), Some(tree)) = (words.next(), words.next()) {
            all.push((tree.to_string(), clean == "1"));
            words.by_ref().take_while(|w| !w.is_empty()).for_each(drop);
        }
        (all.len() == pairs.len()).then_some(all).ok_or(anyhow!("git in {}: {}", self.repo, why(&said)))
    }

    /// What of some commits is not in the base. Asked by what merging a commit would change, so that a rebase and a
    /// squash merge count as well: also one that came before the newest commit of the base, whose lines were changed
    /// again since.
    pub fn left(&self, base: &str, shas: &[&str]) -> Result<Vec<Left>> {
        self.read(base, shas)?;
        let mut new: Vec<String> = shas.iter().filter(|s| !self.histories.borrow()[base].left.contains_key(**s)).map(|s| s.to_string()).collect();
        new.sort();
        new.dedup();
        let left = {
            let h = &self.histories.borrow()[base];
            self.left_of(h, &h.line.iter().collect::<Vec<_>>(), &new.iter().map(String::as_str).collect::<Vec<_>>())?
        };
        let mut all = self.histories.borrow_mut();
        let known = &mut all.entry(base.into()).or_default().left;
        known.extend(new.into_iter().zip(left));
        Ok(shas.iter().map(|s| known[*s]).collect())
    }
    /// what of some commits is not in one that is to land itself
    pub fn left_beside(&self, base: &str, sha: &str, shas: &[&str]) -> Result<Vec<Left>> {
        self.read(base, &[&[sha], shas].concat())?;
        let h = &self.histories.borrow()[base];
        let own = std::iter::successors(h.commits.get(sha), |n| h.commits.get(n.parents.first()?));
        self.left_of(h, &own.map(|n| &n.step).collect::<Vec<_>>(), shas)
    }

    fn left_of(&self, h: &History, line: &[&Step], shas: &[&str]) -> Result<Vec<Left>> {
        let mut out = vec![Left::Nothing; shas.len()];
        let Some(newest) = line.first() else { return Ok(vec![Left::Some; shas.len()]) };
        let mut rest: Vec<usize> = (0..shas.len()).filter(|i| h.commits.contains_key(shas[*i])).collect();
        let now = self.merges(&rest.iter().map(|i| (newest.sha.as_str(), shas[*i])).collect::<Vec<_>>())?;
        rest.iter().zip(&now).for_each(|(i, m)| out[*i] = if !m.1 { Left::Conflicts } else if m.0 != newest.tree { Left::Some } else { Left::Nothing });
        rest.retain(|i| out[*i] != Left::Nothing);
        let could: HashMap<usize, (Vec<&Step>, Vec<&Step>)> = rest.iter().map(|i| (*i, h.could_have(line, shas[*i]))).collect();
        for first in [true, false] {
            let pairs: Vec<(usize, &Step)> = rest.iter().flat_map(|i| if first { &could[i].0 } else { &could[i].1 }.iter().map(|s| (*i, *s))).collect();
            let found = self.merges(&pairs.iter().map(|(i, s)| (s.sha.as_str(), shas[*i])).collect::<Vec<_>>())?;
            pairs.iter().zip(&found).filter(|((_, s), m)| m.1 && m.0 == s.tree).for_each(|((i, _), _)| out[*i] = Left::Nothing);
            rest.retain(|i| out[*i] != Left::Nothing);
        }
        Ok(out)
    }
}
