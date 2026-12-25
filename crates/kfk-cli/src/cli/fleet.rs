//! the fleet: kfk up, kfk down, kfk status, kfk report (kfk attach takes nothing, and is said in the list itself)
use clap::Args;

const EX_UP: &str = "\
Examples:
  kfk up -d ~/code/my-repo    # the first time: start there, and keep it
  kfk up                      # afterwards: in the directory that was kept
  kfk up -d . -F              # here; cos, if it is down, begins anew";

/// start cos, diwan and the web view
///
/// cos is the chief of staff: the session you talk to (kfk attach). An
/// orchestrator whose node is gone though nothing stopped it (after a
/// reboot, or when its Claude Code has exited) is started again, and so is
/// one that kfk down stopped while it owned open work. One that was stopped
/// by kfk orch stop, or by diwan for being idle, stays stopped. What is
/// running already is left as it is.
///
/// A node that is started takes its session up again while that is small.
/// One whose session has grown (its context has reached the setting
/// node_fresh (120000), in tokens, or it was compacted) starts with a new
/// one, and kfk says so: the work is on record in kfk, and the new session
/// picks it up from kfk brief.
///
/// Before a node starts, every account that is on and holds a token is asked
/// about the node's model with one small call (answers younger than the
/// setting probe_fresh_s (600), in seconds, are taken as they are). The node
/// keeps its account while that has room for it, and leaves one that is
/// full; kfk says where it went and why. When no account answers, nothing
/// is moved.
#[cfg_attr(test, derive(Debug, PartialEq))]
#[derive(Args)]
#[command(after_help = EX_UP, verbatim_doc_comment)]
pub struct UpArgs {
    /// the directory to start in, kept as the default
    ///
    /// A full path, ~/..., or one from here such as . or ./app; one from
    /// here is refused where the current directory cannot be told (it
    /// was removed), and an empty one names no directory. cos and the
    /// orchestrators that are started from now on work in it, and new
    /// tasks take it as their repository; a node that is running stays
    /// in the directory it has, and kfk names each one that stands
    /// elsewhere. A default that is a full path and leads there already
    /// (a link to it) is left as it was written.
    ///
    /// Without it the default is taken. Where there is none, or what is
    /// named or kept is no directory, kfk asks: it offers the default,
    /// the directory it is called in and, where one can be made, to make
    /// the one asked for; the path of another can be typed instead. The
    /// answer is read from standard input. After five that name no
    /// directory, or with nothing to read, kfk starts nothing and fails
    /// (a script passes --dir).
    #[arg(short, long, verbatim_doc_comment)] pub dir: Option<String>,
    /// give cos a new session, however small the one it had
    ///
    /// Only for a cos that this command starts: one that is running
    /// keeps its session (kfk fresh cos gives it a new one). The new
    /// session picks the work up from kfk brief.
    #[arg(short = 'F', long, verbatim_doc_comment)] pub fresh: bool,
}

/// stop diwan and every node; tasks, accounts and history are untouched
///
/// Refused while attempts are still running, unless --force. The web view
/// keeps running (kfk web stop). Nothing of the work is lost: it is on
/// record in kfk, not in the sessions. kfk up starts cos again, and the
/// orchestrators that this stopped while they owned open work.
#[cfg_attr(test, derive(Debug, PartialEq))]
#[derive(Args)]
#[command(verbatim_doc_comment)]
pub struct DownArgs {
    /// stop the nodes although attempts are still running
    ///
    /// The attempts are not stopped: their agents and checks finish on
    /// their own.
    #[arg(short, long, verbatim_doc_comment)] pub force: bool,
}

/// nodes, queues, running agents, the last 24 hours
///
/// Each seat with the state of its node, its slot, usage, model and context
/// size, and what it owns that is running, waiting or blocked; the attempts
/// that are running; the tickets that are blocked; what the last 24 hours
/// delivered and cost. A task whose runner died is put back in the queue
/// first.
#[cfg_attr(test, derive(Debug, PartialEq))]
#[derive(Args)]
#[command(verbatim_doc_comment)]
pub struct StatusArgs {
    /// one JSON object instead: fleet_up, diwan, seats, running, blocked
    ///
    /// diwan is its process id, or null when it is not running; seats,
    /// running (the attempts) and blocked (the tickets) are arrays.
    #[arg(short, long, verbatim_doc_comment)] pub json: bool,
}

/// delivery and token numbers
///
/// Tasks passed and agent runs, weighted tokens for agents and for nodes,
/// tokens per passed task and the coordination share; then a table per
/// node, per class and model, and per milestone.
#[cfg_attr(test, derive(Debug, PartialEq))]
#[derive(Args)]
#[command(verbatim_doc_comment)]
pub struct ReportArgs {
    /// days back from now; 0.5 is twelve hours
    #[arg(short, long, default_value_t = 1.0)] pub days: f64,
}
