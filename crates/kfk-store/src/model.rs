//! the rows of the store
use kfk_usage::{Probed, Probes, Wins};

#[derive(Debug, Clone, serde::Serialize)]
pub struct Account {
    pub slot: i64,
    pub label: String,
    pub minted: String,
    /// `sub`, a subscription's token, or `key`, an API key
    pub kind: String,
    /// Its owner turned it off, or it is on an API key (whatever the column `off` says of that one): no node goes to it,
    /// and an agent only to a key that its owner said yes to (`paid`).
    pub off: bool,
    pub wins: Wins,
    pub asof: Option<f64>,
    /// what it said when it was last asked with one small request, by model family (`Store::record_probe`)
    pub probed: Probes,
    /// on an API key: its owner's yes to paying for what agents do there; none: no agent is started on it
    pub paid: Option<Paid>,
    /// on an API key: why kfk took that yes back; empty where it did not
    pub unpaid: String,
}

/// An owner's yes to paying for what agents do on an API key (`Store::pay`).
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Paid {
    /// the last run there was when it was given: what is spent is counted from the next one on
    pub after: i64,
    /// up to how many US dollars, by what kfk counts (`Store::stand`)
    pub usd: f64,
    /// the address that the key may be sent to
    pub to: String,
}

impl Account {
    /// whether it is on an API key
    pub fn is_key(&self) -> bool {
        self.kind == "key"
    }
    /// what it said when it was last asked for the family of `model`, and when; `None`: it was never asked
    pub fn probed_for(&self, model: &str) -> Option<Probed> {
        self.probed.get(kfk_usage::fam(model)).copied()
    }
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct Seat {
    pub seat: String,
    pub role: String,
    pub slot: Option<i64>,
    pub sid: Option<String>,
    pub pid: Option<i64>,
    /// when that process started (`kfk_util::started`); not on record for a node that a kfk before v0.0.55 started, until
    /// diwan has seen it at work (`Store::seat_born`)
    pub born: Option<i64>,
    pub since: Option<f64>,
    pub ctx: Option<i64>,
    pub model: String,
    pub effort: String,
    pub state: String,
    pub restarts: Vec<f64>,
    pub idle_since: Option<f64>,
    /// what the node is waiting for that only the owner can give (a dialog in its pane); empty otherwise
    pub note: String,
    /// its owner put it on its slot by name: it stays there while that account is not full (`Store::seat_pin`)
    pub pinned: bool,
    /// when diwan last asked every account for its node, at its limit, and found no other place for it; `None`
    /// since the node started or moved, or its account answered that it is below the limit (`Store::seat_stuck`)
    pub stuck: Option<f64>,
    /// how often the session it has now was compacted; a session that starts has none (`Store::seat_compacted`)
    pub compactions: i64,
    /// how often it had been compacted when a turn of its node last began or ended: what was added since is the
    /// compactions of the turn it is in (`Store::seat_turn`)
    pub compactions_seen: i64,
    /// where the replacement of that session by a new one stands (`renew::stage`), and why it is replaced: said to
    /// the new session in its first prompt, and taken off as that session starts
    pub renew: i64,
    pub renew_why: Option<String>,
    /// what its last session left for the one after it (`kfk handoff`), and when; not part of `kfk status --json`
    #[serde(skip)]
    pub handoff: String,
    pub handoff_at: Option<f64>,
    /// the hand-off is an older one: a session has been replaced since that wrote none (`Store::seat_renewed`)
    pub handoff_old: bool,
    /// the last thing its node said as a turn ended, and when; not part of `kfk status --json`
    #[serde(skip)]
    pub said: String,
    pub said_at: Option<f64>,
    /// the last thing its node was told as a turn began (a prompt of its owner, a message of another node), and
    /// when; not part of `kfk status --json`
    #[serde(skip)]
    pub told: String,
    pub told_at: Option<f64>,
    /// since when a turn of its node has been open, by what the node's hooks say (a prompt, a tool call that ended;
    /// the end of a turn closes it); `None`: the node is not in a turn, or has no hooks (`Store::seat_in_turn`)
    pub turn: Option<f64>,
    /// the hold on the fleet that its node was told of in the middle of a turn, by when that hold was set
    pub wound: Option<f64>,
    /// what the model of its node takes at most, in tokens, as the node's status line says; `None` until it has
    pub window: Option<i64>,
    /// how large the context of the session it has was when it was first seen (`Store::seat_ctx`)
    pub ctx0: Option<i64>,
    /// What its node's Claude Code was started to compact at, in tokens, as the node says of its own environment
    /// with its status line; `None` until it has. A setting that was changed since reaches a node at its next start.
    pub cap: Option<i64>,
    /// how large the context of the session it has was at its first step on the work (`Store::seat_acted`): what
    /// the session has grown by is measured from there
    pub acted_ctx: Option<i64>,
}

impl Seat {
    /// The process of its node is alive, whatever tmux says of its window. Known only where it is on record when that
    /// process started: after a restart of the machine its id can be another program's.
    pub fn at_work(&self) -> bool {
        self.pid.is_some_and(|pid| self.born.is_some() && kfk_util::alive_as(pid, self.born))
    }
    /// The size at which the session of the node that runs now compacts, in tokens: what its Claude Code was started
    /// with, where the node has said so, and else `set` (the setting `cos_compact` or `orch_compact`; 0: none is
    /// set); or what its model takes at most where that is less. Claude Code compacts no later than there, whatever
    /// it is asked for. 0: neither is known.
    pub fn compacts_at(&self, set: i64) -> i64 {
        self.would_compact_at(self.cap.filter(|c| *c > 0).unwrap_or(set))
    }
    /// The same of a node that is started now, with `set`: what the node that ran before was started with says
    /// nothing of it.
    pub fn would_compact_at(&self, set: i64) -> i64 {
        match (set > 0, self.window.filter(|w| *w > 0)) {
            (true, Some(w)) => set.min(w),
            (true, None) => set,
            (false, w) => w.unwrap_or(0),
        }
    }
}

/// one Claude session of a node; a seat has many over time
#[derive(Debug, Clone, serde::Serialize)]
pub struct Session {
    pub sid: String,
    pub seat: String,
    pub role: String,
    pub slot: Option<i64>,
    pub model: String,
    pub effort: String,
    pub started: f64,
    pub ended: Option<f64>,
    pub path: String,
    pub bytes_done: i64,
    pub last: String,
    /// how large its context was when it was first seen, and when it first wrote to a ticket (a task it added, a
    /// note) and how large its context was then: the difference is what picking the work up cost it. All three are
    /// on record from that first write on (`Store::event`).
    pub ctx0: Option<i64>,
    pub acted: Option<f64>,
    pub acted_ctx: Option<i64>,
    /// how often it was compacted in the middle of a turn, and how often between turns (`Store::seat_compacted`)
    pub compactions: i64,
    pub idle_compactions: i64,
}

/// token spend of the nodes of one seat over a period
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize)]
pub struct Spend {
    pub seat: String,
    pub role: String,
    pub in_tok: i64,
    pub cw_tok: i64,
    pub cr_tok: i64,
    pub out_tok: i64,
    pub turns: i64,
}

