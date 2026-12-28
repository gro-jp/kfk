//! the tmux session that holds the nodes
use crate::prelude::*;
use std::os::unix::process::ExitStatusExt;
use std::process::Child;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// the exit statuses that stand for a tmux that could not be run, and for one that did not answer, as a shell has them
const NOT_RUN: i32 = 127;
const LATE: i32 = 124;

/// How long tmux is given to answer a question, and to carry out what starts or ends a window: a machine that has just
/// started, or a tmux configuration with much in it, takes its time over that.
const ASK_S: u64 = 10;
const ACT_S: u64 = 30;
/// how long the question that got no answer is left waiting for one before another is sent in its place
const AGAIN: Duration = Duration::from_secs(600);

/// A tmux that gave no answer. The client that asked is not ended: it ends by itself as tmux goes on (measured with
/// tmux 3.8), and while it waits no other is sent. Each one that was sent and ended would stay in the queue of a
/// server that hangs, and with 128 in it the next is told that there is no server.
struct Silence {
    waits: Option<(Child, Instant)>,
    /// when tmux was seen to go on
    over: Option<Instant>,
}
static SILENCE: Mutex<Silence> = Mutex::new(Silence { waits: None, over: None });

fn silence() -> std::sync::MutexGuard<'static, Silence> {
    SILENCE.lock().unwrap_or_else(|e| e.into_inner())
}

fn end(mut client: Child) {
    let _ = client.kill();
    let _ = client.wait();
}

/// Whether the question that got no answer still waits for one.
fn silent() -> bool {
    let mut it = silence();
    let Some((mut client, since)) = it.waits.take() else { return false };
    if matches!(client.try_wait(), Ok(None)) {
        if since.elapsed() < AGAIN {
            it.waits = Some((client, since));
            return true;
        }
        end(client);
    }
    it.over = Some(Instant::now());
    false
}

/// tmux has only just gone on: what it was told to open while it hung is only now coming up
pub fn just_back() -> bool {
    silence().over.is_some_and(|at| at.elapsed() < Duration::from_secs(20))
}

/// A command that ends leaves no question behind it. (An order that tmux was given stays given.)
pub fn hang_up() {
    if let Some((client, _)) = silence().waits.take() {
        end(client);
    }
}

/// What tmux answers. Where it cannot be run (it is not on the PATH, or the machine starts no process now), or gives no
/// answer in time, that is an answer like any refusal, and says why.
///
/// A tmux whose server hangs takes an order all the same, and carries it out once it goes on (measured with tmux 3.8):
/// one that starts or ends a window is given only after a question that was answered.
pub fn tmux(args: &[&str]) -> Output {
    let not = |status: i32, why: String| Output { status: ExitStatusExt::from_raw(status << 8), stdout: vec![], stderr: why.into_bytes() };
    let late = |secs: u64| not(LATE, format!("tmux did not answer within {secs}s"));
    let mut c = Command::new("tmux");
    if let Ok(s) = std::env::var("KFK_TMUX_SOCKET") {
        c.args(["-L", &s]);
    }
    if silent() {
        return late(ASK_S);
    }
    let secs = if matches!(args.first(), Some(&("new-session" | "new-window" | "respawn-window" | "kill-window"))) { ACT_S } else { ASK_S };
    match kfk_util::heard(c.args(args).stderr(std::process::Stdio::piped()), Duration::from_secs(secs)) {
        Ok(Ok(x)) => Output { status: x.status, stdout: x.out, stderr: x.err },
        Ok(Err(client)) => {
            // (of several that asked at the same moment, one is left waiting)
            if let Some((other, _)) = silence().waits.replace((client, Instant::now())) {
                end(other);
            }
            late(secs)
        }
        Err(e) => not(NOT_RUN, format!("tmux could not be run: {e}")),
    }
}

/// tmux gave no answer in time (`tmux`)
pub fn is_late(o: &Output) -> bool {
    o.status.code() == Some(LATE)
}

/// An error where tmux cannot be asked, or gives no answer: asked before something is changed that a start of a node
/// would have to follow.
pub fn answers(s: &Store) -> Result<()> {
    match session_there(s) {
        There::Unasked(why) => bail!("{why}"),
        _ => Ok(()),
    }
}

/// What tmux says of a session or a window.
#[derive(Debug, PartialEq)]
pub enum There {
    Yes,
    Gone,
    /// tmux could not be asked, or gave no answer, for this reason: whether it is there is not known
    Unasked(String),
}

fn there(args: &[&str]) -> There {
    let o = tmux(args);
    match o.status.code() {
        Some(0) => There::Yes,
        Some(NOT_RUN | LATE) => There::Unasked(String::from_utf8_lossy(&o.stderr).trim().to_string()),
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
    look(s, seat).unwrap_or(if seat.at_work() { "unknown" } else { "down" })
}

/// The same for who acts on it: an error where tmux cannot be asked, or gives no answer.
pub fn look(s: &Store, seat: &Seat) -> Result<&'static str> {
    if seat.state != "up" {
        return Ok("stopped");
    }
    Ok(match window_there(s, &seat.seat) {
        There::Unasked(why) => bail!("{why}"),
        There::Gone if seat.at_work() => "unknown",
        There::Gone => "down",
        There::Yes if seat.pid.map(alive).unwrap_or(false) => "up",
        There::Yes => "dead",
    })
}

/// The state of a node as it is shown: where tmux gives no answer it is not known of any that is to run, also of one
/// that has no process on record. (`node_state` tells those apart for who starts nodes.)
pub fn shown_state(s: &Store, seat: &Seat) -> &'static str {
    look(s, seat).unwrap_or("unknown")
}

/// What tmux prints; an error where it cannot be asked, or gives no answer. What it refuses is an empty text.
fn printed(args: &[&str]) -> Result<String> {
    let o = tmux(args);
    match o.status.code() {
        Some(NOT_RUN | LATE) => bail!("{}", String::from_utf8_lossy(&o.stderr).trim()),
        _ => Ok(String::from_utf8_lossy(&o.stdout).into_owned()),
    }
}

/// The directory a node's window stands in now. Asked only of a node that is up: for a window that is not there
/// tmux answers with another one.
pub fn pane_dir(s: &Store, seat: &str) -> Result<String> {
    Ok(printed(&["display-message", "-p", "-t", &format!("={}:={}", s.cfg("tmux_session"), seat), "#{pane_current_path}"])?.trim().to_string())
}

/// the visible text of a node's pane
pub fn capture(s: &Store, seat: &str) -> Result<String> {
    printed(&["capture-pane", "-p", "-t", &format!("={}:={}", s.cfg("tmux_session"), seat)])
}

/// How long ago someone last typed in a node's window: the youngest activity of the terminals that show it now,
/// with `kfk attach` or in the web view (`typed_ago_in` reads what tmux says). `None`: nobody has it open.
pub fn typed_ago(s: &Store, seat: &str) -> Result<Option<f64>> {
    Ok(typed_ago_in(&printed(&["list-clients", "-F", CLIENTS])?, &s.cfg("tmux_session"), seat, now()))
}
