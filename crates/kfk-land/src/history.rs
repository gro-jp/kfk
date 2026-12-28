//! The commits that are not in a base, read once, and what is asked of them: which of them a commit has, and whether
//! something of it is missing in the base. (Git takes longer to start than to answer, so it is asked about all at once.)
use crate::git::Git;
use anyhow::{anyhow, Result};
use kfk_engine::{git_aside, why};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::thread;

/// how far back the main line is looked at for a squash merge, how many commits of it are tried for one commit
const LOOKED_AT: &str = "--max-count=5000";
const TRIED: usize = 500;
/// how many merges are worth a git of their own, and how many gits work at once
const EACH: usize = 16;
const AT_ONCE: usize = 4;
/// and how many commits of it are looked at for copies
const LANDED: &str = "--max-count=20000";

/// What a commit keeps when it is rebased or cherry-picked: when it was written, by whom, and its subject.
pub type Key = String;

#[derive(Debug, Clone, PartialEq)]
pub struct Commit {
    pub sha: String,
    pub key: Key,
    /// when it was committed as it is, where the key says when it was written
    pub when: i64,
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

/// that, and the files that merging it would change
type Open = (Left, HashSet<String>);

#[derive(Default)]
pub struct History {
    commits: HashMap<String, Node>,
    /// the commits it was read from: one of them that is not in it is in the base
    asked: HashSet<String>,
    /// the main line of the base, newest first
    line: Vec<Step>,
    left: HashMap<String, Open>,
    changes: HashMap<String, String>,
    /// the commits of the base, by what they keep when they are copied
    landed: Option<HashMap<Key, Vec<Commit>>>,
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
        let p: Vec<&str> = head.splitn(8, '\x1f').collect();
        let [sha, tree, parents, committed, written, who, short, subject] = p[..] else { return };
        let parents: Vec<String> = parents.split_whitespace().map(String::from).collect();
        let commit = Commit { sha: sha.into(), key: format!("{written} {who} {subject}"), when: committed.parse().unwrap_or(0), merge: parents.len() > 1, short: short.into(), who: who.into(), subject: subject.into() };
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
    /// the commits of the base that a commit and what it has beside the base come right after
    fn comes_after<'a>(&'a self, sha: &'a str) -> Vec<&'a str> {
        self.reach(&[sha]).into_iter().filter(|c| !self.commits.contains_key(*c)).collect()
    }
    /// how many commits came to a line, which is newest first, later than what a commit has of it; and that one
    fn later<'a>(&self, line: &[&'a Step], sha: &str) -> (usize, Option<&'a Step>) {
        let has = self.reach(&[sha]);
        let n = line.iter().take_while(|s| !has.contains(s.sha.as_str())).count();
        (n, line.get(n).copied())
    }
}

/// what a merge gives: the tree, whether it is clean, and the files that conflict
type Merged = (String, bool, HashSet<String>);

fn merged(aside: &str, repo: &str, pairs: &[&(&str, &str)]) -> Result<Vec<Merged>> {
    let ask: String = pairs.iter().map(|(at, sha)| format!("{at} {sha}\n")).collect();
    let (_, out, said) = git_aside(aside, repo, &["merge-tree", "--write-tree", "--no-messages", "--name-only", "--stdin"], &ask)?;
    // (`1`, a tree and an end; or `0`, a tree, the files that conflict and an end)
    let (mut all, mut words) = (vec![], out.split('\0'));
    while let (Some(clean), Some(tree)) = (words.next(), words.next()) {
        all.push((tree.to_string(), clean == "1", words.by_ref().take_while(|w| !w.is_empty()).map(String::from).collect()));
    }
    (all.len() == pairs.len()).then_some(all).ok_or(anyhow!("git in {repo}: {}", why(&said)))
}

fn landed<'a>(h: &'a History, key: &str) -> &'a [Commit] {
    h.landed.as_ref().and_then(|by| by.get(key)).map(Vec::as_slice).unwrap_or_default()
}

