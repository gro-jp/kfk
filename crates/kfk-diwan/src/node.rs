//! starting and stopping nodes
use crate::prelude::*;

/// how long a node whose window was closed a moment ago is given to end
const ENDING_S: f64 = 5.0;

/// End what is left of a node whose window was closed: its Claude Code did not end with it. `kfk _node`, which ran in
/// the window and started it, is gone, so no tmux shows it and nobody can reach it. (The process of a node in another
/// tmux still has its `kfk _node`, and is left alone.) True when there was such a one.
pub fn end_left_over(seat: &Seat) -> bool {
    let Some(pid) = seat.pid.filter(|pid| seat.at_work() && kfk_util::left_over(*pid)) else { return false };
    unsafe { libc::kill(pid as i32, libc::SIGKILL) };
    true
}

/// The nodes that `look` finds at work without a window. One whose window was closed a moment ago is about to end, and
/// is waited for; what is left over then is ended.
fn still_there(look: &dyn Fn() -> Result<Vec<Seat>>) -> Result<Vec<Seat>> {
    let mut end = now() + ENDING_S;
    let mut again = true;
    loop {
        let seats = look()?;
        if seats.is_empty() {
            return Ok(seats);
        }
        if now() >= end {
            let ended = seats.iter().filter(|seat| end_left_over(seat)).count();
            if ended == 0 || !std::mem::replace(&mut again, false) {
                return Ok(seats);
            }
            end = now() + ENDING_S;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
}

/// The seats of which tmux shows no window though their process is alive (`node_state`: unknown).
pub fn unseen(s: &Store) -> Result<Vec<Seat>> {
    still_there(&|| Ok(s.seats()?.into_iter().filter(|seat| node_state(s, seat) == "unknown").collect()))
}

/// No window of a seat was seen: an error where its node is at work all the same.
fn ended(s: &Store, seat: &str, then: &str) -> Result<()> {
    let there = still_there(&|| Ok(s.seat(seat)?.into_iter().filter(Seat::at_work).collect()))?;
    if there.is_empty() { Ok(()) } else { bail!("{}: {then}", not_seen(&there)) }
}

pub fn start_node(s: &Store, seat: &str, resume: Option<&str>) -> Result<()> {
    let (sess, exe) = (s.cfg("tmux_session"), std::env::current_exe()?);
    let mut dir = s.cfg("project_dir");
    if dir.is_empty() {
        dir = std::env::current_dir()?.to_string_lossy().into_owned();
    }
    let q = |x: &str| format!("'{}'", x.replace('\'', "'\\''"));
    let mut cmd = format!("{} _node {}", q(&exe.to_string_lossy()), seat);
    if let Some(why) = resume {
        cmd += &format!(" --resume {}", q(why));
    }
    let mut env: Vec<String> = vec![];
    for k in ["PATH", "HOME", "LANG", "KFK_HOME", "KFK_CLAUDE", "KFK_TOKEN_FILE", "KFK_TMUX_SOCKET", "LLVM_PROFILE_FILE"] {
        if let Ok(v) = std::env::var(k) {
            env.extend(["-e".to_string(), format!("{k}={v}")]);
        }
    }
    let envr: Vec<&str> = env.iter().map(|x| x.as_str()).collect();
    let target = format!("={sess}:={seat}");
    let was = s.seat(seat)?.and_then(|x| x.pid);
    let refused = |why: &str| anyhow!("tmux could not start {seat}: {why}");
    // (a tmux that cannot be asked says nothing of a window, and neither does one that shows none of a node at work)
    let session = session_there(s);
    let window = if session == There::Yes { window_there(s, seat) } else { There::Gone };
    for said in [&session, &window] {
        if let There::Unasked(why) = said {
            return Err(refused(why));
        }
    }
    if window == There::Gone {
        ended(s, seat, "it is not started a second time")?;
    }
    let o = if session == There::Gone {
        tmux(&[&["new-session", "-d", "-s", &sess, "-n", seat, "-c", &dir, "-x", "220", "-y", "50"], &envr[..], &[&cmd]].concat())
    } else if window == There::Yes {
        tmux(&[&["respawn-window", "-k", "-t", &target, "-c", &dir], &envr[..], &[&cmd]].concat())
    } else {
        tmux(&[&["new-window", "-d", "-t", &format!("={sess}:"), "-n", seat, "-c", &dir], &envr[..], &[&cmd]].concat())
    };
    // (The seat stays as it is then: a node that is at work is not lost to a tmux that does not answer. One whose
    // session was given up for this has no process on record any more, `Store::seat_renewed`, and is started again.)
    if is_late(&o) {
        // It was given the order, and carries it out once it goes on: the node is one that starts. (A process that is on
        // record stays so: it is alive until then, and for longer if that tmux is ended before it gets to the order.)
        eprintln!("kfk: {}: {seat} starts once it does", String::from_utf8_lossy(&o.stderr));
        return s.seat_starting(seat, None);
    } else if !o.status.success() {
        return Err(refused(String::from_utf8_lossy(&o.stderr).trim()));
    }
    s.seat_starting(seat, was)?;
    Ok(())
}

pub fn stop_node(s: &Store, seat: &str, why: &str) -> Result<()> {
    let refused = |why: &str| anyhow!("tmux could not stop {seat}: {why}");
    match window_there(s, seat) {
        There::Yes => {
            let o = tmux(&["kill-window", "-t", &format!("={}:={}", s.cfg("tmux_session"), seat)]);
            // (one that closed by itself in this moment is what was wanted)
            if !o.status.success() && window_there(s, seat) != There::Gone {
                return Err(refused(String::from_utf8_lossy(&o.stderr).trim()));
            }
        }
        There::Unasked(why) => return Err(refused(&why)),
        There::Gone => {}
    }
    // (while its process is on record: once the seat is stopped, nothing would tell a start that it is still there)
    ended(s, seat, "it was not stopped")?;
    s.seat_state(seat, "stopped")?;
    s.event(None, "node-stop", &format!("{seat}: {why}"));
    Ok(())
}

/// Stop every node that is up, for `kfk down`, and mark each as one that `kfk up` starts again (`down`). A node that
/// is in no turn is stopped at once. One in the middle of a turn is waited for until that turn has ended, by what
/// its hooks say (`Seat::turn`): the hold on the fleet has it told to end the turn (`WOUND`). What is still in a
/// turn after `wait_s` seconds is stopped as it is; its session is on disk up to its last step, and is taken up
/// from there. `say` is given what there is to tell the owner.
///
/// This is done under the hold that is on the fleet since `since`, which is the caller's. False when that hold is
/// there no longer (a `kfk up`, run while this waited or before it began): the nodes are up again, or about to
/// be, and none is stopped from there on.
pub fn wind_down(s: &Store, since: f64, wait_s: f64, say: &mut dyn FnMut(String)) -> Result<bool> {
    let (end, mut told) = (now() + wait_s, false);
    let hold = Some(since);
    loop {
        if s.fleet_hold()?.map(|h| h.since) != hold {
            return Ok(false);
        }
        let mut waiting = vec![];
        for seat in s.seats()?.into_iter().filter(|x| x.state == "up") {
            let in_turn = seat.turn.is_some() && matches!(node_state(s, &seat), "up" | "unknown");
            if in_turn && now() < end {
                waiting.push(seat.seat);
                continue;
            }
            // (looked at before each one: once the hold is lifted, no further node is stopped)
            if s.fleet_hold()?.map(|h| h.since) != hold {
                return Ok(false);
            }
            stop_node(s, &seat.seat, if in_turn { "kfk down, in the middle of a turn" } else { "kfk down" })?;
            s.seat_state(&seat.seat, "down")?;
            if in_turn {
                say(format!("{} was stopped in the middle of a turn: it did not end within {}s (the setting down_wait_s)", seat.seat, wait_s as i64));
            }
        }
        if waiting.is_empty() {
            return Ok(true);
        }
        if !std::mem::replace(&mut told, true) {
            say(format!("waiting for {} to end {} (up to {}s)", waiting.join(", "), if waiting.len() == 1 { "its turn" } else { "their turns" }, wait_s as i64));
        }
        std::thread::sleep(std::time::Duration::from_millis(500));
    }
}

/// Start an orchestrator on demand (cos calls this through `kfk orch start`); returns its name. The accounts are
/// asked first, which takes seconds; the name is chosen after that, so that it is marked up a moment after it was
/// chosen, and two that start at once do not get the same one.
pub fn orch_start(s: &Store, vault: &dyn Vault, model: Option<&str>, effort: Option<&str>) -> Result<String> {
    let max = s.cfgi("max_orchestrators");
    let full = || anyhow!("all {max} orchestrators are up; route the milestone to one of them (kfk status)");
    s.free_orch(max)?.ok_or_else(full)?;
    let (dm, de) = (s.cfg("orch_model"), s.cfg("orch_effort"));
    let (model, effort) = (model.unwrap_or(&dm), effort.unwrap_or(&de));
    let asked = warm(s, vault, &[model], s.cfgi("probe_fresh_s") as f64)?;
    answers(s).map_err(|e| anyhow!("{e}: no orchestrator was started"))?;
    let name = s.free_orch(max)?.ok_or_else(full)?;
    s.put_seat(&name, "orch", model, effort)?;
    // The name may be one that still owns open work (its node was stopped with it): the new session is told to pick
    // that up. Otherwise what the node that had the name left for a next session is not for this one.
    if s.busy(&name)? {
        s.seat_renewed(&name, "its node was started again with kfk orch start")?;
    } else {
        s.seat_forget(&name)?;
    }
    s.seat_fresh(&name)?; // a fresh context, and a fresh choice of account
    let p = place_asked(s, vault, &name, None, &asked)?;
    if let Some(why) = p.barred {
        bail!("{why}; {name} is not started without its token");
    }
    start_node(s, &name, None)?;
    Ok(name)
}
