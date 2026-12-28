//! The branch that a milestone's work was integrated on is put on record by whoever integrated it. Until it was, kfk
//! knows it only as words in the milestone's result.
use crate::prelude::*;
use kfk_store::Landing;
use std::collections::BTreeSet;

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
fn tip(top: &str, branch: &str) -> Result<Option<String>> {
    // (a name with a `*` in it, or that other names begin with, brings other branches: they are passed over)
    let of = format!("refs/heads/{branch}");
    let (code, tips, said) = git_ran("git", top, &["for-each-ref", "--format=%(objectname) %(refname)", &of])?;
    (code == Some(0)).then(|| tips.lines().filter_map(|l| l.split_once(' ')).find(|(_, name)| *name == of).map(|(sha, _)| sha.to_string())).ok_or(anyhow!("git could not say which branches {top} has: {}", why(&said)))
}

/// What became of a branch since it was put on record. (Asked in the git directory: a worktree may be gone by now.)
pub fn since(l: &Landing) -> Result<Since> {
    Ok(match tip(&l.repo, &l.branch)? {
        Some(sha) if sha == l.sha => Since::There,
        Some(sha) => Since::Moved(sha.chars().take(7).collect()),
        None => Since::Gone,
    })
}

/// what a repository is known by, whichever of its worktrees it is asked in
fn known_by(top: &str) -> Result<String> {
    Ok(fs::canonicalize(common_dir(top)?)?.to_string_lossy().into_owned())
}

/// where a person finds that repository: its main checkout, and not the worktree somebody integrated in, which is
/// removed one day. Where it has none (its git directory is no `.git`), the worktree all the same.
fn found_at(repo: &str, top: &str) -> String {
    repo.strip_suffix("/.git").unwrap_or(top).to_string()
}

/// the branches that the milestone's work goes to in the end, and is not integrated on: the one it starts from, and the
/// repository's main one
fn lands_on(m: &Task, top: &str) -> Vec<String> {
    let default = git_says(top, &["symbolic-ref", "--short", "refs/remotes/origin/HEAD"]).unwrap_or_default();
    [m.base.as_str(), &default, "main", "master"].iter().map(|b| b.strip_prefix("origin/").unwrap_or(b).to_string()).collect()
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
        Some(d) if !std::path::Path::new(d).is_dir() => return Err(anyhow!("there is no directory {d}")),
        Some(d) => toplevel(d)?.ok_or(anyhow!("{d} is in no git repository"))?,
        None => repository(s, m)?.ok_or(anyhow!("{l} works in no git repository, so it has no branch to put on record: go on with kfk task done {l} (work in another repository: --repo <dir>)"))?,
    };
    let sha = tip(&top, branch)?.ok_or(anyhow!("{top} has no branch {branch} (git -C {top} branch lists them)"))?;
    if lands_on(m, &top).iter().any(|b| b == branch) {
        return Err(anyhow!("{branch} is what the work lands on, so there is nothing to put on record: go on with kfk task done {l}, or integrate on a branch of its own and record that"));
    }
    let repo = known_by(&top)?;
    let now = Landing { task: m.id, top: found_at(&repo, &top), repo, branch: branch.into(), sha, at: now() };
    s.landing_put(&now)?;
    Ok(OnRecord { said: format!("{l}: {branch} at {} in {} is on record", now.commit(), now.top), notes: doubts_about(s, m, &now)? })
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

/// some labels in a line: the first ten, and how many more
fn named(tasks: &[&Task]) -> String {
    let more = tasks.len().saturating_sub(10);
    let first = tasks.iter().take(10).map(|t| t.label.as_str()).collect::<Vec<_>>().join(", ");
    if more == 0 { first } else { format!("{first} and {more} more") }
}

/// What looks wrong with a branch that was just put on record: tasks whose commits it does not hold, and tasks that
/// worked in a repository without one.
fn doubts_about(s: &Store, m: &Task, on: &Landing) -> Result<Vec<String>> {
    let below = s.descendants(m.id)?;
    let done: Vec<&Task> = below.iter().filter(|t| t.status == "done" && !t.repo.is_empty()).collect();
    let mut notes = vec![];
    // (asked once for all of them, however many tasks the milestone has)
    let left = git_says(&on.top, &["for-each-ref", "--format=%(refname:lstrip=2)", &format!("--no-merged={}", on.sha), "refs/heads/kfk/"]).unwrap_or_default();
    let left: BTreeSet<&str> = left.lines().collect();
    let out: Vec<&Task> = done.iter().filter(|t| left.contains(branch_of(t, t.tree).as_str())).copied().collect();
    if !out.is_empty() {
        notes.push(format!("{} does not hold every commit of {}: merge what is missing and put the branch on record again (after a rebase or a squash it is as it should be)", on.branch, named(&out)));
    }
    let known: BTreeSet<String> = s.landings_of(m.id)?.into_iter().map(|l| l.repo).collect();
    let places: BTreeSet<&str> = done.iter().map(|t| t.repo.as_str()).collect();
    for place in places {
        // (a directory that is gone, or a plain one, has no branch to ask for)
        let Some(top) = toplevel(place).ok().flatten().filter(|t| known_by(t).is_ok_and(|k| !known.contains(&k))) else { continue };
        let there: Vec<&Task> = done.iter().filter(|t| t.repo == place).copied().collect();
        notes.push(format!("{} worked in {top}, where no branch is on record: kfk task branch {} <branch> --repo {top}", named(&there), m.label));
    }
    Ok(notes)
}

/// whether any of these tickets names a git repository: then there is a branch to integrate on
pub fn in_a_repository<'a>(tickets: impl Iterator<Item = &'a Task>) -> bool {
    let places: BTreeSet<&str> = tickets.map(|t| t.repo.as_str()).filter(|r| !r.is_empty()).collect();
    places.into_iter().any(|r| toplevel(r).is_ok_and(|top| top.is_some()))
}