impl Git {
    /// Read what there is that a base does not have; and what some commits have, which no branch may have.
    fn read(&self, base: &str, and: &[&str]) -> Result<()> {
        let mut all = self.histories.borrow_mut();
        let h = all.entry(base.into()).or_default();
        if h.line.is_empty() {
            let line = self.asked(&["log", "--first-parent", "-m", "--name-only", "--no-renames", "-z", LOOKED_AT, "--format=%x1e%H%x1f%T", base], "")?;
            let parts = |c: &str| c.split_once('\0').unwrap_or((c, "")).0.split_once('\x1f').map(|(sha, tree)| step(sha, tree, c.split_once('\0').map_or("", |f| f.1)));
            h.line = line.split('\x1e').filter_map(parts).collect();
        }
        let refs = self.refs.iter().filter(|_| h.asked.is_empty()).map(String::as_str);
        let new: BTreeSet<String> = refs.chain(and.iter().copied()).filter(|sha| !h.asked.contains(*sha)).map(String::from).collect();
        if !new.is_empty() {
            let from: String = new.iter().map(|sha| format!("{sha}\n")).chain([format!("^{base}\n")]).collect();
            let found = self.asked(&["log", "--stdin", "--date-order", "--diff-merges=first-parent", "--name-only", "-z", "--no-renames", "--format=%x1e%H%x1f%T%x1f%P%x1f%ct%x1f%at%x1f%ae%x1f%h%x1f%s"], &from)?;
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

    /// what merging one commit into another would give, for each pair: the tree, whether it merges as it is, and the
    /// files that conflict
    fn merges(&self, pairs: &[(&str, &str)]) -> Result<Vec<Merged>> {
        // (git takes one after the other; where both sides changed large files that is a second for each, so several
        // work at once, and every one has some of the slow ones that are next to each other)
        let n = pairs.len().div_ceil(EACH).min(AT_ONCE);
        let parts: Vec<Vec<_>> = (0..n).map(|k| pairs.iter().skip(k).step_by(n).collect()).collect();
        let (aside, repo) = (&self.aside, &self.repo);
        let found: Vec<Result<Vec<Merged>>> = thread::scope(|s| {
            let all: Vec<_> = parts.iter().map(|part| s.spawn(move || merged(aside, repo, part))).collect();
            all.into_iter().map(|one| one.join().expect("a thread that asks git")).collect()
        });
        let mut found = found.into_iter().map(|part| Ok(part?.into_iter())).collect::<Result<Vec<_>>>()?;
        Ok((0..pairs.len()).filter_map(|i| found[i % n].next()).collect())
    }

    /// what merging some commits would change at some places of a line: whether each merges as it is, and the files
    fn would_change(&self, tries: &[(&str, &Step)]) -> Result<Vec<(bool, HashSet<String>)>> {
        let found = self.merges(&tries.iter().map(|(sha, s)| (s.sha.as_str(), *sha)).collect::<Vec<_>>())?;
        let other: Vec<(&str, &str)> = tries.iter().zip(&found).filter(|((_, s), m)| s.tree != m.0).map(|((_, s), m)| (s.tree.as_str(), m.0.as_str())).collect();
        let mut differ = self.differ(&other)?.into_iter();
        Ok(tries.iter().zip(found).map(|((_, s), (tree, clean, mut files))| {
            if s.tree != tree {
                files.extend(differ.next().unwrap_or_default());
            }
            (clean, files)
        }).collect())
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
        Ok(shas.iter().map(|s| known[*s].0).collect())
    }
    /// what of some commits is not in one that is to land itself
    pub fn left_beside(&self, base: &str, sha: &str, shas: &[&str]) -> Result<Vec<Left>> {
        self.read(base, &[&[sha], shas].concat())?;
        let h = &self.histories.borrow()[base];
        let own = std::iter::successors(h.commits.get(sha), |n| h.commits.get(n.parents.first()?));
        Ok(self.left_of(h, &own.map(|n| &n.step).collect::<Vec<_>>(), shas)?.into_iter().map(|(left, _)| left).collect())
    }
    /// Of some commits those that could be on one that is to land with all that the base does not have of them: they
    /// were there before it was, and it changes each of the files that are left of them.
    pub fn near(&self, base: &str, sha: &str, shas: &[&str]) -> Result<Vec<String>> {
        self.left(base, shas)?;
        self.read(base, &[sha])?;
        let h = &self.histories.borrow()[base];
        let own = h.between(&[sha], &[]);
        let (on, newest) = (h.reach(&[sha]), own.iter().map(|n| n.commit.when).max().unwrap_or(0));
        let files: HashSet<&String> = own.iter().filter(|n| !n.commit.merge).flat_map(|n| &n.step.files).collect();
        let its = |s: &str| h.left.get(s).is_some_and(|(_, open)| !open.is_empty() && open.iter().all(|f| files.contains(f)));
        let near = |s: &&&str| its(s) && !on.contains(**s) && h.commits.get(**s).is_some_and(|n| n.commit.when <= newest);
        let found: BTreeSet<&str> = shas.iter().filter(near).copied().collect();
        Ok(found.into_iter().map(String::from).collect())
    }

    /// whether a commit leaves everything as it was where it began on the base: it has changes, and they undo each other
    pub fn undoes(&self, base: &str, sha: &str) -> Result<bool> {
        self.read(base, &[sha])?;
        let h = &self.histories.borrow()[base];
        let began = h.later(&h.line.iter().collect::<Vec<_>>(), sha).1;
        Ok(h.commits.get(sha).zip(began).is_some_and(|(n, began)| n.step.tree == began.tree))
    }
    /// the commits of the base that keep the same of one that was copied
    pub fn landed(&self, base: &str, key: &str) -> Result<Vec<Commit>> {
        let mut all = self.histories.borrow_mut();
        let h = all.entry(base.into()).or_default();
        if h.landed.is_none() {
            let mut of = History::default();
            let found = self.asked(&["log", "--no-merges", "-z", LANDED, "--format=%x1e%H%x1f%T%x1f%P%x1f%ct%x1f%at%x1f%ae%x1f%h%x1f%s", base], "")?;
            found.split('\x1e').for_each(|c| of.add(c.trim_end_matches('\0')));
            let mut by: HashMap<Key, Vec<Commit>> = HashMap::new();
            of.commits.into_values().for_each(|n| by.entry(n.commit.key.clone()).or_default().push(n.commit));
            h.landed = Some(by);
        }
        Ok(landed(h, key).to_vec())
    }
    /// What each of some commits changes: the lines, and not where they are. With them it is asked of all that there is
    /// more than once.
    pub fn changes<'a>(&self, base: &str, of: impl Iterator<Item = &'a Commit>) -> Result<HashMap<String, String>> {
        let of: Vec<&str> = of.map(|c| c.sha.as_str()).collect();
        self.read(base, &of)?;
        let mut all = self.histories.borrow_mut();
        let h = all.entry(base.into()).or_default();
        if of.iter().any(|sha| !h.changes.contains_key(*sha)) {
            let mut times: HashMap<&str, usize> = HashMap::new();
            h.commits.values().filter(|n| !n.commit.merge).for_each(|n| *times.entry(&n.commit.key).or_default() += 1);
            let copied = h.commits.values().map(|n| &n.commit).filter(|c| times.get(c.key.as_str()).is_some_and(|n| *n > 1) || !landed(h, &c.key).is_empty());
            let copied = copied.flat_map(|c| landed(h, &c.key).iter().chain([c])).map(|c| c.sha.as_str());
            let ask: BTreeSet<String> = copied.chain(of.iter().copied()).filter(|sha| !h.changes.contains_key(*sha)).map(String::from).collect();
            let said = self.asked(&["diff-tree", "--stdin", "--root", "-r", "-p", "--full-index", "--no-renames"], &ask.iter().map(|sha| format!("{sha}\n")).collect::<String>())?;
            h.changes.extend(ask.iter().map(|sha| (sha.clone(), String::new())));
            let (mut at, mut index) = ("", "");
            for l in said.lines() {
                match l.split(' ').next().unwrap_or("") {
                    _ if ask.contains(l) => at = l,
                    "" | "@@" | "\\" => {}
                    "index" => index = l,
                    // (of these git shows no lines: what they are says it)
                    "Binary" => h.changes.entry(at.into()).or_default().push_str(index),
                    _ => { let of = h.changes.entry(at.into()).or_default(); of.push_str(l); of.push('\n'); }
                }
            }
        }
        Ok(of.iter().map(|sha| (sha.to_string(), h.changes[*sha].clone())).collect())
    }
    /// the files that one commit has and another does not
    pub fn new_files(&self, base: &str, sha: &str) -> Result<HashSet<String>> {
        let found = self.asked(&["diff-tree", "-r", "--name-only", "--diff-filter=A", "--no-renames", "-z", base, sha], "")?;
        Ok(found.split('\0').filter(|f| !f.is_empty()).map(String::from).collect())
    }
    /// whether a commit that was read changed one of these files
    pub fn touches(&self, base: &str, c: &Commit, files: &HashSet<String>) -> bool {
        self.histories.borrow()[base].commits.get(&c.sha).is_some_and(|n| !n.step.files.is_disjoint(files))
    }

    /// the files in which each of some pairs of trees differ
    fn differ(&self, pairs: &[(&str, &str)]) -> Result<Vec<HashSet<String>>> {
        let heads: Vec<String> = pairs.iter().map(|(a, b)| format!("{a} {b}")).collect();
        if heads.is_empty() {
            return Ok(vec![]);
        }
        let found = self.asked(&["diff-tree", "--stdin", "-r", "--name-only", "--no-renames", "-z"], &(heads.join("\n") + "\n"))?;
        let (mut rest, mut out) = (found.as_str(), vec![]);
        for (i, head) in heads.iter().enumerate() {
            rest = rest.strip_prefix(head.as_str()).ok_or(anyhow!("git in {}: it did not say what differs", self.repo))?.trim_start_matches('\n');
            let mut files = HashSet::new();
            while let Some((file, more)) = rest.split_once('\0').filter(|_| !heads.get(i + 1).is_some_and(|next| rest.starts_with(next.as_str()))) {
                files.insert(file.to_string());
                rest = more;
            }
            out.push(files);
        }
        Ok(out)
    }

    /// The files that some commits changed themselves, each since the commit of a line that it has last: not what a merge
    /// of the line brought, nor what they took back. Of one that has none of the line, what its commits changed.
    fn own(&self, h: &History, of: &[(&str, Option<&Step>)]) -> Result<Vec<HashSet<String>>> {
        let trees: Vec<(&str, &str)> = of.iter().filter_map(|(sha, on)| Some(((*on)?.tree.as_str(), h.commits.get(*sha)?.step.tree.as_str()))).collect();
        let mut since = self.differ(&trees)?.into_iter();
        let all = |sha: &str| h.reach(&[sha]).into_iter().filter_map(|c| h.commits.get(c)).filter(|n| !n.commit.merge).flat_map(|n| n.step.files.clone()).collect();
        Ok(of.iter().map(|(sha, on)| on.and_then(|_| since.next()).unwrap_or_else(|| all(sha))).collect())
    }

    fn left_of(&self, h: &History, line: &[&Step], shas: &[&str]) -> Result<Vec<Open>> {
        let mut out: Vec<Open> = vec![(Left::Nothing, HashSet::new()); shas.len()];
        let Some(newest) = line.first() else { return Ok(vec![(Left::Some, HashSet::new()); shas.len()]) };
        let mut rest: Vec<usize> = (0..shas.len()).filter(|i| h.commits.contains_key(shas[*i])).collect();
        // (git merges nothing that has no commit in common with the base)
        rest.retain(|i| {
            let common = !h.comes_after(shas[*i]).is_empty();
            out[*i].0 = if common { Left::Nothing } else { Left::Conflicts };
            common
        });
        for (i, (clean, open)) in rest.iter().zip(self.would_change(&rest.iter().map(|i| (shas[*i], *newest)).collect::<Vec<_>>())?) {
            out[*i] = (if !clean { Left::Conflicts } else if open.is_empty() { Left::Nothing } else { Left::Some }, open);
        }
        rest.retain(|i| out[*i].0 != Left::Nothing);

        // Where all of it was there at some time since, so was the file of what is left that was changed least often: it
        // is looked for where that was changed, and up to the next time of that where the others were.
        let mut touched: HashMap<&str, Vec<usize>> = HashMap::new();
        line.iter().enumerate().for_each(|(n, s)| s.files.iter().for_each(|f| touched.entry(f).or_default().push(n)));
        let times = |f: &str, from: usize, to: usize| -> &[usize] {
            let all = touched.get(f).map(Vec::as_slice).unwrap_or_default();
            &all[all.partition_point(|n| *n < from)..all.partition_point(|n| *n < to)]
        };
        let later: HashMap<usize, (usize, Option<&Step>)> = rest.iter().map(|i| (*i, h.later(line, shas[*i]))).collect();
        let own = self.own(h, &rest.iter().map(|i| (shas[*i], later[i].1)).collect::<Vec<_>>())?;
        let mut tries: Vec<(usize, usize, usize, &str)> = vec![];
        for (i, own) in rest.iter().zip(&own) {
            let n = later[i].0;
            let open = &out[*i].1;
            // (a file of its own that never was changed since: it is not there)
            if open.iter().any(|f| own.contains(f) && times(f, 0, n).is_empty()) {
                continue;
            }
            // (git says a file by the name it has now, or by one it makes up: what was renamed since is looked for by
            // the names that the work itself has for its files)
            let renamed = !open.is_subset(own);
            let of = [Some(open), renamed.then_some(own)].into_iter().flatten();
            let rare: BTreeSet<_> = of.filter_map(|of| of.iter().map(|f| (times(f, 0, n).len(), f.as_str())).filter(|(times, _)| *times > 0).min()).collect();
            for (_, rare) in rare {
                let at = times(rare, 0, n);
                tries.extend((0..at.len()).rev().take(TRIED).map(|k| (*i, at[k], if k == 0 { 0 } else { at[k - 1] + 1 }, rare)));
            }
        }
        let open = self.would_change(&tries.iter().map(|(i, n, _, _)| (shas[*i], line[*n])).collect::<Vec<_>>())?;
        let mut hits: Vec<(usize, usize)> = vec![];
        let mut more = hits.clone();
        for ((i, n, next, rare), (clean, open)) in tries.iter().zip(&open) {
            if *clean && open.is_empty() {
                hits.push((*i, *n));
            } else if !open.contains(*rare) {
                let at: BTreeSet<usize> = open.iter().flat_map(|f| times(f, *next, *n)).copied().collect();
                more.extend(at.into_iter().rev().take(TRIED).map(|n| (*i, n)));
            }
        }
        more.retain(|(i, _)| !hits.iter().any(|(hit, _)| hit == i));
        let open = self.would_change(&more.iter().map(|(i, n)| (shas[*i], line[*n])).collect::<Vec<_>>())?;
        hits.extend(more.into_iter().zip(open).filter(|(_, (clean, open))| *clean && open.is_empty()).map(|(hit, _)| hit));

        // (work that began beside the line may take something back that came to it later: what it began on is to be
        // there as well)
        let on: Vec<(usize, usize, &str)> = hits.iter().filter(|(i, _)| later[i].1.is_none()).flat_map(|(i, n)| h.comes_after(shas[*i]).into_iter().map(|b| (*i, *n, b))).collect();
        let open = self.would_change(&on.iter().map(|(_, n, b)| (*b, line[*n])).collect::<Vec<_>>())?;
        let not: HashSet<(usize, usize)> = on.iter().zip(open).filter(|(_, (clean, open))| !(*clean && open.is_empty())).map(|((i, n, _), _)| (*i, *n)).collect();
        for (i, _) in hits.iter().filter(|hit| !not.contains(hit)) {
            out[*i] = (Left::Nothing, HashSet::new());
        }
        Ok(out)
    }
}
