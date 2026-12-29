//! minting an account token: browser sign-in on a wide pty, read back, verified, then stored
use crate::cmd::ask::ask;
use crate::ctx::Ctx;
use anyhow::{anyhow, bail, Result};
use kfk_engine::claude_bin;
use kfk_token::{from_log, kind_of, label_answer, label_held, label_ok, no_label, shape_ok, takes, Token, KEY, LEN, SUB};
use kfk_util::{next_free, now, parse_slots, stamp};
use std::process::Command;

/// where a new sign-in or a key goes: into the slots that were named, or into the next free one
pub struct To {
    pub slots: Vec<i64>,
    pub free: bool,
    /// the slots that were passed over on the way to the free one, as something is kept there
    passed: Vec<i64>,
    /// whether the first of the slots that were named held an account as they were looked at first
    held: bool,
}

/// The slots on which a node or an agent runs, whatever account they hold by now, and what runs there. A key is put into
/// none of them: what runs there reports of the account it was started on, and a keeper from before the kinds would ask
/// the new one.
fn at_work(c: &Ctx) -> Result<Vec<(i64, String)>> {
    let mut on: Vec<(i64, String)> = vec![];
    for run in c.s.running()? {
        on.push((run.slot, c.s.task(run.task).map(|t| t.label).unwrap_or_else(|_| "an agent".into())));
    }
    for seat in c.s.seats()?.iter().filter(|s| s.state == "up") {
        on.extend(kfk_diwan::running_slot(&c.s, seat)?.map(|slot| (slot, seat.seat.clone())));
    }
    on.sort();
    on.dedup_by_key(|x| x.0);
    Ok(on)
}

/// The next free slot among those that hold no account (see `next_free`), and the slots passed over on the way
/// because a secret is kept there all the same. A key passes over those as well on which something still runs.
fn free_slot(c: &Ctx, kind: &str, taken: &[i64]) -> Result<(i64, Vec<i64>)> {
    let busy: Vec<(i64, String)> = if kind == KEY { at_work(c)?.into_iter().filter(|x| !taken.contains(&x.0)).collect() } else { vec![] };
    let not: Vec<i64> = taken.iter().copied().chain(busy.iter().map(|x| x.0)).collect();
    let (slot, passed) = next_free(&not, &|s| c.v.get(s).is_some());
    let Some(slot) = slot else {
        match kind {
            KEY => bail!("every slot from 0 to 99 is in use: a key goes into an empty slot, or in place of another key (kfk auth --api-key <its slot>)"),
            _ => bail!("every slot from 0 to 99 is in use; name the slot whose account or kept token this one replaces (kfk auth <slot>), or remove an account (kfk rm <slot>)"),
        }
    };
    if kind == KEY {
        all_take(c, kind, &[slot])?; // (a store of secrets that cannot be read has said "nothing there" above)
    }
    for (other, who) in busy.iter().filter(|x| (0..slot).contains(&x.0)) {
        println!("kfk: passed over slot {other}: {who} still runs on it");
    }
    Ok((slot, passed))
}

fn say_passed(kind: &str, passed: &[i64]) {
    if !passed.is_empty() {
        let list: Vec<String> = passed.iter().map(|s| s.to_string()).collect();
        println!("kfk: passed over slot(s) {}: something is kept there that no account here uses{}", list.join(","), if kind == KEY { "" } else { " (kfk auth <slot> replaces a token)" });
    }
}

/// Whether each of these slots takes a secret of this kind (`kfk_token::takes`). What is kept is looked at only where
/// no account is, as on a Mac each look may put up a dialog.
fn all_take(c: &Ctx, kind: &str, slots: &[i64]) -> Result<()> {
    for slot in slots {
        let row = c.s.account(*slot)?.map(|a| a.kind);
        let kept = match row {
            Some(_) => None,
            None => match c.v.read(*slot) {
                Err(e) if kind == KEY => bail!("the token store cannot be read ({e}), so nobody can tell whether slot {slot} is free"),
                read => read.ok().flatten(),
            },
        };
        takes(kind, *slot, row.as_deref(), kept.as_deref().map(kind_of)).map_err(|e| anyhow!(e))?;
    }
    if kind == KEY {
        if let Some((slot, who)) = at_work(c)?.iter().find(|x| slots.contains(&x.0)) {
            bail!("{who} still runs on slot {slot}: name another slot, or none for the next free one (kfk auth --api-key)");
        }
    }
    Ok(())
}

