//! tickets: the commands of kfk task, and what kfk task ls takes (what kfk task add and
//! kfk task branch take is in task_add.rs and task_branch.rs)
use super::{task_add::AddArgs, task_branch::BranchArgs};
use clap::{Args, Subcommand};

const EX_TASK_LS: &str = "\
Examples:
  kfk task ls -p M-2 -O            # what is still open under M-2
  kfk task ls -s blocked -o o1     # what o1 has that is blocked
  kfk task ls -k milestone -n 5    # the five newest milestones
  kfk task ls -j -n 500            # for a script: more of them, as JSON";

const EX_TASK_SET: &str = "\
Examples:
  kfk task set T-3 class=hard timeout=1800
  kfk task set T-3 spec=@brief.md check='make test'
  kfk task set T-5 deps=T-3,T-4    # T-5 waits for both
  kfk task set M-2 parent=G-1      # the milestone goes under the goal";

/// list tickets
///
/// Those that match, oldest first; of more than --limit, the newest. Each
/// with the ticket it is under, its status, owner and class, the attempts
/// made of those it may have, how long ago it last changed, and its title.
#[cfg_attr(test, derive(Debug, PartialEq))]
#[derive(Args, Default)]
#[command(after_help = EX_TASK_LS, verbatim_doc_comment)]
pub struct LsArgs {
    /// only tickets that this seat owns: o1, o2, ..., or cos
    ///
    /// '' lists the tickets that nobody owns.
    #[arg(short, long, value_name = "SEAT")] pub owner: Option<String>,
    /// only tickets directly under this one (G-1, M-2, T-3)
    #[arg(short, long, value_name = "ID")] pub parent: Option<String>,
    /// todo | running | done | failed | blocked | cancelled
    ///
    /// Only tickets with this status. One that is paused keeps the status
    /// it had.
    #[arg(short, long, verbatim_doc_comment)] pub status: Option<String>,
    /// goal | milestone | task | sub
    ///
    /// Only tickets of this kind.
    #[arg(short, long)] pub kind: Option<String>,
    /// only open tickets: todo, running or blocked
    #[arg(short = 'O', long)] pub open: bool,
    /// the same as --kind milestone (what a stream was)
    #[arg(long, hide = true)] pub streams: bool,
    /// a JSON array of the tickets instead of the table
    ///
    /// In it id, parent and deps are labels, which every command takes;
    /// key is the store's own number of the ticket.
    #[arg(short, long, verbatim_doc_comment)] pub json: bool,
    /// at most this many tickets, the newest
    ///
    /// 0 is taken as 60.
    #[arg(short = 'n', long, default_value_t = 60, value_name = "N")] pub limit: i64,
}

