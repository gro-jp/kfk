//! what git's logs of the branches say: on which of them a commit was made, and where each has been
use crate::history::Key;
use std::collections::{HashMap, HashSet};

/// what the logs are asked for: which one and when, the commit, when it was written, by whom and its subject, and how
/// the branch came to it
pub const FORMAT: &str = "--format=%gD%x1f%H%x1f%at%x1f%ae %s%x1f%gs";

/// (The log of a task's worktree is taken for one of the task's branch: an agent may have left that.)
#[derive(Default)]
pub struct Logs {
    made: HashMap<Key, Vec<(String, f64)>>,
    amended: HashMap<Key, Vec<(String, f64, Key)>>,
    places: HashMap<String, Vec<String>>,
}

impl Logs {
    /// from the lines git prints, newest first
    pub fn read(lines: &[String]) -> Logs {
        let mut out = Logs::default();
        let mut last: HashMap<&str, Key> = HashMap::new();
        for line in lines.iter().rev() {
            let [log, sha, written, who, how] = line.splitn(5, '\x1f').collect::<Vec<_>>()[..] else { continue };
            let Some((log, at)) = log.strip_suffix('}').and_then(|l| l.rsplit_once("@{")) else { continue };
            let task = log.strip_prefix("worktrees/").and_then(|l| l.strip_suffix("/HEAD"));
            let Some(branch) = log.strip_prefix("refs/heads/").map(String::from).or(task.map(|t| format!("kfk/{t}"))) else { continue };
            let (key, when) = (format!("{written} {who}"), at.parse().unwrap_or(0.0));
            match how.split(':').next().unwrap_or("") {
                // (one that takes over a commit of somebody's says so by when it was written: `git commit -C`)
                "commit" | "commit (initial)" | "revert" if written == at => out.made.entry(key.clone()).or_default().push((branch.clone(), when)),
                "commit (amend)" | "rebase (reword)" | "rebase (squash)" | "rebase (fixup)" => {
                    if let Some(was) = last.get(log).filter(|was| **was != key) {
                        out.amended.entry(key.clone()).or_default().push((branch.clone(), when, was.clone()));
                    }
                }
                // (it came with the log of the branch it was copied from)
                "Branch" if how.starts_with("Branch: copied") => out.forget(&branch),
                _ => {}
            }
            last.insert(log, key);
            out.places.entry(branch).or_default().push(sha.to_string());
        }
        out
    }
    fn forget(&mut self, branch: &str) {
        self.made.values_mut().for_each(|all| all.retain(|m| m.0 != branch));
        self.amended.values_mut().for_each(|all| all.retain(|m| m.0 != branch));
        self.places.remove(branch);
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
    /// every commit that a branch has been at
    pub fn places(&self, branch: &str) -> &[String] {
        self.places.get(branch).map(Vec::as_slice).unwrap_or_default()
    }
    pub fn all_places(&self) -> HashSet<&str> {
        self.places.values().flatten().map(String::as_str).collect()
    }
}
