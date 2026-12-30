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
/// A fleet that kfk down took down is held: kfk up lifts the hold. Every
/// loop of kfk exec that was running then, or when the machine went down,
/// is started again, so the work under its ticket goes on.
///
/// A node that is started takes its session up again while that is small.
/// One whose session has grown (its context has reached the setting
/// node_fresh (450000), in tokens, or it was compacted in the middle of a
/// turn), or does not fit what its model takes on its account, starts with
/// a new one, and kfk says so: the work is on record in kfk, and the new
/// session picks it up from kfk brief. A session that has only run for long
/// (the setting node_age_h (24), in hours) is taken up, and is asked for
/// its hand-off as its next turn ends.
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

const EX_DOWN: &str = "\
Examples:
  kfk down         # nothing is at work: take the fleet down
  kfk down -s      # before a restart: end the agents too, then down
  kfk down -F      # let the agents finish their attempts, then down
  kfk down -s -a   # and stop the web view and the log archive too
  kfk down -n      # only the nodes: the agents work on without them";

/// take the fleet down; kfk up goes on with the work where it was
///
/// From its first moment the fleet is held: no agent starts, and no
/// attempt begins. Then the nodes are stopped, each between two turns: one
/// that is in the middle of a turn is told to end it, and waited for up to
/// the setting down_wait_s (120), in seconds. Then the agents, as --stop
/// or --finish says, the loops of kfk exec, and diwan. Nothing of the
/// work is lost: it is on record in kfk, not in the sessions. The machine
/// can be restarted after it.
///
/// kfk up lifts the hold. It starts cos and the orchestrators that owned
/// open work, and the loops that were running, so the work goes on.
///
/// While attempts are running kfk names them and changes nothing: say
/// --stop or --finish. The web view keeps running (kfk web stop), and so
/// does the PostgreSQL of the log archive, unless --all is given. It is
/// the owner's command: a node that runs it is refused.
#[cfg_attr(test, derive(Debug, PartialEq))]
#[derive(Args)]
#[command(after_help = EX_DOWN, verbatim_doc_comment)]
pub struct DownArgs {
    /// end the agents that are at work; their attempts do not count
    ///
    /// They are ended once the nodes are down. Their tasks go back to
    /// the queue, and what they had written stays in their worktrees.
    /// After kfk up each is run again, on the same rung of its ladder.
    #[arg(short, long, verbatim_doc_comment, conflicts_with_all = ["finish", "nodes"])] pub stop: bool,
    /// let the attempts in flight finish; nothing new starts meanwhile
    ///
    /// The nodes are stopped first, then kfk waits for the attempts,
    /// however long they take. Interrupted, the fleet stays held:
    /// kfk down --stop ends them, and kfk up goes on.
    #[arg(short = 'F', long, verbatim_doc_comment, conflicts_with = "nodes")] pub finish: bool,
    /// stop the web view and the PostgreSQL of the log archive as well
    #[arg(short, long, conflicts_with = "nodes")] pub all: bool,
    /// stop the nodes only, at once; the work goes on without them
    ///
    /// The fleet is not held: agents, their checks and the loops of
    /// kfk exec go on by themselves, and start what comes next. kfk run
    /// and kfk exec can be used by hand meanwhile.
    // (`--force`, `-f`: its name before v0.0.19, which is still taken)
    #[arg(short, long, alias = "force", short_alias = 'f', verbatim_doc_comment)] pub nodes: bool,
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
    /// fleet_up is null while tmux gives no answer.
    /// diwan is its process id, or null when it is not running; seats,
    /// running (the attempts) and blocked (the tickets) are arrays. The
    /// state of a seat is what is on record, node how its node is now.
    #[arg(short, long, verbatim_doc_comment)] pub json: bool,
}

/// delivery and token numbers
///
/// Tasks passed and agent runs, weighted tokens for agents and for nodes,
/// tokens per passed task and the coordination share; then a table per
/// node, per class and model, and per milestone. An agent run counts when
/// it ends, a task once, and a review is no task: as in the web view.
#[cfg_attr(test, derive(Debug, PartialEq))]
#[derive(Args)]
#[command(verbatim_doc_comment)]
pub struct ReportArgs {
    /// how many days back; 0.5 is twelve hours
    ///
    /// 1 is the hour under way and the 23 before it, 7 are today and
    /// the six days before it. More than 31 go by whole weeks from
    /// Monday, and this week is the last of them.
    #[arg(short, long, default_value_t = 1.0, verbatim_doc_comment)] pub days: f64,
}
