//! How the sessions of the nodes went in a period: how many each had, how often one was compacted, what a new one
//! starts with, and what it reads before its first step on the work. These are the numbers the settings for a
//! node's context are judged by (docs/sessions.md).
use anyhow::Result;
use kfk_store::{Session, Store};
use std::collections::BTreeMap;

/// the sessions of one node in a period
#[derive(Default, Debug, Clone, PartialEq, serde::Serialize)]
pub struct NodeContext {
    pub seat: String,
    /// the sessions it had in the period: those that were open at some time in it
    pub sessions: i64,
    /// how often one of them was compacted in the middle of a turn: its context was full
    pub forced: i64,
    /// how often one was compacted between turns: Claude Code compacts a long conversation that was left alone
    pub idle: i64,
    /// what a session started with, in tokens: the median of those kfk saw start
    pub start: Option<i64>,
    /// what a session read before the first step its node took on the work, in tokens: the median
    pub pickup: Option<i64>,
}

/// the one in the middle (of an even number, the upper of the two)
fn median(mut v: Vec<i64>) -> Option<i64> {
    v.sort_unstable();
    v.get(v.len() / 2).copied()
}

fn of_seat(seat: String, all: &[Session]) -> NodeContext {
    NodeContext {
        seat,
        sessions: all.len() as i64,
        forced: all.iter().map(|x| x.compactions).sum(),
        idle: all.iter().map(|x| x.idle_compactions).sum(),
        start: median(all.iter().filter_map(|x| x.ctx0).collect()),
        // (a session that was compacted before its first step is smaller by then than it started: it says nothing)
        pickup: median(all.iter().filter_map(|x| Some(x.acted_ctx? - x.ctx0?)).filter(|d| *d >= 0).collect()),
    }
}

/// the sessions of every node since `since`: cos first, then the orchestrators by name
pub fn contexts(s: &Store, since: f64) -> Result<Vec<NodeContext>> {
    let mut by: BTreeMap<(bool, usize, String), Vec<Session>> = BTreeMap::new();
    for x in s.sessions(false)?.into_iter().filter(|x| x.ended.is_none_or(|e| e >= since)) {
        by.entry((x.seat != "cos", x.seat.len(), x.seat.clone())).or_default().push(x);
    }
    Ok(by.into_iter().map(|((_, _, seat), all)| of_seat(seat, &all)).collect())
}
