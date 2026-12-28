//! At which commit the branch of a task began: noted where kfk makes it. No record is safe, and a wrong one is not, so
//! it is taken off before the branch is made anew, and git's own log of the branch, where there is one, has the last
//! word.
use crate::left::known_by;
use crate::prelude::*;
use kfk_store::Start;

/// the commit that a name stands for
pub(crate) fn commit_at(top: &str, rev: &str) -> Option<String> {
    git_says(top, &["rev-parse", "--verify", "--quiet", &format!("{rev}^{{commit}}")])
}

/// A branch of the task's was to be made at a commit (none where it was not to be made, or nobody knows at which). It
/// is on record where it was: another git may have made it in the meantime, and a hook of the repository's may have
/// committed on it.
pub fn note_start(s: &Store, t: &Task, top: &str, branch: &str, sha: Option<String>) -> Result<()> {
    let Some(sha) = sha else { return Ok(()) };
    if began(top, branch).or_else(|| commit_at(top, &format!("refs/heads/{branch}"))).is_some_and(|at| at == sha) {
        s.start_put(&Start { task: t.id, repo: known_by(top)?, branch: branch.into(), sha, at: now() })?;
    }
    Ok(())
}

/// Where a branch of the task's began, by the record. None where git's log of the branch says otherwise: then somebody
/// else made the branch anew.
pub fn start_of(s: &Store, t: &Task, top: &str, branch: &str) -> Result<Option<Start>> {
    let repo = known_by(top)?;
    let found = s.starts_of(t.id)?.into_iter().find(|b| b.repo == repo && b.branch == branch);
    Ok(found.filter(|b| began(top, branch).is_none_or(|at| at == b.sha)))
}

/// what is on record of a branch that is to be made, or that was made anew by somebody else, is of an earlier one
pub(crate) fn forget_start(s: &Store, t: &Task, top: &str, branch: &str) -> Result<()> {
    if !has_branch(top, branch)? || start_of(s, t, top, branch)?.is_none() {
        s.start_drop(t.id, &known_by(top)?, branch)?;
    }
    Ok(())
}
