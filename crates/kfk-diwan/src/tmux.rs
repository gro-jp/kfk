//! the tmux session that holds the nodes
use crate::prelude::*;
use std::os::unix::process::ExitStatusExt;

/// the exit status that stands for a tmux that could not be run, as a shell has it
const NOT_RUN: i32 = 127;

/// What tmux answers. Where it cannot be run (it is not on the PATH, or the machine starts no process now), that is an
/// answer like any refusal, and says why.
pub fn tmux(args: &[&str]) -> Output {
    let mut c = Command::new("tmux");
    if let Ok(s) = std::env::var("KFK_TMUX_SOCKET") {
        c.args(["-L", &s]);
    }
    c.args(args).output().unwrap_or_else(|e| Output { status: ExitStatusExt::from_raw(NOT_RUN << 8), stdout: vec![], stderr: format!("tmux could not be run: {e}").into_bytes() })
}

/// What tmux says of a session or a window.
#[derive(Debug, PartialEq)]
pub enum There {
    Yes,
    Gone,
    /// tmux could not be asked, for this reason: whether it is there is not known
    Unasked(String),
}

fn there(args: &[&str]) -> There {
    let o = tmux(args);
    match o.status.code() {
        Some(0) => There::Yes,
        Some(NOT_RUN) => There::Unasked(String::from_utf8_lossy(&o.stderr).trim().to_string()),
        _ => There::Gone,
    }
}

pub fn session_there(s: &Store) -> There {
    there(&["has-session", "-t", &format!("={}", s.cfg("tmux_session"))])
}

pub fn window_there(s: &Store, seat: &str) -> There {
    there(&["list-panes", "-t", &format!("={}:={}", s.cfg("tmux_session"), seat)])
}

pub fn session_up(s: &Store) -> bool {
    session_there(s) == There::Yes
}

/// up (claude alive in its window) | dead (window there, claude gone) | down (no window) | stopped (by design) |
/// unknown (tmux shows no window, but claude is alive: the node is at work where kfk does not see it, and is not to
/// be started a second time)
pub fn node_state(s: &Store, seat: &Seat) -> &'static str {
    if seat.state != "up" {
        "stopped"
    } else if window_there(s, &seat.seat) != There::Yes {
        if seat.at_work() { "unknown" } else { "down" }
    } else if seat.pid.map(alive).unwrap_or(false) {
        "up"
    } else {
        "dead"
    }
}

/// The directory a node's window stands in now. Asked only of a node that is up: for a window that is not there
/// tmux answers with another one.
pub fn pane_dir(s: &Store, seat: &str) -> String {
    let o = tmux(&["display-message", "-p", "-t", &format!("={}:={}", s.cfg("tmux_session"), seat), "#{pane_current_path}"]);
    String::from_utf8_lossy(&o.stdout).trim().to_string()
}

/// the visible text of a node's pane
pub fn capture(s: &Store, seat: &str) -> String {
    let o = tmux(&["capture-pane", "-p", "-t", &format!("={}:={}", s.cfg("tmux_session"), seat)]);
    String::from_utf8_lossy(&o.stdout).into_owned()
}

/// How long ago someone last typed in a node's window: the youngest activity of the terminals that show it now,
/// with `kfk attach` or in the web view (`typed_ago_in` reads what tmux says). `None`: nobody has it open.
pub fn typed_ago(s: &Store, seat: &str) -> Option<f64> {
    let o = tmux(&["list-clients", "-F", CLIENTS]);
    typed_ago_in(&String::from_utf8_lossy(&o.stdout), &s.cfg("tmux_session"), seat, now())
}
