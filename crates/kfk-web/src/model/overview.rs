//! the fleet at a glance
use super::tree::{board, forest};
use crate::lane::{lane, live, Lane};
use crate::probe::Probe;
use anyhow::Result;
use kfk_report::Column;
use kfk_store::{Run, Seat, Store, Task};
use kfk_usage::{util, LOGIN};
use kfk_util::now;
use crate::i18n::{msg, tr};

pub struct NodeRow {
    pub seat: Seat,
    pub state: String,
    pub account: String,
    pub util: Option<f64>,
    pub reset: Option<f64>,
    /// the context size at which the node compacts
    pub window: i64,
    pub running: i64,
    pub todo: i64,
    pub blocked: i64,
}

impl NodeRow {
    /// What diwan noted on it, while it holds. (That its process is alive holds no longer once that has ended, though
    /// diwan has not looked since; nor that tmux does not show it, once it does.)
    pub fn note(&self) -> Option<String> {
        let holds = match self.state.as_str() {
            "unknown" => self.seat.note != kfk_diwan::NOT_SEEN || self.seat.at_work(),
            "up" => self.seat.note != kfk_diwan::NOT_SEEN,
            _ => false,
        };
        (holds && !self.seat.note.is_empty()).then(|| node_note(&self.seat.note))
    }
}

pub struct AgentRow {
    pub run: Run,
    /// the label of the task it works on
    pub label: String,
    pub title: String,
    /// the label of the ticket that task is under
    pub under: Option<String>,
}

/// a ticket with its lane and, when it holds others, how far they are
pub struct Card {
    pub task: Task,
    pub lane: Lane,
    /// it, or something beneath it, waits for a decision of the owner; true also while it stands in Paused
    pub asks: bool,
    pub done: usize,
    pub total: usize,
    pub running: usize,
}

pub struct Need {
    pub who: String,
    pub what: String,
    pub href: String,
}

pub struct Overview {
    /// `None`: tmux gives no answer
    pub fleet_up: Option<bool>,
    pub diwan: bool,
    pub project: String,
    pub home: String,
    pub nodes: Vec<NodeRow>,
    pub agents: Vec<AgentRow>,
    pub max_agents: i64,
    /// how many goals and milestones stand in each lane of the board, left to right
    pub lanes: Vec<(Lane, usize)>,
    pub needs: Vec<Need>,
    /// the last 24 hours, as Analytics shows them
    pub day: Column,
    pub now: f64,
}

pub fn account_label(s: &Store, slot: Option<i64>) -> String {
    match slot {
        None | Some(LOGIN) => crate::i18n::tr("saved login").into(),
        Some(n) => s.account(n).ok().flatten().map(|a| format!("{n} · {}", a.label)).unwrap_or_else(|| n.to_string()),
    }
}

/// a slot as a short word
pub fn account_label_short(slot: i64) -> String {
    if slot == LOGIN { crate::i18n::tr("login").into() } else { slot.to_string() }
}

/// the account an attempt ran on: its slot, and that it was on an API key where it was
pub fn ran_on(run: &kfk_store::Run) -> String {
    let slot = account_label_short(run.slot);
    if run.on_key() { format!("{slot} · {}", crate::i18n::tr("API key")) } else { slot }
}

pub fn node_row(s: &Store, p: &dyn Probe, seat: Seat) -> Result<NodeRow> {
    let (u, reset) = s.account(seat.slot.unwrap_or(LOGIN))?.map(|a| util(&a.wins, &seat.model, now())).unwrap_or((None, None));
    let (running, todo, blocked) = s.open_counts(&seat.seat)?;
    Ok(NodeRow { state: p.node_state(s, &seat), account: account_label(s, seat.slot), util: u, reset, window: seat.compacts_at(s.cfgi(if seat.role == "cos" { "cos_compact" } else { "orch_compact" })), running, todo, blocked, seat })
}

pub fn card(s: &Store, task: Task) -> Result<Card> {
    let all = s.descendants(task.id)?;
    let below = live(&all);
    let mine: Vec<&&Task> = below.iter().filter(|k| k.parent == Some(task.id)).collect();
    Ok(Card { lane: lane(&task, &below, s.held_by(task.id)?.is_some()), asks: lane(&task, &below, false) == Lane::NeedsYou, done: mine.iter().filter(|k| k.status == "done").count(), total: mine.len(), running: below.iter().filter(|k| k.status == "running").count(), task })
}

/// the agents at work now, each with the task it is on
pub fn agents(s: &Store) -> Result<Vec<AgentRow>> {
    let mut agents = vec![];
    // (not an attempt whose check only waits for something outside: it has no agent at work)
    for run in s.running()?.into_iter().filter(|r| r.pending_since.is_none()) {
        let task = s.task(run.task).ok();
        let under = task.as_ref().and_then(|t| t.parent).and_then(|p| s.task(p).ok()).map(|p| p.label);
        agents.push(AgentRow { label: task.as_ref().map(|t| t.label.clone()).unwrap_or_default(), title: task.map(|t| t.title).unwrap_or_default(), under, run });
    }
    Ok(agents)
}

/// What diwan noted on a node's seat (`kfk_diwan::Wait::note`, kept in English in the store), in the reader's
/// language. A note this view does not know is shown as it is.
pub fn node_note(note: &str) -> String {
    const HELD: &str = "; diwan restarted it 3 times in the last hour, and does not move it before ";
    match note.strip_prefix(kfk_diwan::Wait::Limit.note()).and_then(|rest| rest.strip_prefix(HELD)) {
        Some(time) => msg("its account hit a usage limit; diwan restarted it 3 times in the last hour, and does not move it before {time}", &[("time", time)]),
        None => tr(note).to_string(),
    }
}

pub fn overview(s: &Store, p: &dyn Probe) -> Result<Overview> {
    let t = now();
    let nodes = s.seats()?.into_iter().map(|seat| node_row(s, p, seat)).collect::<Result<Vec<_>>>()?;
    let f = forest(s)?;
    let mut needs: Vec<Need> = nodes.iter().filter_map(|n| Some(Need { who: n.seat.seat.clone(), what: n.note()?, href: format!("/node/{}", n.seat.seat) })).collect();
    // a milestone, or a task that stands alone, that waits for the owner; the question is on it or on something beneath it.
    // A goal is listed when the question is its own (one under it is listed with its milestone).
    for i in f.items.iter().rev().filter(|i| i.asks && i.lane != Lane::Done && i.lane != Lane::Dropped && (i.task.kind == "milestone" || (i.task.kind == "task" && i.parent.is_none()) || (i.task.kind == "goal" && i.task.status == "blocked"))) {
        let ask = std::iter::once(&i.task).chain(s.descendants(i.task.id)?.iter()).find(|k| k.status == "blocked").map(|k| k.result.clone()).unwrap_or_default();
        needs.push(Need { who: i.task.label.clone(), what: if ask.is_empty() { i.task.title.clone() } else { ask }, href: format!("/task/{}", i.task.label) });
    }
    let lanes = board(&f, 2).into_iter().map(|(l, v)| (l, v.len())).collect();
    Ok(Overview { fleet_up: p.fleet_up(s), diwan: p.diwan(s), project: s.cfg("project_dir"), home: s.kh.clone(), nodes, agents: agents(s)?, max_agents: s.cfgi("max_agents"), lanes, needs, day: kfk_report::column(s, kfk_report::begins(1.0, t), t)?, now: t })
}
