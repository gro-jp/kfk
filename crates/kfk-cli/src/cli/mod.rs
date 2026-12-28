//! The command line: the commands kfk takes, and what its help says of each. Here is the list of them. A command
//! that takes arguments has them, with what it says of itself, in a struct in the file of its group, as `cmd/` has
//! the code of each group; a command that holds commands of its own has them there too, and one that takes nothing
//! is said here.
use clap::{Parser, Subcommand};

mod accounts;
mod config;
mod fleet;
pub mod land;
mod run;
mod seats;
mod services;
mod session;
mod task;
mod task_add;
mod task_branch;
#[cfg(test)]
mod tests;

pub use fleet::DownArgs;
pub use seats::{OrchCmd, SeatCmd};
pub use task::{LsArgs, TaskCmd};
pub use task_add::AddArgs;

/// the store's own key of a ticket, for the commands kfk starts for itself
pub fn tid(s: &str) -> Result<i64, String> {
    s.parse().map_err(|_| format!("`{s}` is not a ticket key"))
}

// What the help of a command ends with, where the form of the command is not obvious: here for kfk itself, and as
// `EX_...` in the file of a group for its commands. A block of examples begins at the line `Examples:` and ends at the
// first empty line; every line in it that begins with `kfk ` is a command line this parser accepts (tests/help.rs
// parses each one), with what it does after a `#`.
const EX_KFK: &str = "\
Examples:
  kfk up -d ~/code/my-repo    # start cos, diwan and the web view there
  kfk attach                  # talk to cos; Ctrl-b d leaves it running
  kfk status                  # nodes, queues, running agents
  kfk task                    # the open tickets
  kfk report                  # what passed and what it cost, the last day
  kfk down                    # stop the nodes; tasks and history stay
  kfk auth                    # optional: add an account to the pool";

/// what `kfk --help` says after its examples, and `kfk -h` does not
const MORE_KFK: &str = "\
The data home, where kfk keeps its store, its settings and its logs, is
$KFK_HOME; without it the directory named in the file
$XDG_CONFIG_HOME/kfk/home (~/.config/kfk/home where that is not set);
without that ~/.kfk. kfk status prints it.

Exit status: 0 success; 1 an error, said as `kfk: ...` (from kfk check also
an account that is not ok, and a value kfk refuses after reading the command
line); 2 a command line that cannot be read, and kfk alone; 3 the work
settled but is not done (kfk run, kfk exec, kfk wait), or its check failed
(kfk task done). kfk as ends with the status of the command it runs.";

/// the last line of both
const SAYS_MORE: &str = "kfk <command> --help says more about one command";

#[cfg_attr(test, derive(Debug, PartialEq))]
#[derive(Parser)]
#[command(name = "kfk", version, about = "kun fayakoon: a chief of staff, orchestrators on demand, short-lived agents, one local state store")]
#[command(after_help = format!("{EX_KFK}\n\n{SAYS_MORE}"), after_long_help = format!("{EX_KFK}\n\n{MORE_KFK}\n\n{SAYS_MORE}"))]
pub struct Cli {
    #[command(subcommand)]
    pub cmd: Cmd,
}

