//! what git's logs of the branches say: on which of them a commit was made, and where each has been
use crate::history::Key;
use std::collections::{HashMap, HashSet};

/// what the logs are asked for: which one and when, the commit and what it comes after, when it was written, by whom and
/// its subject, and how the branch came to it
pub const FORMAT: &str = "--format=%gD%x1f%H%x1f%P%x1f%at%x1f%ae %s%x1f%gs";

/// (The log of a task's worktree is taken for one of the task's branch: an agent may have left that.)
#[derive(Default)]
pub struct Logs {
    made: HashMap<Key, Vec<(String, f64)>>,
    amended: HashMap<Key, Vec<(String, f64, Key)>>,
    places: HashMap<String, Vec<String>>,
    began: HashMap<String, String>,
    renamed: HashMap<String, String>,
}

impl Logs {
    /// from the lines git prints, newest first
    pub fn read(lines: &[String]) -> Logs {
        let mut out = Logs::default();
        let mut last: HashMap<&str, (&str, Key)> = HashMap::new();
        for line in lines.iter().rev() {
            let [log, sha, after, written, who, how] = line.splitn(6, '\x1f').collect::<Vec<_>>()[..] else { continue };
            let Some((log, at)) = log.strip_suffix('}').and_then(|l| l.rsplit_once("@{")) else { continue };
            let task = log.strip_prefix("worktrees/").and_then(|l| l.strip_suffix("/HEAD"));
            let Some(branch) = log.strip_prefix("refs/heads/").map(String::from).or(task.map(|t| format!("kfk/{t}"))) else { continue };
            let (key, when) = (format!("{written} {who}"), at.parse().unwrap_or(0.0));
            match how.split(':').next().unwrap_or("") {
                // (one that takes over a commit of somebody's says so by when it was written: `git commit -C`)
                "commit" | "commit (initial)" | "revert" if written == at => out.made.entry(key.clone()).or_default().push((branch.clone(), when)),
                "commit (amend)" | "rebase (reword)" | "rebase (squash)" | "rebase (fixup)" => {
                    // (a rebase notes a commit that it picks to be reworded as well: that comes after the one before)
                    let author = |key: &str| key.splitn(3, ' ').take(2).map(String::from).collect::<Vec<_>>();
                    if let Some((_, was)) = last.get(log).filter(|(sha, was)| *was != key && !after.contains(sha) && (written == at || author(was) == author(&key))) {
                        out.amended.entry(key.clone()).or_default().push((branch.clone(), when, was.clone()));
                    }
                }
                // (it came with the log of the branch it was copied from)
                "Branch" if how.starts_with("Branch: copied") => out.forget(&branch),
                // (its log goes along: until then it was the other one)
                "Branch" => {
                    let old = how.strip_prefix("Branch: renamed refs/heads/").and_then(|h| h.split_once(" to "));
                    old.into_iter().for_each(|(old, _)| out.was_called(&branch, old));
                }
                "branch" if how.starts_with("branch: Created from") => { out.began.insert(branch.clone(), sha.to_string()); }
                _ => {}
            }
            last.insert(log, (sha, key));
            out.places.entry(branch).or_default().push(sha.to_string());
        }
        out
    }
    fn forget(&mut self, branch: &str) {
        self.made.values_mut().for_each(|all| all.retain(|m| m.0 != branch));
        self.amended.values_mut().for_each(|all| all.retain(|m| m.0 != branch));
        self.places.remove(branch);
    }
    fn was_called(&mut self, now: &str, old: &str) {
        self.made.values_mut().flatten().filter(|m| m.0 == now).for_each(|m| m.0 = old.into());
        self.amended.values_mut().flatten().filter(|m| m.0 == now).for_each(|m| m.0 = old.into());
        let places = self.places(now).to_vec();
        self.places.entry(old.into()).or_default().extend(places);
        if let Some(began) = self.began.get(now).cloned() {
            self.began.insert(old.into(), began);
        }
        self.renamed.insert(old.into(), now.into());
    }

    /// the branches a commit was made on, and when
    pub fn made(&self, key: &str) -> &[(String, f64)] {
        self.made.get(key).map(Vec::as_slice).unwrap_or_default()
    }
    /// what it was before it was amended, and the branch and time of that
    pub fn amended(&self, key: &str) -> &[(String, f64, Key)] {
        self.amended.get(key).map(Vec::as_slice).unwrap_or_default()
    }
    /// whether a log says who made it
    pub fn knows(&self, key: &str) -> bool {
        !self.made(key).is_empty() || !self.amended(key).is_empty()
    }
    /// every commit that a branch has been at, the one it began at first
    pub fn places(&self, branch: &str) -> &[String] {
        self.places.get(branch).map(Vec::as_slice).unwrap_or_default()
    }
    /// the commit it was made at, where the log goes back to that
    pub fn began(&self, branch: &str) -> Option<&str> {
        self.began.get(branch).map(String::as_str)
    }
    /// what a branch is called now that was renamed
    pub fn renamed(&self, branch: &str) -> Option<&str> {
        self.renamed.get(branch).map(String::as_str)
    }
    pub fn all_places(&self) -> HashSet<&str> {
        self.places.values().flatten().map(String::as_str).collect()
    }
}
