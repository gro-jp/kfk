//! what of the finished work is to go to its repositories: kfk land
use clap::Args;

const EX_LAND: &str = "\
Examples:
  kfk land          # every finished milestone whose work is not in main yet
  kfk land M-12     # one of them, with the commits a push would send";

/// which finished work is ready to go to the main branch
///
/// For every milestone with a branch on record (kfk task branch), by
/// repository, how its work stands towards the main branch of origin:
///
///   ready      done, and every commit is its own
///   held       done, and something is for you to look at first: commits from
///              before its tasks began, or work of another milestone that is
///              not to land yet
///   not yet    not done, paused, dropped, or changed since
///   no remote  there is no origin to send it to
///   in main    nothing of it is left to land
///
/// Then the milestones with nothing left to do whose work is in no main
/// branch and which have no branch on record, each with the command that puts
/// it there. The main branch is looked at as it was fetched last: kfk fetches
/// nothing, sends nothing and changes no repository.
#[cfg_attr(test, derive(Debug, PartialEq))]
#[derive(Args)]
#[command(after_help = EX_LAND, verbatim_doc_comment)]
pub struct LandArgs {
    /// one milestone: M-2 (M2 and m2 are M-2)
    pub id: Option<String>,
    /// as JSON
    #[arg(short, long)] pub json: bool,
}