/// Where it goes. With slots named, into each of them (`all_take`); with none, into the next free one.
pub fn place(c: &Ctx, kind: &str, slots: Option<&str>) -> Result<To> {
    if let Some(named) = slots {
        let slots = parse_slots(named)?;
        all_take(c, kind, &slots)?;
        let held = c.s.account(slots[0])?.is_some();
        return Ok(To { slots, free: false, passed: vec![], held });
    }
    let taken: Vec<i64> = c.s.pool()?.iter().map(|a| a.slot).collect();
    let (slot, passed) = free_slot(c, kind, &taken)?;
    say_passed(kind, &passed);
    println!("kfk: slot {slot} is the next free one");
    Ok(To { slots: vec![slot], free: true, passed, held: false })
}

/// Keeps the token of an account, and puts the account into the pool. Says into which slots. `retry` is what to add to
/// an error, and `elsewhere` the same where a slot that was named does not take it any more.
fn keep(c: &Ctx, to: &To, tok: &str, label: &str, [retry, elsewhere]: [&str; 2]) -> Result<Vec<i64>> {
    let minted = stamp(now(), "%Y-%m-%d");
    if to.free {
        return Ok(vec![add(c, SUB, to, label, &|slot| c.v.put(slot, tok, label)).map_err(|e| anyhow!("{e}; nothing stored.{retry}"))?]);
    }
    // (once more, and for all of them before any is written: the sign-in took a while)
    all_take(c, SUB, &to.slots).map_err(|e| anyhow!("{e}; nothing stored.{elsewhere}"))?;
    for slot in &to.slots {
        c.v.put(*slot, tok, label).and_then(|_| c.s.put_account(*slot, label, &minted)).map_err(|e| anyhow!("{e}.{retry}"))?;
    }
    Ok(to.slots.clone())
}

/// Puts a new account into the pool, in the slot that was said, and `store` its secret beside it. The slot was chosen
/// before the sign-in, so that it could be said. It is looked at again and taken in one step of the store
/// (`add_account`): of two accounts that are added at once, each gets a slot of its own. The slot that was said is kept
/// while it is free, whatever else has become free since; when another `kfk auth` has filled it meanwhile, the account
/// goes into the next free one, unless it was named.
fn add(c: &Ctx, kind: &str, to: &To, label: &str, store: &dyn Fn(i64) -> Result<()>) -> Result<i64> {
    let said = to.slots[0];
    let pick = |taken: &[i64]| {
        if !taken.contains(&said) && c.v.get(said).is_none() {
            if kind == KEY {
                all_take(c, kind, &[said])?;
            }
            return Ok(said);
        }
        if !to.free {
            all_take(c, kind, &[said])?;
            bail!("slot {said} was filled meanwhile");
        }
        let (slot, now_passed) = free_slot(c, kind, taken)?;
        say_passed(kind, &now_passed.into_iter().filter(|s| !to.passed.contains(s)).collect::<Vec<_>>());
        println!("kfk: slot {said} was filled meanwhile; the account goes into slot {slot}");
        Ok(slot)
    };
    c.s.add_account(kind, label, &stamp(now(), "%Y-%m-%d"), &pick, store)
}

/// Keeps an API key, and puts its account into the pool. Says into which slot.
///
/// For a key that is new here the account is on record before the key is kept. So whatever ends kfk between the two, no
/// key is left that belongs to no account, which kfk would neither show nor take out: an account whose key is not there
/// harms nothing, and takes one (`kfk auth --api-key <slot>`), or goes (`kfk rm <slot>`).
pub fn keep_key(c: &Ctx, to: &To, key: &str, label: &str) -> Result<i64> {
    let slot = to.slots[0];
    // (in place of another: where an account was there at first, and still is)
    if !to.free && to.held && c.s.account(slot)?.is_some() {
        // (The yes to paying goes before the key that it was for, and what is at work is looked at once more after that: an
        // attempt that began under the yes is seen there, and one that begins later finds none.)
        all_take(c, KEY, &[slot]).map_err(|e| anyhow!("{e}; nothing stored"))?;
        c.s.unpay(slot)?;
        all_take(c, KEY, &[slot]).map_err(|e| anyhow!("{e}; nothing stored, and the key that is there is off now"))?;
        c.v.put(slot, key, label).and_then(|_| c.s.put_key(slot, label, &stamp(now(), "%Y-%m-%d"))).map_err(|e| anyhow!("{e}. Slot {slot} may hold the old key or the new one, and it is off: kfk auth --api-key {slot} enters it again"))?;
        return Ok(slot);
    }
    let slot = add(c, KEY, to, label, &|_| Ok(())).map_err(|e| anyhow!("{e}; nothing stored"))?;
    if let Err(e) = c.v.put(slot, key, label) {
        if matches!(c.v.read(slot), Ok(None)) {
            c.s.del_account(slot)?;
            bail!("{e}; nothing stored");
        }
        bail!("{e}. The key may be kept all the same, so its account stays in slot {slot}: kfk auth --api-key {slot} enters it again, kfk rm {slot} takes both out");
    }
    Ok(slot)
}

