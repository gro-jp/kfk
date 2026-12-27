//! What the number settings are, beyond a key and a default (`defaults::DEFAULTS`): the heading a setting is listed
//! under, what its number counts, between which numbers a page may set it, and the least kfk goes by where it
//! takes no less whatever is written (`LEAST`). The first three are for whoever shows and changes the settings,
//! which is the page of the web view; what a setting does and when a change of it applies, in words, is that
//! page's and the docs' (docs/configuration.md).
//!
//! `pg_port` is a number and is not here: it names a socket.
//!
//! What a page may set (`from`, `to`, and whether 0) binds a page only (`tune`). `kfk config` and the file take any
//! number: a file that an owner has must go on being read, and some numbers outside (0 for "never", the sizes of
//! an earlier kfk) are documented choices. The lower end is on the side where a number does harm by itself: a size
//! that leaves a session no room to work in, a wait or a time limit that fails every task, a share of an account
//! that blocks them all. The two compaction sizes of nodes start where `node_fresh` still has its lower end below
//! them (the room that kfk keeps under a compaction: `kfk_diwan::fresh_at`). No page can set a number below the
//! least that kfk goes by for a setting: every lower end is at or above its `LEAST`.
//!
//! A 0 that turns a rule off is taken, beside the range, where that does no harm by itself: for the room of the two
//! lists of skills, where the list is then as Claude Code makes it. Not for `probe_every_s`: its 0 stops the asking
//! of the other accounts by the clock (the account a node runs on is still asked), and with it the placing again
//! of a node at its limit that found no place.
use crate::defaults::DEFAULTS;

/// the heading a setting is listed under: the headings of docs/configuration.md, in its order
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    /// how many orchestrators and agents
    Fleet,
    /// attempts, and how long an agent and a check may take
    Attempts,
    /// how large and how old a session gets
    Context,
    /// the accounts of the pool, and their limits
    Accounts,
    Worktrees,
    /// the keeper: its rounds, what it stops, its notices, tidying, and taking the fleet down
    Diwan,
    /// what Claude Code is started with
    Flags,
}

/// what the number of a setting counts
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unit {
    Tokens,
    Characters,
    Seconds,
    Hours,
    Days,
    Percent,
    /// US dollars
    Dollars,
    Count,
}

pub struct Tunable {
    pub key: &'static str,
    pub group: Group,
    pub unit: Unit,
    /// what a page may set: a whole number from `from` to `to`, both taken
    pub from: u64,
    pub to: u64,
    /// a page may set 0 as well, below `from`: where 0 has a meaning of its own that does no harm
    pub zero: bool,
}

/// one row of the list. (Not a function: a function would be worked out while kfk is built and never run.)
macro_rules! t {
    ($key:literal, $group:ident, $unit:ident, $from:literal, $to:literal) => {
        Tunable { key: $key, group: Group::$group, unit: Unit::$unit, from: $from, to: $to, zero: false }
    };
    ($key:literal, $group:ident, $unit:ident, $from:literal, $to:literal, or 0) => {
        Tunable { key: $key, group: Group::$group, unit: Unit::$unit, from: $from, to: $to, zero: true }
    };
}

/// every number setting but `pg_port`, in the order it is shown: that of the tables of docs/configuration.md
pub const TUNABLES: &[Tunable] = &[
    t!("max_orchestrators", Fleet, Count, 1, 32),
    t!("max_agents", Fleet, Count, 1, 64),
    t!("max_attempts", Attempts, Count, 2, 10),
    t!("timeout_s", Attempts, Seconds, 1200, 7200),
    t!("check_timeout_s", Attempts, Seconds, 900, 7200),
    t!("check_retry_s", Attempts, Seconds, 10, 3600),
    t!("check_wait_s", Attempts, Seconds, 600, 604800),
    t!("node_fresh", Context, Tokens, 250000, 1000000),
    t!("node_age_h", Context, Hours, 6, 720),
    t!("node_compactions", Context, Count, 2, 20),
    t!("cos_compact", Context, Tokens, 360000, 1000000),
    t!("orch_compact", Context, Tokens, 360000, 1000000),
    t!("agent_compact", Context, Tokens, 200000, 1000000),
    t!("agent_max_util", Accounts, Percent, 80, 100),
    t!("node_max_util", Accounts, Percent, 80, 100),
    t!("probe_fresh_s", Accounts, Seconds, 60, 3600),
    t!("probe_every_s", Accounts, Seconds, 600, 86400),
    t!("capacity_wait_s", Accounts, Seconds, 0, 604800),
    t!("key_run_usd", Accounts, Dollars, 1, 1000),
    t!("worktree_wait_s", Worktrees, Seconds, 60, 86400),
    t!("diwan_every", Diwan, Seconds, 5, 120),
    t!("orch_idle_s", Diwan, Seconds, 900, 86400),
    t!("notice_after_s", Diwan, Seconds, 60, 3600),
    t!("tidy_after_days", Diwan, Days, 3, 365),
    t!("down_wait_s", Diwan, Seconds, 30, 3600),
    t!("orch_skills_list", Flags, Characters, 100, 100000, or 0),
    t!("agent_skills_list", Flags, Characters, 100, 100000, or 0),
];

/// the headings, in the order they are shown
pub const GROUPS: [Group; 7] = [Group::Fleet, Group::Attempts, Group::Context, Group::Accounts, Group::Worktrees, Group::Diwan, Group::Flags];

/// The least kfk goes by for a setting, where it takes no less than that whatever is written: a second for an
/// agent's time limit, for a check's, for the pause between two runs of a check and for the keeper's wait between
/// two rounds; no time at all for how long a check may go on saying "not yet"; a dollar for a run on an API key. The code that reads one of these
/// asks `Store::goes_by`, and so does the Settings page: the page cannot say another number than the one that is
/// gone by. Any other setting is gone by as the whole number it comes to.
pub const LEAST: [(&str, i64); 6] = [("timeout_s", 1), ("check_timeout_s", 1), ("check_retry_s", 1), ("check_wait_s", 0), ("diwan_every", 1), ("key_run_usd", 1)];

/// what kfk goes by for the setting `key`, of the whole number `n` that its value comes to (`Store::cfgi`)
pub fn goes_by(key: &str, n: i64) -> i64 {
    LEAST.iter().find(|l| l.0 == key).map_or(n, |l| n.max(l.1))
}

/// the default of a setting of the list
pub fn default_of(t: &Tunable) -> &'static str {
    DEFAULTS.iter().find(|d| d.0 == t.key).map_or("", |d| d.1)
}
