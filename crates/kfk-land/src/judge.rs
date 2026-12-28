//! how a milestone stands towards landing, by its tickets alone
use anyhow::Result;
use kfk_engine::Stand;
use kfk_store::{some_labels, Closing, Store, Task};
use serde::Serialize;
use std::collections::HashMap;

/// In the order they are listed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum State {
    /// closed, with commits that the main branch does not have, all of them made by its tickets as far as git's logs say
    Ready,
    /// closed, and something about it is for a person to look at first
    Held,
    /// its pull request is open on GitHub (where that was asked)
    InReview,
    /// the milestone is not done, or not any longer
    NotYet,
    /// there is nowhere to send it
    NoRemote,
    /// nothing of it is left to land
    InMain,
}

impl State {
    /// (what is in the main branch is said with the name of that)
    pub fn words(self) -> &'static str {
        match self {
            State::Ready => "ready",
            State::Held => "held",
            State::InReview => "in review",
            State::NotYet => "not yet",
            State::NoRemote => "no remote",
            State::InMain => "in",
        }
    }
}

/// Ready, held or not yet, and why. `above` are the tickets over the milestone; `stand` is how it stands while it is
/// open, and `closed` how it went when it was to be closed last.
pub(crate) fn judge(s: &Store, m: &Task, below: &[Task], above: &[Task], stand: Option<Stand>, closed: Option<&Closing>) -> Result<(State, Option<String>)> {
    let not_yet = |why: String| Ok((State::NotYet, Some(why)));
    if let Some(t) = std::iter::once(m).chain(above).find(|t| t.status == "cancelled") {
        return not_yet(format!("{} was dropped", t.label));
    }
    if let Some(t) = std::iter::once(m).chain(above).find(|t| t.paused) {
        return not_yet(format!("{} is paused", t.label));
    }
    // (what failed or is blocked, and not under a ticket that was closed: nobody waits for that any more)
    let by: HashMap<i64, &Task> = below.iter().map(|t| (t.id, t)).collect();
    let over = |t: &Task| t.parent.and_then(|p| by.get(&p).copied());
    let open = |t: &Task| std::iter::successors(over(t), |a| over(a)).take(below.len()).all(|a| a.status != "done" && a.status != "cancelled");
    let aside: Vec<&Task> = below.iter().filter(|t| (t.status == "failed" || t.status == "blocked") && open(t)).collect();
    let aside = (!aside.is_empty()).then(|| format!("{} failed or is blocked beneath it: kfk task cancel <ticket> for each whose work is not needed", some_labels(&aside)));
    if m.status != "done" {
        return not_yet(match stand {
            _ if m.status == "blocked" || m.status == "failed" => {
                let first = m.result.lines().next().map(|r| format!(": {}", r.chars().take(100).collect::<String>())).unwrap_or_default();
                format!("it is {}{first}", m.status)
            }
            Some(Stand::Finished) => format!("its own check has not passed: kfk task done {}", m.label),
            Some(Stand::Stuck) if aside.is_some() => aside.unwrap_or_default(),
            Some(Stand::CanStart) => "a task beneath it can start".into(),
            stand => format!("it is {}", stand.map_or(m.status.clone(), |s| s.words().into())),
        });
    }
    if s.open_children(m.id)? > 0 {
        return not_yet("there is open work beneath it".into());
    }
    if let Some(said) = closed.and_then(|c| c.refused.as_ref()) {
        return not_yet(format!("its check was run again and refused it ({said}): kfk task done {}", m.label));
    }
    let closed = closed.map_or(m.updated, |c| c.at);
    let mut late = vec![];
    for t in s.work_beneath(below)?.into_iter().filter(|t| t.updated > closed) {
        if s.passed_at(t)?.unwrap_or(t.updated) > closed {
            late.push(t);
        }
    }
    if !late.is_empty() {
        return not_yet(format!("{} was done after it was closed: kfk task done {} runs its check again", some_labels(&late), m.label));
    }
    Ok(aside.map_or((State::Ready, None), |why| (State::Held, Some(why))))
}
