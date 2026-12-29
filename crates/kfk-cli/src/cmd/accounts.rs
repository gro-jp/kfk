//! the account pool
use crate::cmd::{key, paid};
use crate::ctx::{slot_name, Ctx};
use anyhow::{anyhow, bail, Result};
use kfk_token::{enter, holds_token, kind_of, label_ok, no_label, token_of, KEY};
use kfk_usage::{fmt, util, LOGIN};
use kfk_util::{ago, now, parse_slots, table, until};
use std::collections::HashMap;
use std::time::Duration;

/// How long an account has to answer the small call that says whether its token works. It is twice what the call on a
/// model gets: this one starts with everything Claude Code loads, and for the saved login also what its settings add.
pub const PING: Duration = Duration::from_secs(60);

pub fn list(c: &Ctx) -> Result<i32> {
    let (mut seats, mut live): (HashMap<i64, Vec<String>>, HashMap<i64, i64>) = (HashMap::new(), HashMap::new());
    for s in c.s.seats()?.into_iter().filter(|s| s.state == "up") {
        seats.entry(s.slot.unwrap_or(LOGIN)).or_default().push(s.seat);
    }
    for r in c.s.running()? {
        *live.entry(r.slot).or_default() += 1;
    }
    let pool = c.s.pool()?;
    let mut all = pool.clone();
    let none_on = pool.iter().all(|a| a.off);
    if none_on || seats.contains_key(&LOGIN) || live.contains_key(&LOGIN) {
        all.extend(c.s.account(LOGIN)?);
    }
    let rows = all.iter().map(|a| {
        let state = if a.is_key() { paid::state(&c.s, c.v.as_ref(), a)? } else if a.off { "off" } else if a.slot == LOGIN || holds_token(c.v.as_ref(), a.slot) { "ok" } else { "NO TOKEN" };
        let dash = |x: &str| if x.is_empty() { "-".to_string() } else { x.to_string() };
        let kind = if a.slot == LOGIN { "-" } else { a.kind.as_str() };
        Ok(vec![slot_name(Some(a.slot)), dash(&a.label), dash(&a.minted), state.into(), kind.into(), fmt(&a.wins, now()), until(util(&a.wins, "", now()).1), ago(a.asof, now()),
             dash(&seats.get(&a.slot).map(|v| v.join(",")).unwrap_or_default()), live.get(&a.slot).map(|n| n.to_string()).unwrap_or_else(|| "-".into())])
    }).collect::<Result<Vec<_>>>()?;
    println!("{}", table(&["slot", "account", "minted", "state", "kind", "usage", "resets", "seen", "seats", "agents"], &rows));
    if pool.is_empty() {
        println!("\nno accounts in the pool: everything runs on the saved login. Add one: kfk auth");
    }
    for a in pool.iter().filter(|a| a.is_key()) {
        println!("\nslot {} holds an API key: {}", a.slot, paid::stands(&c.s, a)?);
    }
    if none_on && !pool.is_empty() {
        println!("\n{}", none(c, &pool)?);
    }
    Ok(0)
}

/// Said where no account of the pool is on. The work goes on then, on another login than its owner may have in mind.
const NONE_ON: &str = "no account in the pool is on: new work runs on the login that Claude Code has saved";

/// `NONE_ON`, and what agents do where that login has no room either
fn none(c: &Ctx, pool: &[kfk_store::Account]) -> Result<String> {
    let mut keys = vec![];
    for a in pool {
        keys.extend(paid::takes(&c.s, a)?.then(|| a.slot.to_string()));
    }
    Ok(match keys.is_empty() {
        true => NONE_ON.to_string(),
        false => format!("{NONE_ON}, and agents go to the API key in slot {} when that login turns a task down", keys.join(", ")),
    })
}

/// `none`, after a command that may have taken the last account out of the choice
pub fn say_none_on(c: &Ctx) -> Result<()> {
    let pool = c.s.pool()?;
    if pool.iter().all(|a| a.off) {
        println!("kfk: note - {}", none(c, &pool)?);
    }
    Ok(())
}

