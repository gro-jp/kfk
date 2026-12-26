//! What the number settings are, beyond a key and a default (`defaults::DEFAULTS`): the heading a setting is listed
//! under, what its number counts, and the least kfk goes by where it takes no less (`LEAST`). The first two are for
//! whoever shows the settings, which is the page of the web view; what a setting does and when a change of it
//! applies, in words, is that page's and the docs' (docs/configuration.md).
//!
//! `pg_port` is a number and is not here: it names a socket.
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
    Count,
}

pub struct Tunable {
    pub key: &'static str,
    pub group: Group,
    pub unit: Unit,
}

/// one row of the list. (Not a function: a function would be worked out while kfk is built and never run.)
macro_rules! t {
    ($key:literal, $group:ident, $unit:ident) => {
        Tunable { key: $key, group: Group::$group, unit: Unit::$unit }
    };
}

/// every number setting but `pg_port`, in the order it is shown: that of the tables of docs/configuration.md
pub const TUNABLES: &[Tunable] = &[
    t!("max_orchestrators", Fleet, Count),
    t!("max_agents", Fleet, Count),
    t!("max_attempts", Attempts, Count),
    t!("timeout_s", Attempts, Seconds),
    t!("check_timeout_s", Attempts, Seconds),
    t!("check_retry_s", Attempts, Seconds),
    t!("check_wait_s", Attempts, Seconds),
    t!("node_fresh", Context, Tokens),
    t!("node_age_h", Context, Hours),
    t!("node_compactions", Context, Count),
    t!("cos_compact", Context, Tokens),
    t!("orch_compact", Context, Tokens),
    t!("agent_compact", Context, Tokens),
    t!("agent_max_util", Accounts, Percent),
    t!("node_max_util", Accounts, Percent),
    t!("probe_fresh_s", Accounts, Seconds),
    t!("probe_every_s", Accounts, Seconds),
    t!("capacity_wait_s", Accounts, Seconds),
    t!("worktree_wait_s", Worktrees, Seconds),
    t!("diwan_every", Diwan, Seconds),
    t!("orch_idle_s", Diwan, Seconds),
    t!("notice_after_s", Diwan, Seconds),
    t!("tidy_after_days", Diwan, Days),
    t!("down_wait_s", Diwan, Seconds),
    t!("orch_skills_list", Flags, Characters),
    t!("agent_skills_list", Flags, Characters),
];

/// the headings, in the order they are shown
pub const GROUPS: [Group; 7] = [Group::Fleet, Group::Attempts, Group::Context, Group::Accounts, Group::Worktrees, Group::Diwan, Group::Flags];

/// The least kfk goes by for a setting, where it takes no less than that whatever is written: a second for an
/// agent's time limit, for a check's, for the pause between two runs of a check and for the keeper's wait between
/// two rounds; no time at all for how long a check may go on saying "not yet". The code that reads one of these
/// asks `Store::goes_by`, and so does the Settings page: the page cannot say another number than the one that is
/// gone by. Any other setting is gone by as the whole number it comes to.
pub const LEAST: [(&str, i64); 5] = [("timeout_s", 1), ("check_timeout_s", 1), ("check_retry_s", 1), ("check_wait_s", 0), ("diwan_every", 1)];

/// what kfk goes by for the setting `key`, of the whole number `n` that its value comes to (`Store::cfgi`)
pub fn goes_by(key: &str, n: i64) -> i64 {
    LEAST.iter().find(|l| l.0 == key).map_or(n, |l| n.max(l.1))
}

/// the default of a setting of the list
pub fn default_of(t: &Tunable) -> &'static str {
    DEFAULTS.iter().find(|d| d.0 == t.key).map_or("", |d| d.1)
}
