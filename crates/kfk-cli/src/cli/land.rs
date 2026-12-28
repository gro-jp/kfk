//! what of the finished work is to go to its repositories: kfk land
use clap::Args;

const EX_LAND: &str = "\
Examples:
  kfk land          # the finished milestones whose work is not in main yet
  kfk land M-12     # one of them, with the commits a push would send
  kfk land --all    # the older ones without a branch on record as well
  kfk land --github # what GitHub has of them, as the login land_as names";

/// which finished work is ready to go to the main branch
///
/// For every milestone with a branch on record (kfk task branch), by
/// repository, how its work stands towards the main branch of origin:
///
///   ready      done, and its tasks made every commit
///   held       done, and something is for you to look at first: a commit that
///              none of its tasks made, or work that is not on the branch
///   not yet    not done, paused, dropped, or changed since
///   no remote  there is no origin to send it to
///   in main    nothing of it is left to land
///
/// Then the finished milestones whose work is in no main branch and which
/// have no branch on record, each with the command that puts it there. Those
/// finished before kfk noted where the branches of tasks begin are only counted;
/// --all lists them too. Many of them may have landed: work that was changed
/// on its way into the main branch looks like work that never got there.
///
/// The main branch is looked at as it was fetched last: kfk fetches nothing,
/// sends nothing and changes no repository.
///
/// The setting land_as says as whom the work of a repository is to go to
/// GitHub, and what stays out: kfk config land_as 'acme=me acme/secret=no'.
/// Each repository is then listed with it. With --github kfk also asks GitHub,
/// through gh and as that login, whether the branch is there and has a pull
/// request (in review: one is open). It only asks.
#[cfg_attr(test, derive(Debug, PartialEq))]
#[derive(Args)]
#[command(after_help = EX_LAND, verbatim_doc_comment)]
pub struct LandArgs {
    /// one milestone: M-2 (M2 and m2 are M-2)
    pub id: Option<String>,
    /// the older milestones without a branch on record as well
    #[arg(short, long, conflicts_with = "id")] pub all: bool,
    /// ask GitHub as well, as the login that land_as names
    #[arg(short, long)] pub github: bool,
    /// as JSON
    #[arg(short, long)] pub json: bool,
}
