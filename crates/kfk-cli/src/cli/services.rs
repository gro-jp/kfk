//! the services, which run in the background and are named by an action: kfk diwan, kfk logs, kfk web
use clap::Args;

const EX_LOGS: &str = "\
Examples:
  kfk logs init    # once; it needs PostgreSQL (kfk config pg_bin <dir>)
  kfk logs         # how much the archive holds
  kfk logs cat ~/.kfk/runs/12/stream.jsonl";

/// the process that keeps the nodes up: start | stop | status | once
///
/// The process in the background that looks after the nodes; it calls no
/// model. In every round it puts tasks whose runner died back in the queue,
/// starts a node again that is gone (at most three times an hour), stops an
/// orchestrator that has owned no open task for the seconds of the setting
/// orch_idle_s (1800), moves a node off an account at its limit and adds up
/// what the nodes spent. After each round the process copies new transcript
/// lines into the log archive and waits as many seconds as the setting
/// diwan_every (30).
#[cfg_attr(test, derive(Debug, PartialEq))]
#[derive(Args)]
#[command(verbatim_doc_comment)]
pub struct DiwanArgs {
    /// start | stop | status | once
    ///
    /// start   start it in the background, as kfk up does; it writes
    ///         to <data home>/log/diwan.log
    /// stop    stop it
    /// status  whether it runs, and the last ten events: nodes started,
    ///         stopped or moved, tasks put back in the queue, settings
    ///         that could not be read or were changed in the web view
    /// once    do one round now, in this command, and say what was done;
    ///         the log archive is not synced (kfk logs sync does that)
    #[arg(default_value = "status", verbatim_doc_comment)]
    pub action: String,
}

/// notices of fleet trouble to Slack: status | slack | test | off
///
/// One line to a Slack webhook of yours when the fleet as a whole is in
/// trouble: its tmux session is gone, a node is at a usage limit and no
/// account has room for it, or a node cannot start or waits for you (a trust
/// dialog, a sign-in). Each trouble is said once, when it has lasted the
/// seconds of the setting notice_after_s (180). A line names seats and never
/// a ticket. It is off until you turn it on, and it is the one request to a
/// network that kfk makes itself. diwan cannot say that the machine went
/// down, or that diwan itself was stopped.
#[cfg_attr(test, derive(Debug, PartialEq))]
#[derive(Args)]
#[command(after_help = EX_NOTIFY, verbatim_doc_comment)]
pub struct NotifyArgs {
    /// status | slack | test | off
    ///
    /// status  whether notices are on, and the last five that were said
    /// slack   turn them on: asks for the webhook without showing it, or
    ///         reads it from standard input; keeps it where kfk keeps its
    ///         tokens (the Keychain) and sends one line to try it
    /// test    send one line now
    /// off     turn them off and forget the webhook
    #[arg(default_value = "status", verbatim_doc_comment)]
    pub action: String,
}

const EX_NOTIFY: &str = "\
Examples:
  kfk notify slack    # asks for the webhook, keeps it, sends a test line
  kfk notify          # whether notices are on, and the last ones
  kfk notify off";

/// remove the worktrees of closed tasks; without --yes, say what is due
///
/// A task works in a git worktree of its own under the data home (wt/T12),
/// and kfk leaves it there when the task is closed. kfk tidy says how many
/// of them are due: the worktrees of tasks that were closed (done or
/// cancelled) the days of the setting tidy_after_days (3) ago or longer,
/// that no review still reads. With --yes it asks git to remove those, one
/// after the other and at low priority (git worktree remove, never forced).
///
/// Git refuses a worktree with changes or files that were not committed,
/// and kfk keeps one at a commit that is on no branch: those stay, and are
/// named, with and without --yes.
/// What git ignores in a worktree (what was installed and built there) goes
/// with it. The task's branch stays, so nothing that was committed goes,
/// and a task that is opened again gets its worktree back from its branch.
///
/// With the setting tidy on, diwan starts a tidy once a day (its log is
/// log/tidy.log in the data home).
#[cfg_attr(test, derive(Debug, PartialEq))]
#[derive(Args)]
#[command(after_help = EX_TIDY, verbatim_doc_comment)]
pub struct TidyArgs {
    /// remove them; without it kfk only says what is due
    #[arg(short, long)] pub yes: bool,
    /// closed that long ago, this once (else tidy_after_days)
    #[arg(short, long)] pub days: Option<f64>,
}

const EX_TIDY: &str = "\
Examples:
  kfk tidy               # what is due, what of it holds work, why others stay
  kfk tidy --yes         # remove what is due
  kfk config tidy on     # diwan does it once a day";

/// the PostgreSQL log archive: init | sync | status | stop | cat
///
/// Every transcript that Claude Code keeps under ~/.claude/projects (or under
/// the directory of the setting claude_projects), of kfk's sessions or not,
/// and every stream of an agent, copied into a PostgreSQL that kfk keeps in
/// its data home, and never deleted. Its cluster is <data home>/pg; it
/// listens on a socket in the data home and on no network port.
#[cfg_attr(test, derive(Debug, PartialEq))]
#[derive(Args)]
#[command(after_help = EX_LOGS, verbatim_doc_comment)]
pub struct LogsArgs {
    /// init | sync | status | stop | cat
    ///
    /// init    make the archive, once, and start its PostgreSQL
    /// sync    copy what is new into it, starting its PostgreSQL if need
    ///         be; diwan does so after every round once the archive is
    ///         made
    /// status  how much it holds and when it was last synced
    /// stop    stop its PostgreSQL; while diwan runs, it starts it again
    ///         after its next round
    /// cat     an archived file, back on standard output, each line as
    ///         PostgreSQL keeps it (the same JSON, not the same bytes):
    ///         kfk logs cat <path>
    #[arg(default_value = "status", verbatim_doc_comment)]
    pub action: String,
    /// for cat: the file, by the path it was archived under
    ///
    /// The full path, exactly as kfk logs sync read it: the .jsonl of a
    /// session (where Claude Code keeps them) or the stream.jsonl of a
    /// run (<data home>/runs/<run>/stream.jsonl). The PostgreSQL of the
    /// archive has to be running (kfk logs sync starts it). The other
    /// actions do not look at it.
    #[arg(verbatim_doc_comment)]
    pub path: Option<String>,
}

/// the web view: start | stop | status | run
///
/// Pages on the fleet, with buttons to pause and resume a ticket and a live
/// terminal on each node, at the address of the setting web_addr
/// (127.0.0.1:7878). There is no login. On an address that is not this
/// machine's own (127.0.0.1) the pages only show: no buttons, no terminals.
/// Set to off, the setting web_actions (on) takes the buttons away and the
/// setting web_shell (on) the terminals. Set to on, the setting web_settings
/// (off) lets the Settings page change the number settings, each within
/// limits of its own. A changed web_addr holds after kfk web stop and kfk
/// web start.
#[cfg_attr(test, derive(Debug, PartialEq))]
#[derive(Args)]
#[command(verbatim_doc_comment)]
pub struct WebArgs {
    /// start | stop | status | run
    ///
    /// start   start it in the background, as kfk up does
    /// stop    stop it
    /// status  whether it runs, and its address
    /// run     serve from this command until it is stopped
    #[arg(default_value = "status", verbatim_doc_comment)]
    pub action: String,
}
