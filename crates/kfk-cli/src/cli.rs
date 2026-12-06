//! the command line
use clap::{Args, Parser, Subcommand};

/// the store's own key of a ticket, for the commands kfk starts for itself
pub fn tid(s: &str) -> Result<i64, String> {
    s.parse().map_err(|_| format!("`{s}` is not a ticket key"))
}

#[derive(Parser)]
#[command(name = "kfk", version, about = "kun fayakoon: a chief of staff, orchestrators on demand, short-lived agents, one local state store")]
pub struct Cli {
    #[command(subcommand)]
    pub cmd: Cmd,
}

#[derive(Subcommand)]
pub enum Cmd {
    /// start cos (on the best account) and diwan
    Up {
        /// the directory to start in, kept as the default: a full path, ~/..., or one from here such as . or ./app.
        /// Without it the default is taken; where there is none to take, kfk asks
        #[arg(long)] dir: Option<String>,
        /// give cos a new conversation instead of resuming its last one
        #[arg(long)] fresh: bool,
    },
    /// stop diwan and every node; tasks, accounts and history are untouched
    Down { #[arg(long)] force: bool },
    /// open the tmux session on cos
    Attach,
    /// nodes, queues, running agents, the last 24 hours
    Status { #[arg(long)] json: bool },
    /// delivery and token numbers
    Report { #[arg(long, default_value_t = 1.0)] days: f64 },
    /// sign in an account and store its token: in the next free slot, or in the slot named, replacing what is there
    Auth {
        /// one slot, a list (3,12) or a range (10-20); none: the next free slot
        slots: Option<String>,
        #[arg(long)] paste: bool,
        #[arg(long)] from_log: Option<String>,
        #[arg(long)] label: Option<String>,
    },
    /// the account pool
    #[command(alias = "ls")]
    Accounts,
    /// one small call per slot: does its token still work
    Check { slots: Option<String> },
    /// never choose this account for a new agent or seat
    Off { slot: i64 },
    /// back in the pool
    On { slot: i64 },
    /// give the account in a slot another label (its email); its token and what is known of its usage stay
    Label {
        /// the slot of the account
        slot: i64,
        /// its label from now on: the email of the account, or any word of letters, digits and . _ % + @ -
        #[arg(value_name = "EMAIL")]
        label: String,
    },
    /// remove an account from the pool
    Rm { slot: i64, #[arg(long)] yes: bool },
    /// move a node to another account (default: the best one); its session is kept
    Swap { seat: String, slot: Option<i64>, #[arg(long)] no_restart: bool },
    /// seats
    Seat { #[command(subcommand)] cmd: Option<SeatCmd> },
    /// orchestrators, started on demand
    Orch { #[command(subcommand)] cmd: OrchCmd },
    /// run a command on a seat's or slot's account
    As { who: String, #[arg(trailing_var_arg = true, required = true)] argv: Vec<String> },
    /// tickets: goals (G-1), milestones (M-2), tasks (T-3) and sub tasks (T-3.1)
    Task { #[command(subcommand)] cmd: Option<TaskCmd> },
    /// run one task or sub task: an agent per attempt, the check decides
    Run { id: String, #[arg(long)] detach: bool },
    /// run every open task and sub task under a ticket, in dependency order, in parallel
    Exec { id: String, #[arg(long)] jobs: Option<usize>, #[arg(long)] detach: bool },
    /// block until a task settles
    Wait { id: String },
    /// the seat layer (no LLM): start | stop | status | once
    Diwan { #[arg(default_value = "status")] action: String },
    /// the PostgreSQL log archive: init | sync | status | stop | cat <path> (an archived file, back on stdout)
    Logs { #[arg(default_value = "status")] action: String, path: Option<String> },
    /// the web interface: start | stop | status | run
    Web { #[arg(default_value = "status")] action: String },
    /// show or set configuration
    Config {
        key: Option<String>,
        value: Option<String>,
        /// take the key out of the settings file: it is at its default again
        #[arg(long)] unset: bool,
    },
    #[command(name = "_node", hide = true)]
    Node { seat: String, #[arg(long)] resume: Option<String> },
    #[command(name = "_statusline", hide = true)]
    Statusline,
    #[command(name = "_diwan", hide = true)]
    DiwanLoop,
    #[command(name = "_web", hide = true)]
    WebLoop,
    #[command(name = "_runner", hide = true)]
    Runner { #[arg(value_parser = tid)] id: i64 },
    /// one attempt of a task: the number is the attempt's, as the store knows it (`runs.id`)
    #[command(name = "_attempt", hide = true)]
    Attempt { run: i64 },
    #[command(name = "_exec", hide = true)]
    ExecLoop { #[arg(value_parser = tid)] id: i64, jobs: usize },
    /// start `kfk <argv>` with its output in `<log>`, say its process id, and leave it to itself
    #[command(name = "_launch", hide = true)]
    Launch { log: String, #[arg(trailing_var_arg = true, allow_hyphen_values = true, required = true)] argv: Vec<String> },
}

#[derive(Subcommand)]
pub enum SeatCmd {
    /// seats and their accounts
    Ls,
    /// put a seat on a slot; takes effect at its next start
    Set { seat: String, slot: i64 },
}

#[derive(Subcommand)]
pub enum OrchCmd {
    /// start an orchestrator; prints its name
    Start { #[arg(long)] model: Option<String>, #[arg(long)] effort: Option<String> },
    /// stop an orchestrator; its tasks stay
    Stop { name: String },
    /// live orchestrators and their queues
    Ls,
}

#[derive(Args)]
pub struct AddArgs {
    pub title: String,
    /// the ticket it goes under: a goal for a milestone, a milestone for a task, a task for a sub task
    #[arg(long)] pub parent: Option<String>,
    /// goal | milestone | task | sub. Default: one level below --parent; on its own, a task (a milestone with --owner)
    #[arg(long)] pub kind: Option<String>,
    /// the orchestrator that owns this milestone (o1..)
    #[arg(long)] pub owner: Option<String>,
    /// what and why; text, `-` for stdin, or @file
    #[arg(long)] pub spec: Option<String>,
    /// the observable end state
    #[arg(long)] pub dod: Option<String>,
    /// a shell command; exit status 0 means done
    #[arg(long)] pub check: Option<String>,
    /// test cases, in words; text, `-` or @file
    #[arg(long)] pub tests: Option<String>,
    /// what the result is judged on; text, `-` or @file
    #[arg(long)] pub eval: Option<String>,
    /// repository path (default: the project dir)
    #[arg(long)] pub repo: Option<String>,
    /// branch the work starts from (default: the repo HEAD)
    #[arg(long)] pub base: Option<String>,
    /// mech | impl | hard | deep
    #[arg(long, default_value = "impl")] pub class: String,
    #[arg(long)] pub model: Option<String>,
    #[arg(long)] pub effort: Option<String>,
    /// seconds per attempt
    #[arg(long)] pub timeout: Option<i64>,
    #[arg(long)] pub max_attempts: Option<i64>,
    /// a ticket that must be done first (repeatable)
    #[arg(long)] pub dep: Vec<String>,
}

#[derive(Args, Default)]
pub struct LsArgs {
    #[arg(long)] pub owner: Option<String>,
    #[arg(long)] pub parent: Option<String>,
    #[arg(long)] pub status: Option<String>,
    /// goal | milestone | task | sub
    #[arg(long)] pub kind: Option<String>,
    #[arg(long)] pub open: bool,
    /// the same as --kind milestone (what a stream was)
    #[arg(long, hide = true)] pub streams: bool,
    #[arg(long)] pub json: bool,
    #[arg(long, default_value_t = 60)] pub limit: i64,
}

#[derive(Subcommand)]
pub enum TaskCmd {
    /// add a ticket; prints its label (G-1, M-2, T-3, T-3.1)
    Add(Box<AddArgs>),
    /// list tickets
    Ls(LsArgs),
    /// the ticket, what it holds, its attempts and the tail of the last failing check
    Show { id: String, #[arg(long)] json: bool },
    /// key=value ... (title spec dod tests eval check repo base class model effort timeout max_attempts owner deps parent)
    Set { id: String, #[arg(required = true)] kv: Vec<String> },
    /// append a decision or fact to the ticket
    Note { id: String, text: String },
    /// mark done; kfk runs the ticket's check first and refuses a failure
    Done { id: String, #[arg(long)] result: Option<String>, #[arg(long)] force: bool },
    /// mark failed, with the reason
    Fail { id: String, #[arg(long)] result: Option<String> },
    /// waiting on something outside kfk (for example the owner)
    Block { id: String, #[arg(long)] result: Option<String> },
    /// drop the ticket and everything open beneath it
    Cancel { id: String, #[arg(long)] result: Option<String> },
    /// back to todo
    Reopen { id: String },
    /// give the task another worktree, when the one it has cannot be worked in; that one stays as it is
    NewWorktree { id: String },
    /// hold a ticket and everything beneath it; with agents at work there, say --stop or --finish
    Pause {
        id: String,
        /// stop the agents at work beneath it now; their attempts are not counted
        #[arg(long, conflicts_with = "finish")] stop: bool,
        /// let them finish the attempts they are on; nothing new starts
        #[arg(long)] finish: bool,
    },
    /// release a paused ticket; a waiting `kfk exec` carries on
    Resume { id: String },
}
