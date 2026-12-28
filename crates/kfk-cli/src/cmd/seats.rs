//! seats: which node is on which account
use crate::cli::SeatCmd;
use crate::ctx::{slot_name, Ctx};
use anyhow::{bail, Result};
use kfk_engine::clean_env;
use kfk_usage::{fmt, LOGIN};
use kfk_util::{ago, ktok, now, table};
use std::os::unix::process::CommandExt;

pub fn ls(c: &Ctx) -> Result<i32> {
    let mut rows = vec![];
    for s in c.s.seats()? {
        let a = c.s.account(s.slot.unwrap_or(LOGIN))?;
        rows.push(vec![s.seat.clone(), kfk_diwan::shown_state(&c.s, &s).to_string(), pinned_slot(&s), a.as_ref().map(|a| a.label.clone()).unwrap_or_else(|| "?".into()),
                       a.map(|a| fmt(&a.wins, now())).unwrap_or_else(|| "-".into()), format!("{}/{}", s.model, s.effort), s.ctx.map(ktok).unwrap_or_else(|| "-".into()), ago(s.since, now())]);
    }
    println!("{}", table(&["seat", "node", "slot", "account", "usage", "model", "ctx", "since"], &rows));
    Ok(0)
}

/// the slot of a seat as the tables show it: `4`, `4 pinned` when its owner put it there, `login`
pub fn pinned_slot(s: &kfk_store::Seat) -> String {
    format!("{}{}", slot_name(s.slot), if s.pinned { " pinned" } else { "" })
}

pub fn seat(c: &Ctx, cmd: Option<SeatCmd>) -> Result<i32> {
    match cmd {
        Some(SeatCmd::Set { seat, slot }) => println!("{}", kfk_diwan::move_seat(&c.s, c.v.as_ref(), &seat, Some(slot), false, "seat set")?),
        Some(SeatCmd::Auto { seat }) => {
            let Some(was) = c.s.seat(&seat)? else { bail!("no seat {seat} (kfk seat ls)") };
            c.s.seat_pin(&seat, false)?;
            c.s.event(None, "swap", &format!("{seat}: not pinned (kfk seat auto)"));
            let on = match was.slot { Some(LOGIN) => "it is on the saved login now".to_string(), Some(n) => format!("it is on slot {n} now"), None => "it has no account yet".to_string() };
            println!("{seat}: {}; kfk chooses its account from its next start ({on})", if was.pinned { "not pinned any more" } else { "was not pinned" });
        }
        Some(SeatCmd::Ls) | None => {}
    }
    ls(c)
}

pub fn swap(c: &Ctx, seat: &str, slot: Option<i64>, restart: bool) -> Result<i32> {
    println!("{}", kfk_diwan::move_seat(&c.s, c.v.as_ref(), seat, slot, restart, "kfk swap")?);
    Ok(0)
}

/// run a command on a seat's or slot's account
pub fn run_as(c: &Ctx, who: &str, argv: &[String]) -> Result<i32> {
    let slot = match who.parse::<i64>() {
        // (A number that is typed names an account of the pool. The saved login has a number too, -1, and is not
        // named by it here: a seat that is on it stands for it.)
        Ok(n) if n < 0 => bail!("slot {n} holds no account (kfk accounts)"),
        Ok(n) => n,
        Err(_) => match c.s.seat(who)? {
            Some(s) => s.slot.unwrap_or(LOGIN),
            None => bail!("{who:?} is neither a slot number nor a seat (kfk seat ls)"),
        },
    };
    // (Only an account of the pool: what else is kept beside the tokens, under a number of its own, is no account's
    // token and is handed to no command.)
    if slot != LOGIN && c.s.account(slot)?.is_none() {
        bail!("slot {slot} holds no account (kfk accounts)");
    }
    if c.s.account(slot)?.is_some_and(|a| a.is_key()) {
        bail!("slot {slot} holds an API key, which kfk hands to no command");
    }
    let tok = kfk_token::token_of(c.v.as_ref(), slot).ok().flatten();
    if slot != LOGIN && tok.is_none() {
        bail!("slot {slot} has no token (kfk auth {slot})");
    }
    // (the clean environment has none of the names by which a node, an agent or a session is known: it is told so)
    let mut extra = vec![("KFK_SLOT", slot.to_string())];
    if crate::cmd::key::in_a_session() {
        extra.push((kfk_token::IN_SESSION, "1".into()));
    }
    let e = std::process::Command::new(&argv[0]).args(&argv[1..]).env_clear().envs(clean_env(tok.as_ref(), &extra)).exec();
    bail!("cannot run {}: {e}", argv[0])
}