impl Spend {
    pub fn weighted(&self) -> i64 {
        kfk_util::weighted(self.in_tok, self.cw_tok, self.cr_tok, self.out_tok)
    }
}

/// a ticket: a goal, a milestone, a task or a sub task. `id` is the store's own key and is never shown;
/// people and nodes use `label`.
#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct Task {
    pub id: i64,
    /// goal | milestone | task | sub
    pub kind: String,
    /// its number within its kind; for a sub task, within its task
    pub num: i64,
    /// `G-1`, `M-2`, `T-3`, `T-3.1`
    pub label: String,
    /// the label it had before tickets had levels (`T-47`); empty when it never changed
    pub old: String,
    pub parent: Option<i64>,
    pub owner: String,
    pub title: String,
    pub spec: String,
    pub dod: String,
    pub chk: String,
    /// test cases and evaluation criteria, in words; both optional
    pub tests: String,
    pub eval: String,
    pub repo: String,
    pub base: String,
    pub class: String,
    pub model: String,
    pub effort: String,
    pub timeout_s: Option<i64>,
    pub max_attempts: Option<i64>,
    pub deps: String,
    pub status: String,
    /// held by its owner: nothing under it starts until it is resumed. What it was doing is kept in `status`.
    pub paused: bool,
    pub attempts: i64,
    pub runner: Option<i64>,
    /// when that runner's process started; none where that could not be told, or the claim is from before v0.0.8
    pub runner_start: Option<i64>,
    /// how often a runner of this task has died without a verdict since someone last decided on the task
    pub deaths: i64,
    /// which worktree of its own the task is on, counted from none (`tree_name` in kfk-engine)
    pub tree: i64,
    /// The ticket whose work this task reviews, where it is a review: by it kfk counts the rounds of review that one
    /// piece of work has had (`Review`). The check of a review says 0 when it approves, and 69 when it asks for
    /// changes.
    pub reviews: Option<i64>,
    pub result: String,
    pub created: f64,
    pub updated: f64,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct Run {
    pub id: i64,
    pub task: i64,
    pub attempt: i64,
    pub slot: i64,
    pub model: String,
    pub effort: String,
    pub pid: Option<i64>,
    /// the runner that began this attempt; none on attempts made by kfk up to v0.0.2
    pub runner: Option<i64>,
    /// when the process `pid` and the runner's process started (see `Task::runner_start`)
    pub pid_start: Option<i64>,
    pub runner_start: Option<i64>,
    /// what the attempt's agent and check carry in their environment (`KFK_ATTEMPT`), and with them all they start
    pub mark: Option<String>,
    /// what the attempt has at work now, its agent and then its check: that process's id and when it started
    pub work: Option<(i64, i64)>,
    pub status: String,
    pub started: f64,
    pub ended: Option<f64>,
    pub dir: String,
    pub wd: String,
    pub check_rc: Option<i64>,
    /// since when its check has said "not yet": its agent is gone, and only the check is run again
    pub pending_since: Option<f64>,
    pub in_tok: i64,
    pub cw_tok: i64,
    pub cr_tok: i64,
    pub out_tok: i64,
    pub cost: f64,
    pub turns: i64,
    /// how often the session of its agent was compacted
    pub compactions: i64,
    pub note: String,
    /// the kind of the account it began on (`Account::kind`), whatever its slot holds now; none where its process never
    /// began, where its account was removed before that, or where a kfk ran it that knew no kinds
    pub kind: Option<String>,
    /// where its session said it had its key from (`apiKeySource` of Claude Code's first line); none where it did not say
    pub src: Option<String>,
    /// on an API key: up to how many US dollars it may cost, as it was found when it began (`Store::allowed`)
    pub allowed: Option<f64>,
}

