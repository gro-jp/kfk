//! running tickets: kfk run, kfk exec, kfk wait
use clap::Args;

const EX_EXEC: &str = "\
Examples:
  kfk exec M-2         # every todo task under M-2, then the summary
  kfk exec M-2 -j 2    # two at a time
  kfk exec G-1 -d      # start it and return at once";

/// run one task or sub task: an agent per attempt, the check decides
///
/// Until it settles: after each attempt its check, and after a failure the
/// next attempt, one rung up the ladder of its class. Then its attempts and
/// how it ended. Exit status 0 when it is done, 3 when it is not.
///
/// A task that is todo, blocked or failed is run; a failed one begins at
/// the first rung again. Refused, with exit status 1, for a task that is
/// paused, running, done or cancelled, and for one that lacks a spec, a
/// definition of done or a check.
///
/// A goal, a milestone and a task that holds sub tasks are not run: kfk exec
/// runs what they hold.
#[cfg_attr(test, derive(Debug, PartialEq))]
#[derive(Args)]
#[command(verbatim_doc_comment)]
pub struct RunArgs {
    /// the task or sub task: T-3 or T-3.1 (T3, t3 and 3 are T-3)
    pub id: String,
    /// start it and return at once; kfk wait <id> waits for it
    #[arg(short, long)] pub detach: bool,
}

/// run every todo task under a ticket, in dependency order, in parallel
///
/// Every task and sub task beneath it that is todo, each as soon as what it
/// depends on is done; work that is paused is waited for. A task that is
/// blocked or failed is left as it is: kfk run <id> runs it, kfk task reopen
/// <id> makes it todo again. Then one line per task and the count. Exit
/// status 0 when all of it is done, 3 when not.
///
/// Refused while one of them lacks a spec, a definition of done or a check.
#[cfg_attr(test, derive(Debug, PartialEq))]
#[derive(Args)]
#[command(after_help = EX_EXEC, verbatim_doc_comment)]
pub struct ExecArgs {
    /// the ticket: G-1, M-2, or a task that holds sub tasks (T-3)
    pub id: String,
    /// how many of its tasks run at once, 1 or more
    ///
    /// Default: as many as the setting max_agents (8), which bounds the
    /// agents of all commands together. With --jobs, a task whose check
    /// only waits (exit status 75) holds one of the places; without it,
    /// it holds none.
    #[arg(short, long, value_name = "N", verbatim_doc_comment)] pub jobs: Option<usize>,
    /// start it and return at once; kfk task ls -p <id> follows it
    #[arg(short, long)] pub detach: bool,
}

/// block until a task settles
///
/// Then its attempts and how it ended, as kfk run says them. Exit status 0
/// when it is done, 3 when it is not. A ticket that is not running is
/// answered for at once.
#[cfg_attr(test, derive(Debug, PartialEq))]
#[derive(Args)]
#[command(verbatim_doc_comment)]
pub struct WaitArgs {
    /// the task or sub task: T-3 or T-3.1 (T3, t3 and 3 are T-3)
    pub id: String,
}
