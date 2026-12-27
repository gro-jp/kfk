//! seats and nodes on accounts: kfk swap, kfk seat, kfk orch, kfk as
use clap::{Args, Subcommand};

const EX_SWAP: &str = "\
Examples:
  kfk swap cos        # cos moves to the account that suits it best now
  kfk swap o1 3       # o1 moves to slot 3, is pinned there, and restarts
  kfk swap o1 3 -n    # the same, at its next start";

const EX_AS: &str = "\
Examples:
  kfk as 2 claude                 # Claude Code, on the account in slot 2
  kfk as o1 claude -p 'say hi'    # one prompt, on the account o1 is on";

/// move a node to another account; its session is kept
///
/// A node that is running is restarted on the new account and resumes its
/// session, unless --no-restart. A slot that is named pins the seat there:
/// kfk leaves it on that account while the account has room for it, and
/// moves it when the account is full (kfk seat auto takes the pin off).
#[cfg_attr(test, derive(Debug, PartialEq))]
#[derive(Args)]
#[command(after_help = EX_SWAP, verbatim_doc_comment)]
pub struct SwapArgs {
    /// the seat of the node: cos, or an orchestrator (o1, o2, ...)
    pub seat: String,
    /// the slot to move it to, and pin it on; none: the best other account
    ///
    /// Without a slot every account is asked about the node's model
    /// (answers younger than the setting probe_fresh_s (600), in seconds,
    /// are taken as they are), and the node goes to the best account
    /// that is not the one it is on: one that answered with room and has
    /// no other node on it first, then one with fewer other nodes, then
    /// one with more room (docs/accounts.md). The pin is taken off as it
    /// moves; when no other account will do, nothing changes. A slot
    /// that is named must hold an account that is on, with its token
    /// (kfk accounts).
    #[arg(verbatim_doc_comment)]
    pub slot: Option<i64>,
    /// leave a running node as it is: it moves at its next start
    ///
    /// That is any start: yours, or diwan's. diwan also starts it there
    /// when it is at a usage limit on the account it runs on.
    #[arg(short, long, verbatim_doc_comment)] pub no_restart: bool,
}

#[cfg_attr(test, derive(Debug, PartialEq))]
#[derive(Subcommand)]
pub enum SeatCmd {
    /// seats and their accounts
    ///
    /// Each seat with the state of its node, its slot and account (`pinned`
    /// beside a slot its owner named), the usage of that account, its model
    /// and effort, its context size, and how long ago it was last started or
    /// put on its slot.
    #[command(verbatim_doc_comment)]
    Ls,
    /// put a seat on a slot and pin it there; takes effect at its next start
    ///
    /// kfk leaves a pinned seat on its account while the account has room
    /// for it (kfk seat auto takes the pin off). Then the seats are listed.
    /// (kfk swap moves a node that is running.) A node that runs on another
    /// account goes there when diwan finds it at a usage limit where it
    /// runs, if the slot still has room for it then.
    #[command(verbatim_doc_comment)]
    Set {
        /// the seat: cos, or an orchestrator (o1, o2, ...)
        seat: String,
        /// the slot to put it on: an account that is on, with its token
        ///
        /// See kfk accounts. A slot that is turned off later, or loses its
        /// token, is not kept: the node is put on another account as it
        /// starts, and is pinned no longer.
        #[arg(verbatim_doc_comment)]
        slot: i64,
    },
    /// take the pin off a seat: kfk chooses its account again
    ///
    /// For a seat that kfk swap <seat> <slot> or kfk seat set pinned. From
    /// the node's next start kfk puts it on the account that suits it best
    /// then, by what every account says when it is asked about the node's
    /// model; a node that runs is not moved for this. Then the seats are
    /// listed.
    #[command(verbatim_doc_comment)]
    Auto {
        /// the seat: cos, or an orchestrator (o1, o2, ...)
        seat: String,
    },
}

#[cfg_attr(test, derive(Debug, PartialEq))]
#[derive(Subcommand)]
pub enum OrchCmd {
    /// start an orchestrator; prints its name
    ///
    /// The lowest name from o1 on that no orchestrator has had; once all have
    /// been used, the lowest that is stopped. With a new conversation, on the
    /// account that suits it best, by what every account says when it is asked
    /// about its model. None is started while every name from o1 to the setting
    /// max_orchestrators (7) is up. The fleet has to be up. Normally cos does
    /// this.
    #[command(verbatim_doc_comment)]
    Start {
        /// its model; default: the setting orch_model (opus)
        ///
        /// Given to claude --model as it is: an alias (haiku, sonnet, opus,
        /// fable) or a full model id.
        #[arg(short, long, verbatim_doc_comment)] model: Option<String>,
        /// its effort; default: the setting orch_effort (high)
        ///
        /// Given to claude --effort as it is; the ladders use low, medium,
        /// high, xhigh and max.
        #[arg(short, long, verbatim_doc_comment)] effort: Option<String>,
    },
    /// stop an orchestrator that owns no open tasks
    ///
    /// Refused while it owns open tasks (kfk task ls --owner <seat> --open).
    Stop {
        /// the orchestrator: o1, o2, ... (kfk orch ls)
        #[arg(value_name = "SEAT")]
        name: String,
    },
    /// every seat and its account, as kfk seat ls
    Ls,
}

/// run a command on a seat's or slot's account
///
/// The command gets the account's token (CLAUDE_CODE_OAUTH_TOKEN) and its
/// slot (KFK_SLOT) in its environment; the Claude Code settings and keys of
/// the session that calls (CLAUDE_CODE_*, ANTHROPIC_API_KEY) are not passed
/// on. kfk becomes the command: its exit status is the command's.
#[cfg_attr(test, derive(Debug, PartialEq))]
#[derive(Args)]
#[command(after_help = EX_AS, verbatim_doc_comment)]
pub struct AsArgs {
    /// an account's number in the pool (kfk accounts), or a seat
    ///
    /// A seat (cos, o1, ...) stands for the account it is on. One on
    /// the saved login gives the command no token: it runs on that
    /// login.
    #[arg(value_name = "SLOT|SEAT", verbatim_doc_comment)]
    pub who: String,
    /// the command and its arguments, passed on as they are
    ///
    /// All that follows the name of the command is the command's: no --
    /// is needed before its options.
    #[arg(trailing_var_arg = true, required = true, value_name = "COMMAND", verbatim_doc_comment)]
    pub argv: Vec<String>,
}