/// An attempt that was cut short, and the process it had at work: to be stopped.
#[derive(Debug, Clone, PartialEq)]
pub struct Left {
    /// the attempt
    pub run: i64,
    /// the process on record, the leader of a process group: the attempt's own process (`kfk _attempt`), with its
    /// agent and its check in that group; on an attempt made before that, its agent or its check (0: none got on
    /// record)
    pub pid: i64,
    /// when that process started, if that is on record: with it, the process can be told from another that got its id
    pub start: Option<i64>,
    /// the runner that recorded it, where that runner is not known to be dead; and when that runner started
    pub runner: Option<i64>,
    pub runner_start: Option<i64>,
    /// What the attempt had at work when it was cut short, its agent or its check: that process's id and when it
    /// started. Where that very process is still there it is the attempt's for sure, and so is the group it is
    /// in: also when the process on record is gone and no runner is alive to vouch for the group.
    pub work: Option<(i64, i64)>,
}

/// (time, task, actor, kind, text) of an event
pub type EventRow = (f64, Option<i64>, String, String, String);

#[derive(Default)]
pub struct TaskFilter {
    pub owner: Option<String>,
    pub parent: Option<i64>,
    pub status: Option<String>,
    pub kind: Option<String>,
    pub open: bool,
    pub limit: i64,
}

/// what kfk says of a task that its check set aside with 69, before the check's own last lines
pub const CHECK_UNUSABLE: &str = "its check says what it needs is not there";
/// and of a review whose check did: that is its verdict
pub const CHANGES_ASKED: &str = "changes asked";

impl Task {
    pub fn runnable(&self) -> bool {
        !(self.spec.trim().is_empty() || self.dod.trim().is_empty() || self.chk.trim().is_empty())
    }
    /// It waits for the owner: it is blocked, and a node (or the owner) said that it needs the owner. What a check
    /// says does not count: a task that its check set aside is first the orchestrator's that owns it, which mends
    /// what is missing or asks. (kfk once wrote `needs owner` on such a task too: those are not the owner's either.)
    pub fn asks_owner(&self) -> bool {
        self.status == "blocked" && self.result.to_lowercase().contains("needs owner") && !self.result.contains(CHECK_UNUSABLE) && !self.asked_changes()
    }
    /// a review that asked for changes: its check set it aside with 69, which for a review is its verdict
    pub fn asked_changes(&self) -> bool {
        self.reviews.is_some() && self.status == "blocked" && self.result.starts_with(CHANGES_ASKED)
    }
    pub fn dep_ids(&self) -> Vec<i64> {
        self.deps.split(',').filter_map(|d| d.trim().parse().ok()).collect()
    }
    /// the label without its dash: the name of the ticket's branch, worktree and log files (`T141`, `T7.2`)
    pub fn slug(&self) -> String {
        self.label.replace('-', "")
    }
    /// what `KFK_TASK` holds: for a task or sub task its number alone, so that `kfk/T$KFK_TASK` is its first branch
    pub fn env_id(&self) -> &str {
        self.label.strip_prefix("T-").unwrap_or(&self.label)
    }
    /// goal, milestone, task, sub task
    pub fn kind_name(&self) -> &'static str {
        crate::ticket::kind_name(&self.kind)
    }
}

impl Run {
    /// whether it ran on an API key, which is paid by use
    pub fn on_key(&self) -> bool {
        self.kind.as_deref() == Some("key")
    }
    pub fn weighted(&self) -> i64 {
        kfk_util::weighted(self.in_tok, self.cw_tok, self.cr_tok, self.out_tok)
    }
}

#[derive(Debug, PartialEq)]
pub enum Gate {
    Started { run: i64, slot: i64 },
    Full,
    NoAccount,
    /// no subscription has room, and beside what is set aside for the attempts at work on the API key in this slot, less is
    /// left of its amount than one may cost: its runner waits for some of them to end
    Spoken(i64),
    /// the task, or a ticket above it, is paused: no new attempt begins; its runner waits to be resumed
    Held,
    /// another attempt of this task is still running (the task was put back by hand while its agent worked):
    /// one attempt at a time in a worktree, so this runner waits for that one to end
    Busy,
    /// the task is no longer this runner's (requeued, paused and stopped, dropped, given to another): it leaves
    Lost,
}
