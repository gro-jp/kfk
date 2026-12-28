//! the branch a milestone was integrated on: kfk task branch
use clap::Args;

const EX_TASK_BRANCH: &str = "\
Examples:
  kfk task branch M-12 feat/currency
  kfk task branch M-12 feat/currency-api -r ../api    # in a second repository
  kfk task branch M-12 ''                             # take it off again";

/// put on record on which branch a milestone was integrated
///
/// The branch, and the commit it is at now: what is committed on it later is
/// not on record until this is said again. One branch in each repository;
/// said again, the new one takes the place of the old. kfk names tasks that
/// are done and whose commits the branch does not hold, and tasks that worked
/// in a repository without a branch on record. Nothing is pushed.
#[cfg_attr(test, derive(Debug, PartialEq))]
#[derive(Args)]
#[command(after_help = EX_TASK_BRANCH, verbatim_doc_comment)]
pub struct BranchArgs {
    /// the milestone: M-2 (M2 and m2 are M-2)
    pub id: String,
    /// a branch of its repository; '' takes the one on record off
    pub branch: String,
    /// the repository, where it is not the milestone's own
    #[arg(short, long, value_name = "DIR")] pub repo: Option<String>,
}
