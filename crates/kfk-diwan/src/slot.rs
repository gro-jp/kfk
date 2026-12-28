//! which account a seat is on
use crate::prelude::*;

pub fn usable(s: &Store, vault: &dyn Vault, slot: Option<i64>) -> bool {
    match slot {
        None => false,
        Some(LOGIN) => s.pool().map(|p| p.is_empty()).unwrap_or(true),
        // (an account that is off first: its token is not read)
        Some(n) => s.account(n).ok().flatten().is_some_and(|a| !a.off) && holds_token(vault, n),
    }
}

/// What signs these in again. Not all in one command: `kfk auth 0,1` puts one account into both.
pub(crate) fn sign_in(slots: &[i64]) -> String {
    match slots {
        [one] => format!("kfk auth {one}"),
        more => format!("kfk auth <slot>: {}", more.iter().map(i64::to_string).collect::<Vec<_>>().join(", ")),
    }
}

/// Why nothing can be started on the accounts that are on. (Started all the same, it would have no token, and run on
/// the saved login, on record as one of theirs.)
#[derive(Debug, Clone, PartialEq)]
pub enum Barred {
    /// the token store cannot be read, and why
    Unread(String),
    /// none of these holds a token
    NoToken(Vec<i64>),
}

impl std::fmt::Display for Barred {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Barred::Unread(why) => write!(f, "the token store cannot be read ({why})"),
            Barred::NoToken(on) => write!(f, "no account that is on holds a token ({})", sign_in(on)),
        }
    }
}

/// Whether nothing can be started on the accounts of `pool` that are on. `None` as well where none is on: then all
/// runs on the saved login, and no token is read.
pub fn barred(vault: &dyn Vault, pool: &[Account]) -> Option<Barred> {
    let on: Vec<i64> = pool.iter().filter(|a| !a.off).map(|a| a.slot).collect();
    match kfk_token::unread(vault, &on) {
        Some(e) => Some(Barred::Unread(e.to_string())),
        None => (!on.is_empty() && on.iter().all(|slot| !holds_token(vault, *slot))).then_some(Barred::NoToken(on)),
    }
}

/// Whether the node of `seat` could not start now. It starts on the account the seat has, where that is on and holds a
/// token, whatever is to be said of the others; and not while the token of that one alone cannot be read.
pub fn barred_for(s: &Store, vault: &dyn Vault, seat: &Seat) -> Result<Option<Barred>> {
    let pool = s.pool()?;
    if let Some(own) = pool.iter().find(|a| !a.off && Some(a.slot) == seat.slot) {
        match token_of(vault, own.slot) {
            Ok(Some(_)) => return Ok(None),
            Ok(None) => {}
            Err(e) => return Ok(Some(Barred::Unread(e.to_string()))),
        }
    }
    Ok(barred(vault, &pool))
}

/// Give the seat an account if it has none it can use; returns its slot. A seat that is moved is pinned no longer:
/// it is not on the slot its owner named. It is put on no account without a token. Where its node could not start
/// (`barred_for`), that is an error, and the seat is not moved. The token of an account that is off is not read here:
/// no node is started on it.
pub fn ensure_slot(s: &Store, vault: &dyn Vault, seat: &Seat) -> Result<i64> {
    if let Some(why) = barred_for(s, vault, seat)? {
        bail!("{why}; {} is not started", seat.seat);
    }
    if usable(s, vault, seat.slot) {
        return Ok(seat.slot.unwrap());
    }
    let bare: Vec<i64> = s.pool()?.iter().filter(|a| !a.off && !holds_token(vault, a.slot)).map(|a| a.slot).collect();
    let none = HashMap::new();
    let slot = match s.pick_slot(&seat.model, &bare, s.cfgi("node_max_util") as f64, &none)? {
        Some(x) => x,
        None => s.pick_slot(&seat.model, &bare, 101.0, &none)?.ok_or_else(|| anyhow!("no account to put {} on", seat.seat))?,
    };
    s.seat_slot(&seat.seat, slot)?;
    if seat.pinned && Some(slot) != seat.slot {
        s.seat_pin(&seat.seat, false)?;
    }
    Ok(slot)
}

/// Put a seat on another account; a live node is restarted with its session kept (unless `restart` is false: then
/// at its next start). A slot that is named pins the seat there: kfk leaves it on that account while the account
/// has room for it; it has to hold an account that is on, and that account's token. None: kfk chooses an account
/// other than the one it is on (`place`), and the pin is taken off as the seat moves; when no other account will
/// do, nothing changes.
pub fn move_seat(s: &Store, vault: &dyn Vault, name: &str, slot: Option<i64>, restart: bool, why: &str) -> Result<String> {
    let seat = s.seat(name)?.ok_or_else(|| anyhow!("no seat {name} (kfk seat ls)"))?;
    let show = |x: Option<i64>| match x { None | Some(LOGIN) => "login".to_string(), Some(n) => n.to_string() };
    let unmoved = |e: anyhow::Error| anyhow!("{e}: nothing was changed");
    let state = if restart { look(s, &seat).map_err(unmoved)? } else { node_state(s, &seat) };
    let live = matches!(state, "up" | "unknown");
    if restart && state == "unknown" {
        bail!("{}: nothing was changed", not_seen(&[seat]));
    }
    let (slot, how) = match slot {
        Some(x) => {
            // A number that is named has to hold an account, as for `kfk as`. That is looked at before the token:
            // the token store is not asked about a number that holds no account, and what else is kept there
            // under a number of its own (the webhook of the notices) pins no seat.
            let account = s.account(x)?;
            if x != LOGIN && account.is_none() {
                bail!("slot {x} holds no account (kfk accounts)");
            }
            if account.as_ref().is_some_and(|a| a.is_key()) {
                bail!("slot {x} holds an API key, and kfk runs no node on one");
            }
            if x != LOGIN && token_of(vault, x).map_err(|e| anyhow!("the token store cannot be read ({e}); nothing was changed"))?.is_none() {
                bail!("slot {x} has no token (kfk auth {x})");
            }
            if account.is_some_and(|a| a.off) {
                bail!("slot {x} is off (kfk on {x} puts it back)");
            }
            s.seat_slot(name, x)?;
            s.seat_pin(name, true)?;
            s.event(None, "swap", &format!("{name}: slot {} -> {}, pinned ({why})", show(seat.slot), show(Some(x))));
            (x, format!(", pinned (kfk seat auto {name} lets kfk choose again)"))
        }
        None => {
            let asked = warm(s, vault, &[&seat.model], s.cfgi("probe_fresh_s") as f64)?;
            // (accounts may have been asked, which takes a while)
            if live && restart {
                answers(s).map_err(unmoved)?;
            }
            let p = place_asked(s, vault, name, Some(usage::Tier::Unread), &asked)?;
            if !p.moved() {
                bail!("{} (kfk accounts)", p.why);
            }
            (p.slot.unwrap_or(LOGIN), if seat.pinned { ", not pinned any more".to_string() } else { String::new() })
        }
    };
    if live && restart {
        start_node(s, name, Some(why))?;
    }
    Ok(format!("{name}: slot {} -> {}{how}{}", show(seat.slot), show(Some(slot)), if live && restart { " | restarted, session kept" } else if live { " | takes effect at its next start" } else { "" }))
}
