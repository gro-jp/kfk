//! The branch that a milestone's work was integrated on is put on record by whoever integrated it. Until it was, kfk
//! knows it only as words in the milestone's result.
use crate::left::{found_at, known_by, lands_on, missing, places, there, Place};
use crate::prelude::*;
use kfk_store::Landing;
use std::path::Path;

/// what is said when a branch is put on record or taken off it, and what looks wrong with it beside that
#[derive(Debug, Clone, PartialEq)]
pub struct OnRecord {
    pub said: String,
    pub notes: Vec<String>,
}

/// where a branch on record stands now
#[derive(Debug, Clone, PartialEq)]
pub enum Since {
    There,
    Moved(String),
    Gone,
}

/// the commit a branch of the repository is at; none where it has no branch of exactly that name
fn tip(repo: &str, branch: &str) -> Result<Option<String>> {
    // (a name with a `*` in it, or that other names begin with, brings other branches: they are passed over)
    let of = format!("refs/heads/{branch}");
    let (code, tips, said) = git_ran("git", repo, &["for-each-ref", "--format=%(objectname) %(refname)", &of])?;
    (code == Some(0)).then(|| tips.lines().filter_map(|l| l.split_once(' ')).find(|(_, name)| *name == of).map(|(sha, _)| sha.to_string())).ok_or(anyhow!("git could not say which branches {repo} has: {}", why(&said)))
}

/// What became of a branch since it was put on record. (Asked in the git directory: a worktree may be gone by now.)
pub fn since(l: &Landing) -> Result<Since> {
    Ok(match tip(&l.repo, &l.branch)? {
        Some(sha) if sha == l.sha => Since::There,
        Some(sha) => Since::Moved(sha.chars().take(7).collect()),
        None => Since::Gone,
    })
}

/// the command that puts the branch of a milestone on record in a repository
pub fn to_record(label: &str, branch: &str, top: &str) -> String {
    format!("kfk task branch {label} {branch} --repo {top}")
}

/// The commands that put the branches of a milestone on record: one for each repository in which its tasks left commits
/// to integrate; none where they left none.
pub fn branches_to_record(s: &Store, m: &Task) -> Result<Vec<String>> {
    let below = s.descendants(m.id)?;
    Ok(places(s, m, &below)?.iter().map(|p| to_record(&m.label, "<branch>", &p.top)).collect())
}

/// Puts on record that the work of milestone `m` in a repository (the one in `dir`, or the milestone's own) was
/// integrated on that branch, as it is now. An empty name takes a branch off the record.
pub fn branch_on_record(s: &Store, m: &Task, branch: &str, dir: Option<&str>) -> Result<OnRecord> {
    let (l, branch) = (&m.label, branch.trim());
    if m.kind != "milestone" {
        return Err(anyhow!("{l} is a {}: a branch is put on record for a milestone", m.kind_name()));
    }
    if branch.is_empty() {
        return off_record(s, m, dir);
    }
    if m.status == "cancelled" {
        return Err(anyhow!("{l} was cancelled: kfk task reopen {l} first"));
    }
    let top = match dir {
        Some(d) if !Path::new(d).is_dir() => return Err(anyhow!("there is no directory {d}")),
        Some(d) => toplevel(d)?.ok_or(anyhow!("{d} is in no git repository"))?,
        None => match repository(s, m)? {
            Some(top) => top,
            None => return Err(nowhere(l, &branches_to_record(s, m)?)),
        },
    };
    let (repo, sha) = (known_by(&top)?, tip(&top, branch)?.ok_or(anyhow!("{top} has no branch {branch} (git -C {top} branch lists them)"))?);
    let lands = lands_on(s, m, &repo);
    if lands.iter().any(|b| b == branch) {
        return Err(anyhow!("{branch} is what the work lands on, so there is nothing to put on record: go on with kfk task done {l}, or integrate on a branch of its own and record that"));
    }
    let now = Landing { task: m.id, top: found_at(&repo, &top), repo, branch: branch.into(), sha, at: now() };
    s.landing_put(&now)?;
    Ok(OnRecord { said: format!("{l}: {branch} at {} in {} is on record", now.commit(), now.top), notes: doubts_about(s, m, &now, &lands)? })
}

/// a milestone that is in no repository itself: its tasks may have worked in some all the same
fn nowhere(l: &str, commands: &[String]) -> anyhow::Error {
    match commands {
        [] => anyhow!("{l} works in no git repository, so it has no branch to put on record: go on with kfk task done {l} (work in another repository: --repo <dir>)"),
        some => anyhow!("{l} itself is in no git repository, and its tasks left commits in others: {}", some.join("; ")),
    }
}

/// a branch that was on record is not any longer: the one in `dir`, or the only one there is
fn off_record(s: &Store, m: &Task, dir: Option<&str>) -> Result<OnRecord> {
    let all = s.landings_of(m.id)?;
    // (one whose repository is not there any more is named by where it was)
    let is = |l: &&Landing| dir.is_none_or(|d| l.top == d || toplevel(d).ok().flatten().and_then(|t| known_by(&t).ok()).is_some_and(|k| k == l.repo));
    let mut found = all.iter().filter(is);
    match (found.next(), found.next()) {
        (Some(one), None) => {
            s.landing_drop(one)?;
            Ok(OnRecord { said: format!("{}: {} in {} is on record no longer", m.label, one.branch, one.top), notes: vec![] })
        }
        (None, _) => Err(anyhow!("{} has no branch on record{}", m.label, dir.map(|d| format!(" in {d}")).unwrap_or_default())),
        _ => Err(anyhow!("{} has a branch on record in {} repositories: say which one (--repo <dir>): {}", m.label, all.len(), all.iter().map(|l| l.top.as_str()).collect::<Vec<_>>().join(", "))),
    }
}

/// What looks wrong with a branch that was just put on record: that nothing is on it, tasks whose commits it does not
/// hold, and tasks that left commits in a repository without a branch on record.
fn doubts_about(s: &Store, m: &Task, l: &Landing, lands: &[String]) -> Result<Vec<String>> {
    let (below, mut notes) = (s.descendants(m.id)?, vec![]);
    let known: Vec<String> = s.landings_of(m.id)?.into_iter().map(|l| l.repo).collect();
    let main = there(&l.repo, lands);
    let args: Vec<&str> = ["rev-list", "--count", &l.sha, "--not"].into_iter().chain(main.iter().map(String::as_str)).collect();
    if !main.is_empty() && git_says(&l.repo, &args).as_deref() == Some("0") {
        notes.push(format!("{} holds no commit that is not in {} already: was the work integrated on it?", l.branch, main[0].trim_start_matches("refs/heads/").trim_start_matches("refs/remotes/")));
    }
    for p in places(s, m, &below)? {
        let Place { repo, top, tasks } = &p;
        if *repo == l.repo {
            let out = missing(&p, &l.sha);
            if !out.is_empty() {
                notes.push(format!("{} does not hold every commit of {}: merge what belongs to the work and put the branch on record again (nothing is missing after a rebase or a squash, or where the work was done another way)", l.branch, kfk_store::some_labels(&out)));
            }
        } else if !known.contains(repo) {
            notes.push(format!("{} left commits in {top}, where no branch is on record: {}", kfk_store::some_labels(tasks), to_record(&m.label, "<branch>", top)));
        }
    }
    Ok(notes)
}
