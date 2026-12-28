//! a node's session: a new one (kfk fresh), what it leaves (kfk handoff), where the work stands (kfk brief)
use crate::ctx::Ctx;
use anyhow::{anyhow, bail, Result};
use kfk_store::{stage, Seat, HANDOFF_MAX};
use kfk_util::{ago, now};

/// the node that calls, if it is one
fn caller() -> Option<String> {
    std::env::var("KFK_SEAT").ok().filter(|n| !n.is_empty())
}

/// the seat a command is about: the one that is named, else the node that calls
fn seat_of(c: &Ctx, named: Option<String>) -> Result<Seat> {
    let name = named.or_else(caller).ok_or_else(|| anyhow!("name the seat (cos, o1, ...; kfk seat ls): only a node can leave it out"))?;
    c.s.seat(&name)?.ok_or_else(|| anyhow!("no seat {name} (kfk seat ls)"))
}

pub fn brief(c: &Ctx, seat: Option<String>) -> Result<i32> {
    println!("{}", kfk_report::brief(&c.s, &seat_of(c, seat)?, now())?);
    Ok(0)
}

pub fn handoff(c: &Ctx, text: Option<String>, seat: Option<String>) -> Result<i32> {
    // (a node that names itself writes its own)
    let own = caller().is_some_and(|me| seat.as_ref().is_none_or(|named| *named == me));
    let seat = seat_of(c, seat)?;
    let name = &seat.seat;
    let Some(text) = text else {
        match seat.handoff.as_str() {
            "" => println!("{name}: no hand-off"),
            text => println!("{name}: hand-off written {} ago\n{text}", ago(seat.handoff_at, now())),
        }
        return Ok(0);
    };
    let text = super::task::text(Some(text))?.trim().to_string();
    let n = text.chars().count();
    if n == 0 {
        bail!("the hand-off is empty: say what the next session has to know that no ticket holds");
    }
    if n > HANDOFF_MAX {
        bail!("the hand-off has {n} characters, and may have {HANDOFF_MAX}: leave out what tickets and their notes hold (kfk task note <label> \"...\" puts a fact on its ticket)");
    }
    // A node that writes its own ends its session with the turn where that session is due for a new one: asked
    // for, or grown. One that is small goes on, and what it wrote is kept for the session that follows it one day.
    let ends = if !own {
        None
    } else if seat.renew >= stage::DUE {
        Some(seat.renew_why.clone().unwrap_or_else(|| "a new session was asked for".into()))
    } else {
        kfk_diwan::turn_due(&c.s, &seat, seat.ctx, kfk_util::now())?
    };
    c.s.seat_handoff(name, &text, ends.as_deref())?;
    c.s.event(None, "handoff", &format!("{name}: {text}"));
    let then = match (own, &ends) {
        (true, Some(_)) => ". This session ends with this turn: stop now, and start nothing new. The next one goes on from kfk brief.",
        (true, None) => ". This session goes on: it is replaced once it has grown, and the next one is given what you wrote.",
        _ => "",
    };
    println!("{name}: hand-off kept ({n} characters){then}");
    Ok(0)
}

pub fn fresh(c: &Ctx, name: &str, at_once: bool) -> Result<i32> {
    let seat = c.s.seat(name)?.ok_or_else(|| anyhow!("no seat {name} (kfk seat ls)"))?;
    if seat.sid.is_none() {
        bail!("{name} has no session to replace: it starts with a new one (kfk seat ls)");
    }
    let keeps = |e: anyhow::Error| anyhow!("{e}: {name} keeps its session");
    let (up, why) = (kfk_diwan::look(&c.s, &seat).map_err(keeps)? == "up", "asked for with kfk fresh");
    if !up && seat.state == "up" && !kfk_diwan::may_renew(&seat) {
        bail!("tmux shows no window of {name}, whose process is alive: nothing was changed (is tmux on the PATH here?)");
    }
    if at_once || !up {
        // (a node that works is not ended for a session that cannot start)
        if let Some(b) = kfk_diwan::barred_for(&c.s, c.v.as_ref(), &seat)?.filter(|_| up) {
            bail!("{b}: {name} keeps its session, as a new one cannot start");
        }
        if up {
            kfk_diwan::answers(&c.s).map_err(keeps)?;
        }
        c.s.seat_renewed(name, why)?;
        c.s.event(None, "renew", &format!("{name}: new session ({why})"));
        if up {
            kfk_diwan::start_node(&c.s, name, None)?;
        }
        println!("{name}: {}", if up { "started again with a new session; it picks its work up from kfk brief" } else { "not running; it starts with a new session when it is next started" });
    } else if seat.renew >= stage::DUE {
        println!("{name}: a new session is on its way already (it comes as the turn ends; kfk fresh {name} --now does not wait)");
    } else {
        c.s.seat_renew(name, stage::DUE, Some(why))?;
        println!("{name}: asked for its hand-off as its turn ends; diwan then starts it with a new session (kfk fresh {name} --now does not wait){}", if kfk_diwan::diwan_pid(&c.s.kh).is_none() { "\nkfk: diwan is not running, and it is diwan that starts the new session: kfk diwan start" } else { "" });
    }
    Ok(0)
}