/// `kfk auth`: a sign-in in the browser, or a token that is given
pub fn auth(c: &Ctx, slots: Option<String>, paste: bool, log: Option<String>, label: Option<String>) -> Result<i32> {
    let to = place(c, SUB, slots.as_deref())?;
    // the command that does this again: it names a slot only where the user did, so that it never writes over one
    let again = slots.as_ref().map(|s| format!("kfk auth {s}")).unwrap_or_else(|| "kfk auth".into());
    let named = slots.unwrap_or_else(|| to.slots[0].to_string());
    let (tok, kept) = if paste {
        (ask("paste the token: ")?, None)
    } else {
        let path = match &log {
            Some(p) => p.clone(),
            None => {
                let p = format!("{}/mint-{}.log", c.s.kh, now() as i64);
                println!("kfk: a browser sign-in follows; sign in as the account for slot(s) {named}. Do not resize this window.");
                // a pty forced to 200 columns: the CLI lays the token out for the terminal width, and a narrow one cuts it
                Command::new("script").args(["-q", &p, "/bin/bash", "-c", "stty cols 200 rows 60 2>/dev/null; exec \"$@\"", "kfk", &claude_bin(), "setup-token"]).status()?;
                let _ = Command::new("chmod").args(["600", &p]).status();
                p
            }
        };
        let raw = String::from_utf8_lossy(&std::fs::read(&path)?).into_owned();
        match from_log(&raw) {
            Some(t) => (t, Some(path)),
            None => bail!("no token found in the transcript {path}; sign in again: {again}"),
        }
    };
    let retry = kept.as_ref().map(|p| format!(" The transcript is kept: {again} --from-log {p}")).unwrap_or_default();
    if kind_of(&tok) == KEY {
        bail!("that is an API key, not a setup-token; nothing stored (kfk auth --api-key takes one)");
    }
    let Some(given) = Token::of(&tok).filter(|_| shape_ok(&tok)) else {
        bail!("that is not a whole setup-token ({} characters, expected {LEN}); nothing stored.{retry}", tok.len());
    };
    let (rc, o, failed) = kfk_engine::ping(Some(&given), super::accounts::PING);
    if rc == 1 {
        let why = Some(o.refusal()).filter(|what| what.starts_with(kfk_usage::NOT_ALLOWED)).map(|what| format!(" ({what})")).unwrap_or_default();
        bail!("the server rejected this token{why}; nothing stored.{retry}");
    }
    if rc == 2 {
        let why = if o.auth { format!("did not try this token: {} ({})", o.not_the_token(), o.said()) } else { format!("failed for a reason that is not the token's ({failed})") };
        println!("kfk: note - the verification call {why}; storing anyway");
    }
    let label = match label {
        Some(l) => l,
        None => {
            // Nothing says whose a token is. One from `claude setup-token` may be used for requests and for nothing
            // else: the account's profile is closed to it (the server answers 403), and the sign-in prints the
            // token alone. kfk does not run the sign-in itself to learn it (decided 2026-12-05: that would put
            // Claude Code's sign-in into kfk; see docs/faq.md). So the label is asked for. Slots that are named
            // and hold accounts already have one: it is on offer, for an account that is signed in again.
            // Never for the next free slot: an account that is found there by now is another's, added meanwhile.
            let mut held = vec![];
            if !to.free {
                for slot in &to.slots {
                    held.extend(c.s.account(*slot)?.map(|a| a.label));
                }
            }
            let held = label_held(&held.iter().map(String::as_str).collect::<Vec<_>>());
            let offer = held.map(|h| format!(" [{h}]")).unwrap_or_default();
            label_answer(&ask(&format!("account label (its email){offer}: "))?, held)
        }
    };
    if !label_ok(&label) {
        bail!("{}; nothing stored.{retry}", no_label(&label));
    }
    let elsewhere = kept.as_ref().map(|p| format!(" The transcript is kept: kfk auth --from-log {p}")).unwrap_or_default();
    let list = keep(c, &to, &tok, &label, [&retry, &elsewhere])?;
    let slots = if to.free { list[0].to_string() } else { named };
    for slot in &list {
        c.s.record_windows(*slot, &o.wins, "haiku")?;
    }
    c.s.event(None, "auth", &format!("slots {slots} = {label}"));
    if let (Some(p), None) = (&kept, &log) {
        let _ = std::fs::remove_file(p);
    }
    println!("slot(s) {slots} = {label}, {}", if rc == 0 { "verified ok" } else { "NOT verified" });
    // (a new sign-in leaves an account as far out of the choice as it was)
    for slot in &list {
        if c.s.account(*slot)?.is_some_and(|a| a.off) {
            println!("kfk: note - slot {slot} is still off: nothing new goes to it (kfk on {slot} puts it back)");
        }
    }
    Ok(0)
}
