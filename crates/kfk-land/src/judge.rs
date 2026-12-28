//! how the work of a milestone in one repository stands towards landing
use anyhow::Result;
use kfk_engine::Stand;
use kfk_store::{Landing, Store, Task};
use serde::Serialize;

/// In the order they are listed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum State {
    /// closed, with commits that the main branch does not have, all of them its own
    Ready,
    /// as ready, and something about it is for a person to look at first
    Held,
    /// the milestone is not done, or not any longer
    NotYet,
    /// there is nowhere to send it
    NoRemote,
    /// nothing of it is left to land
    InMain,
}

impl State {
    pub fn words(self) -> &'static str {
        match self {
            State::Ready => "ready",
            State::Held => "held",
            State::NotYet => "not yet",
            State::NoRemote => "no remote",
            State::InMain => "in main",
        }
    }
}

/// Why a milestone is not to land yet; none where it is done and nothing speaks against it. `above` are the tickets over
/// it; `stand` is how it stands while it is open.
pub fn judge(s: &Store, l: &Landing, m: &Task, below: &[Task], above: &[Task], stand: Option<Stand>) -> Result<Option<String>> {
    let first = |t: &Task| t.result.lines().next().map(|r| format!(": {}", r.chars().take(100).collect::<String>())).unwrap_or_default();
    if let Some(t) = std::iter::once(m).chain(above).find(|t| t.status == "cancelled") {
        return Ok(Some(format!("{} was dropped", t.label)));
    }
    if let Some(t) = std::iter::once(m).chain(above).find(|t| t.paused) {
        return Ok(Some(format!("{} is paused", t.label)));
    }
    if m.status != "done" {
        return Ok(Some(match stand {
            _ if m.status == "blocked" || m.status == "failed" => format!("it is {}{}", m.status, first(m)),
            Some(Stand::Finished) => format!("its own check has not passed: kfk task done {}", m.label),
            Some(stand) => stand.words().to_string(),
            None => m.status.clone(),
        }));
    }
    if s.open_children(m.id)? > 0 {
        return Ok(Some("there is open work beneath it".into()));
    }
    let late = s.since_then(l, below)?;
    Ok((!late.is_empty()).then(|| late.trim_start_matches("; ").to_string()))
}
