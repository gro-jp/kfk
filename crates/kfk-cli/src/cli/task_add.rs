//! what a ticket is made of: kfk task add
use clap::Args;

const EX_TASK_ADD: &str = "\
Examples:
  kfk task add 'the release' -k goal
  kfk task add 'rate limiter' -p G-1 -o o1 -s @brief.md -d 'limits hold' -c true
  kfk task add 'its tests' -p M-1 -C mech -s - -d 'they pass' -c 'make test'
  kfk task add 'its docs' -p M-1 -D T-1 -s 'say how' -d 'said' -c 'make doc'";

/// add a ticket; prints its label (G-1, M-2, T-3, T-3.1)
///
/// What kind it is follows from where it goes: a milestone under a goal, a
/// task under a milestone, a sub task under a task; a task on its own. It
/// takes its owner and repository from the ticket it goes under unless it
/// names them. A task or sub task can run once it has a spec, a definition
/// of done and a check; one that cannot run yet has a note after its label,
/// on the same line. A sub task added under a task that is blocked or failed
/// puts that task back to todo; under one that is running it is refused.
#[cfg_attr(test, derive(Debug, PartialEq))]
#[derive(Args)]
#[command(after_help = EX_TASK_ADD, verbatim_doc_comment)]
pub struct AddArgs {
    /// what it is, in a line: lists show it
    pub title: String,
    /// the ticket it goes under
    ///
    /// A goal for a milestone, a milestone for a task, a task for a sub task.
    #[arg(short, long, value_name = "ID")] pub parent: Option<String>,
    /// goal | milestone | task | sub
    ///
    /// Default: one level below --parent; on its own, a task (a milestone
    /// with --owner). A goal is made with --kind goal.
    #[arg(short, long, verbatim_doc_comment)] pub kind: Option<String>,
    /// the orchestrator that owns it (o1, o2, ...)
    ///
    /// Default: the owner of the ticket it goes under, else the node that
    /// adds it (nobody, when it is added from your own shell).
    #[arg(short, long, value_name = "SEAT", verbatim_doc_comment)] pub owner: Option<String>,
    /// what and why; text, `-` for stdin, or @file
    ///
    /// Text that begins with a dash is joined to the option: --spec=-x or
    /// -s-x. That holds for the value of every option.
    #[arg(short, long, value_name = "TEXT", verbatim_doc_comment)] pub spec: Option<String>,
    /// the observable end state; text, `-` or @file
    #[arg(short, long, value_name = "TEXT")] pub dod: Option<String>,
    /// a shell command; exit status 0 means done
    ///
    /// bash runs it in the directory the agent worked in, once the agent
    /// has ended, with KFK_TASK (3 for the task T-3) and KFK_DIR (that
    /// directory) set; kfk task done runs it in the repository.
    /// Exit status 75 says not yet: kfk runs it again, without an agent,
    /// every so many seconds as the setting check_retry_s (120), and
    /// blocks the task after those of the setting check_wait_s (3600).
    /// 69 says that what it needs is not there: the task is blocked. A
    /// check that runs longer than the seconds of the setting
    /// check_timeout_s (900) is stopped and counts as failed.
    #[arg(short, long, value_name = "COMMAND", verbatim_doc_comment)] pub check: Option<String>,
    /// test cases, in words; text, `-` or @file
    ///
    /// Optional. The agent is given them; the check still decides.
    #[arg(short, long, value_name = "TEXT")] pub tests: Option<String>,
    /// what the result is judged on; text, `-` or @file
    ///
    /// Optional. The agent is given it; the check still decides.
    #[arg(short = 'E', long, value_name = "TEXT")] pub eval: Option<String>,
    /// the repository to work in: a directory that is there
    ///
    /// Default: that of the ticket it goes under, else the project
    /// directory (kfk config project_dir). In a git repository the task
    /// gets a worktree and a branch of its own; a plain directory is
    /// worked in as it is. With no repository and no project directory,
    /// the agent works in <data home>/work/T3 (for T-3).
    #[arg(short, long, value_name = "DIR", verbatim_doc_comment)] pub repo: Option<String>,
    /// the branch or commit the work starts from
    ///
    /// Default: the HEAD of the repository.
    #[arg(short, long, value_name = "REF")] pub base: Option<String>,
    /// mech | impl | hard | deep
    ///
    /// How difficult it is, which decides the model and effort of each
    /// attempt (the settings ladder_mech and so on): mech for renames,
    /// config and moved code, impl for a well-specified change, hard for
    /// changes across modules, deep for design-level work.
    #[arg(short = 'C', long, default_value = "impl", verbatim_doc_comment)] pub class: String,
    /// the model of every attempt, instead of the ladder's
    ///
    /// Given to claude --model as it is: an alias (haiku, sonnet, opus,
    /// fable) or a full model id.
    #[arg(short, long, verbatim_doc_comment)] pub model: Option<String>,
    /// the effort of every attempt, instead of the ladder's
    ///
    /// Given to claude --effort as it is; the ladders use low, medium,
    /// high, xhigh and max.
    #[arg(short, long, verbatim_doc_comment)] pub effort: Option<String>,
    /// seconds an agent may run per attempt
    ///
    /// Default: the setting timeout_s (1200). The agent is then stopped,
    /// and the check still runs on what it left.
    #[arg(short = 'T', long, value_name = "SECONDS", verbatim_doc_comment)] pub timeout: Option<i64>,
    /// attempts before it is failed
    ///
    /// Default: the setting max_attempts (3).
    #[arg(short = 'a', long, value_name = "N")] pub max_attempts: Option<i64>,
    /// a ticket that must be done first (repeatable)
    ///
    /// Not the ticket itself, one above it or one beneath it.
    #[arg(short = 'D', long, value_name = "ID")] pub dep: Vec<String>,
    /// the ticket whose work this task reviews
    ///
    /// kfk counts the rounds of review of that work, and says when it has
    /// its two full reviews, or was sent back three times. The check of
    /// a review says 0 when it approves, and 69 when it asks for changes.
    #[arg(short = 'R', long, value_name = "ID", verbatim_doc_comment)] pub reviews: Option<String>,
}