#[cfg_attr(test, derive(Debug, PartialEq))]
#[derive(Subcommand)]
pub enum TaskCmd {
    // (what these say of themselves is said with what they take: AddArgs, LsArgs, BranchArgs)
    Add(Box<AddArgs>),
    Ls(LsArgs),
    /// the ticket, what it holds, its attempts, the last failing check
    ///
    /// Also where its worktree is and on which branch, the last words of its
    /// agent, and its notes.
    #[command(verbatim_doc_comment)]
    Show {
        /// the ticket: G-1, M-2, T-3 or T-3.1 (T3, t3 and 3 are T-3)
        id: String,
        /// one JSON object instead: the ticket, with its attempts as runs
        #[arg(short, long)] json: bool,
    },
    /// change fields of a ticket: key=value ...
    #[command(after_help = EX_TASK_SET)]
    Set {
        /// the ticket: G-1, M-2, T-3 or T-3.1 (T3, t3 and 3 are T-3)
        id: String,
        /// a field and its new value; one or more
        ///
        /// The fields: title spec dod tests eval check repo base class model
        /// effort timeout max_attempts owner deps parent reviews result. A
        /// value is text, or @file for what a file holds, or - for standard
        /// input. deps takes labels (deps=T-3,T-4); parent moves a milestone
        /// under a goal, or a task under a milestone; reviews takes the
        /// ticket a review reads; timeout and max_attempts take a whole
        /// number. No value takes a result off (result=), and lets the
        /// settings decide a timeout or max_attempts again (timeout=).
        #[arg(required = true, value_name = "KEY=VALUE", verbatim_doc_comment)]
        kv: Vec<String>,
    },
    /// append a decision or fact to the ticket
    Note {
        /// the ticket: G-1, M-2, T-3 or T-3.1 (T3, t3 and 3 are T-3)
        id: String,
        /// what to record; kfk task show lists the notes of a ticket
        text: String,
    },
    Branch(BranchArgs),
    /// mark done; kfk runs its check first and refuses a failure
    ///
    /// The check runs in the repository of the ticket, not in the worktree a
    /// task was worked in: what was done there is seen once its branch is in
    /// the checkout of the repository. Where the ticket has no repository, or
    /// it is not there, the check runs in the directory kfk is called from. A
    /// ticket that has no check is marked done unchecked. Exit status 3 when
    /// the check fails. Refused while kfk is running the ticket; refused while
    /// tickets beneath it are open, unless --force.
    #[command(verbatim_doc_comment)]
    Done {
        /// the ticket: G-1, M-2, T-3 or T-3.1 (T3, t3 and 3 are T-3)
        id: String,
        /// what was delivered, kept on the ticket as its result
        ///
        /// Without it the ticket keeps the result it has.
        #[arg(short, long, value_name = "TEXT")] result: Option<String>,
        /// close it although tickets beneath it are still open
        ///
        /// Its check decides all the same. What is left open beneath it is
        /// then nobody's work: kfk exec neither runs nor counts it.
        #[arg(short, long, verbatim_doc_comment)] force: bool,
    },
    /// mark failed, with the reason
    Fail {
        /// the ticket: G-1, M-2, T-3 or T-3.1 (T3, t3 and 3 are T-3)
        id: String,
        /// the reason, kept on the ticket as its result
        ///
        /// Without it the ticket keeps the result it has.
        #[arg(short, long, value_name = "TEXT")] result: Option<String>,
    },
    /// mark blocked: it waits on something outside kfk (the owner)
    Block {
        /// the ticket: G-1, M-2, T-3 or T-3.1 (T3, t3 and 3 are T-3)
        id: String,
        /// what it waits for, kept on the ticket as its result
        ///
        /// One that says `needs owner` puts the ticket under Needs you in
        /// the web view and in kfk status. Without it the ticket keeps the
        /// result it has.
        #[arg(short, long, value_name = "TEXT", verbatim_doc_comment)] result: Option<String>,
    },
    /// drop the ticket and what is todo or blocked beneath it
    ///
    /// A task that is running is not stopped: one beneath the ticket stays
    /// running, and the agent of a ticket that was itself running works on.
    /// kfk task pause <id> --stop stops the agents first.
    #[command(verbatim_doc_comment)]
    Cancel {
        /// the ticket: G-1, M-2, T-3 or T-3.1 (T3, t3 and 3 are T-3)
        id: String,
        /// the reason, kept on the ticket as its result
        ///
        /// Without it the ticket keeps the result it has.
        #[arg(short, long, value_name = "TEXT")] result: Option<String>,
    },
    /// put a ticket back to todo
    ///
    /// Its attempts are counted from none again.
    Reopen {
        /// the ticket: G-1, M-2, T-3 or T-3.1 (T3, t3 and 3 are T-3)
        id: String,
    },
    /// give the task another worktree, with a branch of its own
    ///
    /// For when the one it has cannot be worked in; that one stays as it is.
    /// The next attempt of the task makes the new one (kfk task reopen <id>).
    /// Open tasks that start from its branch then start from the new one,
    /// unless they have begun already. Refused for a worktree that is whole,
    /// for a task that is done or cancelled, and while an attempt of the task
    /// is running.
    #[command(verbatim_doc_comment)]
    NewWorktree {
        /// the task or sub task: T-3 or T-3.1 (T3, t3 and 3 are T-3)
        id: String,
    },
    /// hold a ticket and everything beneath it
    ///
    /// Nothing there starts until kfk task resume <id>. With agents at work
    /// there, kfk names them and changes nothing: say --stop or --finish.
    #[command(verbatim_doc_comment)]
    Pause {
        /// the ticket: G-1, M-2, T-3 or T-3.1 (T3, t3 and 3 are T-3)
        id: String,
        /// stop the agents at work there now; their attempts do not count
        #[arg(short, long, conflicts_with = "finish")] stop: bool,
        /// let them finish the attempts they are on; nothing new starts
        #[arg(short = 'F', long)] finish: bool,
    },
    /// release a paused ticket; a waiting `kfk exec` carries on
    Resume {
        /// the ticket: G-1, M-2, T-3 or T-3.1 (T3, t3 and 3 are T-3)
        id: String,
    },
}