pub fn check(c: &Ctx, slots: Option<String>, model: Option<String>) -> Result<i32> {
    let mut list: Vec<i64> = match slots.as_deref() {
        None | Some("all") => c.s.pool()?.iter().map(|a| a.slot).collect(),
        Some(s) => parse_slots(s)?,
    };
    // An API key is asked only by itself, as each question is paid for: named as the one slot, on no model (with
    // one, accounts are asked as before a node is placed, and none is placed on a key). Named with others it is not ok; and the saved login, which is asked
    // where no account can be, is not asked in place of one that was named.
    let named = !matches!(slots.as_deref(), None | Some("all"));
    let keys: Vec<i64> = c.s.pool()?.iter().filter(|a| a.is_key() && list.contains(&a.slot)).map(|a| a.slot).collect();
    if named && model.is_none() && list.len() == 1 && list == keys {
        return key::check(c, list[0]);
    }
    list.retain(|slot| !keys.contains(slot));
    for slot in &keys {
        println!("slot {slot}: not asked: an API key is paid by use, and is asked only by itself (kfk check {slot})");
    }
    let mut bad = if named { keys.len() } else { 0 };
    // (An API key that is kept for a number without an account here is nobody's here to ask, or to sign in over.)
    let mut asked = vec![];
    for slot in list {
        if c.s.account(slot)?.is_none() && c.v.get(slot).is_some_and(|kept| kind_of(&kept) == KEY) {
            println!("slot {slot}: not asked: it holds no account here, and what is kept for it is an API key");
            bad += 1;
        } else {
            asked.push(slot);
        }
    }
    let mut list = asked;
    if list.is_empty() && !named {
        list.push(LOGIN);
    }
    if let Some(model) = model {
        let said = kfk_diwan::check_model(&c.s, c.v.as_ref(), &list, &model)?;
        for (line, _) in &said {
            println!("{line}");
        }
        return Ok(if bad == 0 && said.iter().all(|x| x.1) { 0 } else { 1 });
    }
    for slot in list {
        // (an account whose token is not there or cannot be read is not asked: the saved login would answer for it)
        let tok = match token_of(c.v.as_ref(), slot) {
            Ok(None) if slot != LOGIN => Err(format!("it holds no token (kfk auth {slot})")),
            read => read.map_err(|e| format!("the token store cannot be read ({e})")),
        };
        let (rc, said) = match tok {
            Err(why) => (2, format!("not asked: {why}")),
            Ok(tok) => {
                let (rc, o, why) = kfk_engine::ping(tok.as_ref(), PING);
                c.s.record_windows(slot, &o.wins, "haiku")?;
                (rc, match rc {
                    0 => "ok".to_string(),
                    1 => kfk_usage::refused(slot, &o.refusal()),
                    _ if o.auth => format!("call failed ({} ({}))", o.not_the_token(), o.said()),
                    _ => format!("call failed ({why})"),
                })
            }
        };
        println!("slot {}: {said}", slot_name(Some(slot)));
        bad += (rc != 0) as usize;
    }
    Ok(if bad > 0 { 1 } else { 0 })
}

pub fn off(c: &Ctx, slot: i64) -> Result<i32> {
    let key = c.s.account(slot)?.is_some_and(|a| a.is_key());
    if !c.s.set_off(slot, true)? {
        bail!("slot {slot} holds no account");
    }
    c.s.event(None, "off", &format!("slot {slot}"));
    println!("slot {slot} is OFF: {}", if key { paid::none_starts(c, slot)? } else { "never chosen for a new agent or seat; a node on it stays there until its next start".into() });
    say_none_on(c)?;
    Ok(0)
}

/// `usd`: up to how much may be spent there, for an account on an API key and for no other
pub fn on(c: &Ctx, slot: i64, usd: Option<f64>) -> Result<i32> {
    if c.s.account(slot)?.is_some_and(|a| a.is_key()) {
        return paid::on(c, slot, usd);
    }
    if usd.is_some() && c.s.account(slot)?.is_some_and(|a| a.slot != LOGIN) {
        bail!("slot {slot} holds a subscription, which has no amount: kfk on {slot}");
    }
    if !c.s.set_off(slot, false)? {
        bail!("slot {slot} holds no account");
    }
    c.s.event(None, "on", &format!("slot {slot}"));
    println!("slot {slot} is ON: back in the pool");
    say_none_on(c)?;
    Ok(0)
}

