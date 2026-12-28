//! a terminal on a node: whether a page may show one, and whether a request may open one
use crate::i18n::{msg, tr};
use crate::probe::Probe;
use anyhow::{anyhow, Result};
use kfk_store::{Store, TaskFilter};
use kfk_term::{admit, attach_args, seat_ok, usable, Ask};

/// can this server offer terminals? the reason when it cannot
pub fn shell_usable(s: &Store, local: bool) -> Result<(), &'static str> {
    usable(s.cfg("web_shell") != "off", local).map_err(|d| d.why())
}

pub struct ShellView {
    pub seat: String,
    /// up | dead | down | stopped | unknown
    pub state: String,
    pub usable: Result<(), &'static str>,
}

/// the page that holds nothing but one node's terminal
pub fn shell_view(s: &Store, p: &dyn Probe, local: bool, name: &str) -> Result<ShellView> {
    let seat = s.seat(name)?.ok_or_else(|| anyhow!("no node {name}"))?;
    Ok(ShellView { state: p.node_state(s, &seat), seat: seat.seat, usable: shell_usable(s, local) })
}

/// a node to pick on the page of several terminals
pub struct TermRow {
    pub seat: String,
    /// up | dead | down | stopped | unknown
    pub state: String,
    /// its open milestones, by label and title: which node a reader wants is mostly a matter of what it works on
    pub on: String,
}

impl TermRow {
    /// it has a window in the fleet's tmux session, so a terminal can be opened on it
    pub fn has_terminal(&self) -> bool {
        has_window(&self.state)
    }
}

pub struct TermsView {
    pub usable: Result<(), &'static str>,
    pub nodes: Vec<TermRow>,
}

/// the page that shows the terminals of the nodes a reader picks: every node there is
pub fn terms_view(s: &Store, p: &dyn Probe, local: bool) -> Result<TermsView> {
    let (usable, mut nodes) = (shell_usable(s, local), vec![]);
    for seat in s.seats()? {
        let own = s.tasks(&TaskFilter { owner: Some(seat.seat.clone()), kind: Some("milestone".into()), open: true, ..Default::default() })?;
        let on = own.iter().map(|t| format!("{} {}", t.label, t.title)).collect::<Vec<_>>().join(" · ");
        nodes.push(TermRow { state: p.node_state(s, &seat), on, seat: seat.seat });
    }
    Ok(TermsView { usable, nodes })
}

/// a node's window is there while claude runs in it (up) and after claude has ended (dead)
pub fn has_window(state: &str) -> bool {
    matches!(state, "up" | "dead")
}

/// why no terminal is shown for a node in this state
pub fn no_terminal(state: &str) -> &'static str {
    if state == "unknown" { "tmux does not show this node." } else { "The node is not up." }
}

pub struct Open<'a> {
    pub local: bool,
    pub seat: &'a str,
    pub host: Option<&'a str>,
    pub origin: Option<&'a str>,
    /// the tmux socket name, when the fleet is not on the default server
    pub socket: Option<&'a str>,
    /// tells this terminal's tmux session from the others
    pub id: &'a str,
}

/// the tmux command for a terminal request, or the HTTP status and the reason it is refused
pub fn shell_open(s: &Store, p: &dyn Probe, o: &Open) -> Result<Vec<String>, (u16, String)> {
    admit(&Ask { enabled: s.cfg("web_shell") != "off", local: o.local, host: o.host, origin: o.origin }).map_err(|d| (403, tr(d.why()).to_string()))?;
    let seat = Some(o.seat).filter(|n| seat_ok(n)).and_then(|n| s.seat(n).ok().flatten()).ok_or_else(|| (404, msg("There is no node {seat}.", &[("seat", o.seat)])))?;
    match p.node_state(s, &seat).as_str() {
        state if has_window(state) => Ok(attach_args(o.socket, &s.cfg("tmux_session"), &seat.seat, o.id)),
        "unknown" => Err((409, msg("tmux shows no window of {seat}, but its process is alive: no terminal can be opened on it now.", &[("seat", &seat.seat)]))),
        state => Err((409, msg("{seat} is {state}, so it has no terminal. Start the fleet with kfk up. cos starts orchestrators.", &[("seat", &seat.seat), ("state", tr(state))]))),
    }
}
