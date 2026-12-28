//! the tmux session that holds the nodes
use crate::prelude::*;
use std::os::unix::process::ExitStatusExt;

/// What tmux answers. Where it cannot be run (it is not on the PATH, or the machine starts no process now), that is an
/// answer like any refusal, and says why.
pub fn tmux(args: &[&str]) -> Output {
    let mut c = Command::new("tmux");
    if let Ok(s) = std::env::var("KFK_TMUX_SOCKET") {
        c.args(["-L", &s]);
    }
    c.args(args).output().unwrap_or_else(|e| Output { status: ExitStatusExt::from_raw(1 << 8), stdout: vec![], stderr: format!("tmux could not be run: {e}").into_bytes() })
}

pub fn session_up(s: &Store) -> bool {
    tmux(&["has-session", "-t", &format!("={}", s.cfg("tmux_session"))]).status.success()
}

pub fn window_up(s: &Store, seat: &str) -> bool {
    tmux(&["list-panes", "-t", &format!("={}:={}", s.cfg("tmux_session"), seat)]).status.success()
}

/// up (claude alive in its window) | dead (window there, claude gone) | down (no window) | stopped (by design)
pub fn node_state(s: &Store, seat: &Seat) -> &'static str {
    if seat.state != "up" {
        "stopped"
    } else if !window_up(s, &seat.seat) {
        "down"
    } else if seat.pid.map(alive).unwrap_or(false) {
        "up"
    } else {
        "dead"
    }
}

/// the visible text of a node's pane
/// The directory a node's window stands in now. Asked only of a node that is up: for a window that is not there
/// tmux answers with another one.
pub fn pane_dir(s: &Store, seat: &str) -> String {
    let o = tmux(&["display-message", "-p", "-t", &format!("={}:={}", s.cfg("tmux_session"), seat), "#{pane_current_path}"]);
    String::from_utf8_lossy(&o.stdout).trim().to_string()
}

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