/// Another label for the account in a slot: a label that was mistyped at the sign-in is put right without a new
/// sign-in. The label is in two places, the pool and the Keychain entry of the token (as its comment). The entry
/// comes first: when it does not take the label, this command changes nothing in the pool, and given again it
/// puts both right. (A node that runs was given the label when it started, as `KFK_ACCOUNT`, and has the old
/// one until it is started again; that is said when there is one.)
pub fn label(c: &Ctx, slot: i64, label: &str) -> Result<i32> {
    if !label_ok(label) {
        bail!("{}; nothing changed", no_label(label));
    }
    let Some(a) = c.s.account(slot)?.filter(|a| a.slot >= 0) else { bail!("slot {slot} holds no account") };
    let kept = c.v.relabel(slot, label).map_err(|e| anyhow!("{e}. Nothing was changed in the pool"))?;
    if !c.s.set_label(slot, label)? {
        bail!("slot {slot} holds no account any more: it was removed meanwhile");
    }
    c.s.event(None, "label", &format!("slot {slot} {} -> {label}", a.label));
    println!("slot {slot} = {label}{}", if a.label == label { ", as before".to_string() } else { format!(", was {}", a.label) });
    if !kept && a.is_key() {
        println!("kfk: note - no key is kept for slot {slot}, so only the pool has the label ({} takes one)", enter(KEY, slot));
    } else if !kept {
        println!("kfk: note - no token is kept for slot {slot} (kfk auth {slot} signs it in again), so only the pool has the label");
    }
    let seats: Vec<String> = c.s.seats()?.into_iter().filter(|s| s.slot == Some(slot) && s.state == "up").map(|s| s.seat).collect();
    if !seats.is_empty() && a.label != label {
        println!("kfk: note - {} runs on this account and was given the old label when it started ($KFK_ACCOUNT); it has the new one from its next start", seats.join(", "));
    }
    Ok(0)
}

pub fn rm(c: &Ctx, slot: i64, yes: bool) -> Result<i32> {
    let Some(a) = c.s.account(slot)?.filter(|a| a.slot >= 0) else { bail!("slot {slot} holds no account") };
    let seats: Vec<String> = c.s.seats()?.into_iter().filter(|s| s.slot == Some(slot)).map(|s| s.seat).collect();
    let stays = match a.is_key() {
        true => "The key itself stays valid until it is revoked in the Claude Console.",
        false => "The token itself stays valid until it expires; only a new sign-in brings it back.",
    };
    println!("remove slot {slot} = {}; seats on it: {}. {stays}", a.label, if seats.is_empty() { "none".into() } else { seats.join(", ") });
    if !yes {
        let mut ans = String::new();
        println!("type yes to remove:");
        std::io::stdin().read_line(&mut ans)?;
        if ans.trim() != "yes" {
            bail!("nothing removed");
        }
    }
    // (a node that tmux does not show cannot be moved off it)
    let unseen: Vec<_> = kfk_diwan::unseen(&c.s)?.into_iter().filter(|s| s.slot == Some(slot)).collect();
    if !unseen.is_empty() {
        kfk_diwan::answers(&c.s).map_err(|e| anyhow!("{e}. Nothing was removed"))?;
        bail!("{}. Nothing was removed", kfk_diwan::not_seen(&unseen));
    }
    let kept = c.v.del(slot).err();
    // (a key does not run out, so one that is still kept is not one to forget)
    if a.is_key() && (kept.is_some() || !matches!(c.v.read(slot), Ok(None))) {
        bail!("the key of slot {slot} is still kept, or the token store cannot be asked (security unlock-keychain): the account stays; then again: kfk rm {slot}");
    }
    c.s.del_account(slot)?;
    c.s.event(None, "rm", &format!("slot {slot} {}", a.label));
    say_none_on(c)?;
    // (the account is gone: one node that could not be moved keeps no other on it)
    let mut code = 0;
    for s in seats {
        match kfk_diwan::move_seat(&c.s, c.v.as_ref(), &s, None, true, "its account was removed") {
            Ok(said) => println!("{said}"),
            Err(e) => {
                eprintln!("kfk: {s} was not moved off slot {slot}: {e}. kfk swap {s} tries it again");
                code = 1;
            }
        }
    }
    println!("slot {slot} removed");
    // (a token runs out, and an account that is to go is not held back by it: its nodes are to leave it)
    if let Some(e) = kept {
        eprintln!("kfk: the token of slot {slot} may still be kept: {e}. It works until it expires; this takes it away: security delete-generic-password -s kfk -a slot{slot}");
        code = 1;
    }
    Ok(code)
}