// The commands, in the order `kfk -h` lists them. (A comment: a doc comment here would be taken for what kfk says
// of itself.)
#[cfg_attr(test, derive(Debug, PartialEq))]
#[derive(Subcommand)]
pub enum Cmd {
    // the fleet (fleet.rs)
    Up(fleet::UpArgs),
    Down(fleet::DownArgs),
    /// open the tmux session on cos
    ///
    /// Ctrl-b d leaves it, and the fleet keeps running; the other nodes are
    /// the other windows (Ctrl-b n). From inside the tmux server the fleet is
    /// on, its client is switched to cos; from inside another tmux server,
    /// kfk says so and does nothing (detach first, or use another terminal).
    #[command(verbatim_doc_comment)]
    Attach,
    Status(fleet::StatusArgs),
    Report(fleet::ReportArgs),
    // the accounts (accounts.rs)
    Auth(accounts::AuthArgs),
    /// the account pool
    ///
    /// Each slot with its account's label, the day it was signed in, its state
    /// (ok, off, NO TOKEN; of an API key on, off, NO KEY), its kind (sub: a
    /// subscription, key: an API key, with what agents have used of its amount
    /// below the table), its usage windows and when the fullest resets, how
    /// long ago that was learned, and the seats and agents on it now. The login
    /// that Claude Code itself has saved (slot `login`) is listed while no
    /// account in the pool is on, as all new work uses it then, or while
    /// something runs on it.
    #[command(visible_alias = "ls", verbatim_doc_comment)]
    Accounts,
    Check(accounts::CheckArgs),
    Off(accounts::OffArgs),
    On(accounts::OnArgs),
    Label(accounts::LabelArgs),
    Rm(accounts::RmArgs),
    // seats and nodes (seats.rs)
    Swap(seats::SwapArgs),
    /// seats: which node is on which account
    ///
    /// Without a command: kfk seat ls.
    Seat { #[command(subcommand)] cmd: Option<SeatCmd> },
    /// orchestrators, started on demand
    Orch { #[command(subcommand)] cmd: OrchCmd },
    As(seats::AsArgs),
    // a node's session (session.rs)
    Fresh(session::FreshArgs),
    Handoff(session::HandoffArgs),
    Brief(session::BriefArgs),
    // tickets (task.rs, task_add.rs) and running them (run.rs)
    /// tickets: goals G-1, milestones M-2, tasks T-3, sub tasks T-3.1
    ///
    /// A goal holds milestones, a milestone holds tasks, a task holds sub tasks;
    /// a milestone or a task may also stand alone. A ticket is named by its
    /// label, however it is typed: T-3, T3, t3 and 3 are the same task.
    ///
    /// Without a command: the open tickets, as kfk task ls --open.
    #[command(verbatim_doc_comment)]
    Task { #[command(subcommand)] cmd: Option<TaskCmd> },
    Run(run::RunArgs),
    Exec(run::ExecArgs),
    Wait(run::WaitArgs),
    Land(land::LandArgs),
    // the services (services.rs)
    Diwan(services::DiwanArgs),
    Notify(services::NotifyArgs),
    Tidy(services::TidyArgs),
    Logs(services::LogsArgs),
    Web(services::WebArgs),
    // the settings (config.rs)
    Config(config::ConfigArgs),
    // what kfk starts for itself: hidden, and without short forms
    #[command(name = "_node", hide = true)]
    Node { seat: String, #[arg(long)] resume: Option<String> },
    #[command(name = "_statusline", hide = true)]
    Statusline,
    /// what a node's Claude Code tells kfk through a hook: the end of a turn, a turn that begins, a compaction
    #[command(name = "_hook", hide = true)]
    Hook { event: String },
    #[command(name = "_diwan", hide = true)]
    DiwanLoop,
    #[command(name = "_web", hide = true)]
    WebLoop,
    #[command(name = "_runner", hide = true)]
    Runner { #[arg(value_parser = tid)] id: i64 },
    /// one attempt of a task: the number is the attempt's, as the store knows it (`runs.id`)
    #[command(name = "_attempt", hide = true)]
    Attempt { run: i64 },
    /// the loop of a ticket; with `--fits` only the answer to a loop that asks whether this kfk takes it over
    #[command(name = "_exec", hide = true)]
    ExecLoop { #[arg(value_parser = tid)] id: i64, jobs: usize, #[arg(long)] fits: bool },
    /// the API key of a slot, for Claude Code, which runs this as its `apiKeyHelper`
    #[command(name = "_key", hide = true)]
    Key { slot: i64, asked: Option<String> },
    /// start `kfk <argv>` with its output in `<log>`, say its process id, and leave it to itself
    #[command(name = "_launch", hide = true)]
    Launch { log: String, #[arg(trailing_var_arg = true, allow_hyphen_values = true, required = true)] argv: Vec<String> },
}
