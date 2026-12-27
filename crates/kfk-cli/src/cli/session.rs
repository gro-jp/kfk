//! a node's session: kfk fresh, kfk handoff, kfk brief
use clap::Args;

const EX_FRESH: &str = "\
Examples:
  kfk fresh cos      # cos hands over as its turn ends, then starts anew
  kfk fresh o2 -n    # o2 starts a new session now, without a hand-off";

const EX_HANDOFF: &str = "\
Examples:
  kfk handoff 'M-12: T-40 runs; merge kfk/T40 when it passes'
  kfk handoff -          # the text from standard input
  kfk handoff @notes.txt # the text from a file
  kfk handoff            # what the hand-off of the calling node says
  kfk handoff -s o2      # what the hand-off of o2 says";

const EX_BRIEF: &str = "\
Examples:
  kfk brief        # a node: where its own work stands
  kfk brief o2     # where the work of o2 stands";

/// give a node a new session; its work goes on from the store
///
/// A session is a cache of the work, not its record. kfk replaces one by
/// itself once it has grown: as a turn ends with its context at the setting
/// node_fresh (450000), in tokens, after a compaction in the middle of a
/// turn, or after it has run for the setting node_age_h (24), in hours.
/// This asks for it by hand. As the node's turn ends it is asked for its
/// hand-off
/// (kfk handoff); diwan then starts the node again with a new session,
/// which reads kfk brief and goes on. A node that is doing nothing gets
/// there when its next turn ends: --now does not wait.
#[cfg_attr(test, derive(Debug, PartialEq))]
#[derive(Args)]
#[command(after_help = EX_FRESH, verbatim_doc_comment)]
pub struct FreshArgs {
    /// the seat of the node: cos, or an orchestrator (o1, o2, ...)
    pub seat: String,
    /// at once, in the middle of what the node does, without a hand-off
    ///
    /// The new session has what the store holds, and the last hand-off
    /// that was written, if there is one. A node that is not running
    /// is given its new session when it is next started, with or
    /// without this. Refused for a node that is up while a new session
    /// could not start: the token store cannot be read, or no account
    /// that is on holds a token.
    #[arg(short, long, verbatim_doc_comment)] pub now: bool,
}

/// what a node's session leaves for the one after it
///
/// A node writes it when kfk asks (at the end of a turn after which its
/// session is replaced), or of its own accord: its session then ends with
/// the turn, and the next one finds the text in kfk brief. It says what no
/// ticket holds: what the node is in the middle of, what it waits for, what
/// it was last told. At most 6000 characters: a longer one is refused. It
/// takes the place of the one before it.
///
/// Without a text: the hand-off the seat has now.
#[cfg_attr(test, derive(Debug, PartialEq))]
#[derive(Args)]
#[command(after_help = EX_HANDOFF, verbatim_doc_comment)]
pub struct HandoffArgs {
    /// the hand-off: text, `-` for stdin, or @file
    pub text: Option<String>,
    /// the seat it is of; default: the node that calls
    ///
    /// Written for another seat it ends no session: it is what that
    /// seat's next new session is given.
    #[arg(short, long, verbatim_doc_comment)] pub seat: Option<String>,
}

/// where a seat's work stands: the page a new session starts from
///
/// What the session before left (kfk handoff), then the open tickets of the
/// seat as the store has them. For cos: the open goals with their open
/// milestones, the milestones that closed since, what waits for the owner,
/// and the orchestrators. For an orchestrator: its open milestones, with
/// what is running, blocked and failed beneath each, and its tickets that
/// a check set aside with exit 69 and that nobody has changed or noted for
/// two days. A node is told to read it in the first prompt of a new
/// session; anyone may read it at any time.
#[cfg_attr(test, derive(Debug, PartialEq))]
#[derive(Args)]
#[command(after_help = EX_BRIEF, verbatim_doc_comment)]
pub struct BriefArgs {
    /// the seat: cos, or an orchestrator; default: the node that calls
    pub seat: Option<String>,
}
