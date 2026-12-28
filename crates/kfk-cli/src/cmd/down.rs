//! kfk down: taking the fleet down so that `kfk up` goes on with the work (docs/shutdown.md)
use crate::cli::DownArgs;
use crate::ctx::Ctx;
use anyhow::{anyhow, bail, Result};
use kfk_diwan as dw;

/// diwan is asked to stop, and waited for a moment: a round it is in could start a node again that is being stopped
fn stop_diwan(c: &Ctx) {
    println!("{}", dw::diwan_stop(&c.s.kh));
    for _ in 0..40 {
        if dw::diwan_pid(&c.s.kh).is_none() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

/// one line that names processes that are still there
fn still(what: &str, pids: &[i64]) {
    if !pids.is_empty() {
        println!("kfk: still there after being asked to stop: {what} {}", pids.iter().map(|p| p.to_string()).collect::<Vec<_>>().join(", "));
    }
}

/// Take the fleet down (docs/shutdown.md). Held first, so that nothing new starts. Then the nodes, each between two
/// turns, while the agents are still at work: no node sees work taken from under it, and none is told of an agent
/// that ended. Then the agents: ended with `--stop`, waited for with `--finish`. Last the runners that hold a task
/// with no attempt, and the loops, whose records stay for `kfk up`.
pub fn down(c: &Ctx, a: DownArgs) -> Result<i32> {
    // A node that ran this would stop its own window in the middle of it, and this command with it.
    if let Some(seat) = std::env::var("KFK_SEAT").ok().filter(|n| !n.is_empty()) {
        bail!("kfk down is the owner's to run, in a terminal of their own: run by {seat} it would stop the node that runs it, and itself halfway. Nothing was changed.");
    }
    // (looked at before anything is changed: a node that tmux does not show cannot be stopped)
    if let (dw::There::Unasked(why), true) = (dw::session_there(&c.s), c.s.seats()?.iter().any(|s| s.state == "up")) {
        bail!("{why}: no node can be stopped. Nothing was changed");
    }
    let unseen = dw::unseen(&c.s)?;
    if !unseen.is_empty() {
        bail!("{}. Nothing was changed", dw::not_seen(&unseen));
    }
    if a.nodes {
        // as it always was: the nodes only, at once. What runs goes on by itself, and nothing is held.
        stop_diwan(c);
        for s in c.s.seats()?.into_iter().filter(|s| s.state == "up") {
            dw::stop_node(&c.s, &s.seat, "kfk down --nodes").map_err(|e| anyhow!("{e}. diwan is stopped: kfk down --nodes again, or kfk up to go on"))?;
            // (not `stopped`: what this command stops with open work, `kfk up` starts again)
            c.s.seat_state(&s.seat, "down")?;
        }
        println!("down: nodes stopped; the fleet is not held, and the work that is running goes on without them");
        return Ok(0);
    }
    // (with --stop the agents are ended after the nodes are down: until then they are left as --finish leaves them)
    // A fleet that is found gone as a whole (after a logout, say) is taken down like any other. Its loops went with
    // it: once the fleet is held they are marked, as the ones are that this command ends, and kfk up starts them.
    let gone = c.s.fleet_hold()?.is_none() && super::resume::fleet_is_gone(c)?;
    let held = kfk_engine::hold_fleet(&c.s, if a.stop || a.finish { kfk_store::How::Finish } else { kfk_store::How::IfIdle })?;
    if !held.held {
        held.at_work.iter().for_each(|l| eprintln!("  {l}"));
        bail!("{} attempt(s) are running (agents, or checks that wait). kfk down --stop ends them now: their attempts are not counted, and their tasks wait in the queue for kfk up. kfk down --finish lets them finish first. Nothing was changed.", held.at_work.len());
    }
    if gone {
        kfk_engine::keep_loops(&c.s)?;
    }
    println!("kfk: the fleet is held: nothing new starts until kfk up");
    if a.stop && !held.at_work.is_empty() {
        println!("kfk: {} attempt(s) are running: they are ended once the nodes are down", held.at_work.len());
    }
    // A `kfk up` that is run while this command waits lifts the hold. The fleet is up again from there, and this
    // command takes nothing more down: it looks before each step, and ends with what it found. Its hold is known
    // by since when it is on, as it was read when the fleet was held: no hold at all is not this one's, nor is one
    // that was set after it was lifted.
    let since = held.since.unwrap_or_default();
    let lifted = || -> Result<bool> { Ok(c.s.fleet_hold()?.map(|h| h.since) != Some(since)) };
    let left = || -> Result<i32> {
        println!("kfk: the hold was lifted while this waited (kfk up): the fleet is up again, and nothing more is taken down");
        Ok(1)
    };
    stop_diwan(c);
    if !dw::wind_down(&c.s, since, c.s.cfgi("down_wait_s") as f64, &mut |said| println!("kfk: {said}")).map_err(|e| anyhow!("{e}. The fleet stays held and diwan is stopped: kfk down again, or kfk up to go on"))? || lifted()? {
        return left();
    }
    if a.stop {
        // (under this command's hold only: a fleet that was brought up meanwhile is not held again)
        let Some(cut) = kfk_engine::cut_fleet(&c.s, since)? else { return left() };
        if cut.stopped > 0 {
            println!("kfk: {} agent(s) stopped; their attempts are not counted, and their tasks are back in the queue", cut.stopped);
        }
        // only asked: known by a process group's id alone, with no runner alive to vouch for it
        still("process", &cut.still);
    } else if a.finish && !finish(c, &lifted)? {
        return left();
    }
    if lifted()? {
        return left();
    }
    // A runner that holds a task with no attempt waits for the hold to be lifted; and so does every loop. Neither
    // would outlive a restart of the machine, and a task whose runner died is counted as one. So they are let go
    // here: the tasks are queued and nobody's, and the loops stay on record, by which kfk up starts them again.
    // (long enough for a runner whose attempt has just ended to give its last word on its task first)
    kfk_engine::release(&c.s, 5 + kfk_store::SETTLE_S as u64)?;
    // (that took a while: a fleet that was brought up meanwhile keeps its loops)
    if lifted()? {
        return left();
    }
    let (ended, there) = kfk_engine::end_loops(&c.s, 5)?;
    still("loop process", &there);
    // (the loops that were ended are marked: a kfk up that lifted the hold meanwhile starts them once this has
    // ended. This is no fleet that is down, and nothing more is stopped)
    if lifted()? {
        return left();
    }
    let _ = kfk_engine::recover(&c.s);
    if a.all {
        println!("{}", kfk_web::web_stop(&c.s.kh));
        println!("{}", if kfk_logs::stop(&c.s) { "PostgreSQL stopped" } else { "PostgreSQL was not running" });
    }
    let loops = match ended.len() {
        0 => String::new(),
        1 => "; 1 loop of kfk exec ended, and is started again by kfk up".to_string(),
        n => format!("; {n} loops of kfk exec ended, and are started again by kfk up"),
    };
    println!("down: nodes stopped{loops}; tasks, accounts and history are untouched. kfk up goes on with the work.");
    Ok(0)
}

/// `kfk down --finish`: wait until no attempt is running. An attempt whose check fails has its runner go on to the
/// next one, which the hold does not let begin: that task is let go of, and waits in the queue for `kfk up`.
/// False when the hold was lifted while this waited (`lifted`): the wait is over, and nothing more is let go of.
fn finish(c: &Ctx, lifted: &dyn Fn() -> Result<bool>) -> Result<bool> {
    let mut last = usize::MAX;
    for round in 0u64.. {
        if lifted()? {
            return Ok(false);
        }
        kfk_engine::release(&c.s, 0)?;
        // (diwan is stopped: nobody else looks for a runner that died meanwhile)
        if round % 10 == 9 {
            let _ = kfk_engine::recover(&c.s);
        }
        let at_work = kfk_engine::attempts_at_work(&c.s)?;
        if at_work.is_empty() {
            break;
        }
        if at_work.len() != last {
            println!("kfk: waiting for {} attempt(s) to finish (interrupt, and kfk down --stop ends them now):", at_work.len());
            at_work.iter().for_each(|l| println!("  {l}"));
            last = at_work.len();
        }
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
    Ok(true)
}
