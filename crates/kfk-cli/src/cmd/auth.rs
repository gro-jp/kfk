//! minting an account token: browser sign-in on a wide pty, read back, verified, then stored
use crate::ctx::Ctx;
use anyhow::{anyhow, bail, Result};
use kfk_engine::claude_bin;
use kfk_token::{from_log, label_answer, label_held, label_ok, shape_ok, Token, LEN};
use kfk_util::{next_free, now, parse_slots, stamp};
use std::io::{BufRead, Write};
use std::process::Command;

fn ask(q: &str) -> Result<String> {
    print!("{q}");
    std::io::stdout().flush()?;
    let mut a = String::new();
    std::io::stdin().lock().read_line(&mut a)?;
    Ok(a.trim().to_string())
}

/// The next free slot among those that hold no account (see `next_free`), and the slots passed over on the way
/// because a token is kept there all the same.
fn free_slot(c: &Ctx, taken: &[i64]) -> Result<(i64, Vec<i64>)> {
    let (slot, passed) = next_free(taken, &|s| c.v.get(s).is_some());
    let slot = slot.ok_or_else(|| anyhow!("every slot from 0 to 99 is in use; name the slot whose account or kept token this one replaces (kfk auth <slot>), or remove an account (kfk rm <slot>)"))?;
    Ok((slot, passed))
}

fn say_passed(passed: &[i64]) {
    if !passed.is_empty() {
        let list: Vec<String> = passed.iter().map(|s| s.to_string()).collect();
        println!("kfk: passed over slot(s) {}: a token is kept there that no account here uses (kfk auth <slot> replaces it)", list.join(","));
    }
}

/// No sign-in goes into a slot that holds an API key: the key would be written over, and the Console shows it only once.
fn no_key_in(c: &Ctx, slots: &[i64]) -> Result<()> {
    for slot in slots {
        if c.s.account(*slot)?.is_some_and(|a| a.is_key()) {
            bail!("slot {slot} holds an API key, and a slot does not change its kind: name another slot, or none for the next free one (kfk auth)");
        }
    }
    Ok(())
}

/// With slots named, the account goes into each of them, whatever they hold. With none, into the next free one.
pub fn auth(c: &Ctx, slots: Option<String>, paste: bool, log: Option<String>, label: Option<String>) -> Result<i32> {
    let free = slots.is_none();
    let (mut list, passed) = match &slots {
        Some(s) => (parse_slots(s)?, vec![]),
        None => {
            let taken: Vec<i64> = c.s.pool()?.iter().map(|a| a.slot).collect();
            let (slot, passed) = free_slot(c, &taken)?;
            say_passed(&passed);
            (vec![slot], passed)
        }
    };
    no_key_in(c, &list)?;
    // the command that does this again: it names a slot only where the user did, so that it never writes over one
    let again = slots.as_ref().map(|s| format!("kfk auth {s}")).unwrap_or_else(|| "kfk auth".into());
    let mut slots = slots.unwrap_or_else(|| list[0].to_string());
    if free {
        println!("kfk: slot {slots} is the next free one");
    }
    let (tok, kept) = if paste {
        (ask("paste the token: ")?, None)
    } else {
        let path = match &log {
            Some(p) => p.clone(),
            None => {
                let p = format!("{}/mint-{}.log", c.s.kh, now() as i64);
                println!("kfk: a browser sign-in follows; sign in as the account for slot(s) {slots}. Do not resize this window.");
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
    let Some(given) = Token::of(&tok).filter(|_| shape_ok(&tok)) else {
        bail!("that is not a whole setup-token ({} characters, expected {LEN}); nothing stored.{retry}", tok.len());
    };
    let (rc, o) = kfk_engine::ping(Some(&given));
    if rc == 1 {
        let why = Some(o.refusal()).filter(|what| what.starts_with(kfk_usage::NOT_ALLOWED)).map(|what| format!(" ({what})")).unwrap_or_default();
        bail!("the server rejected this token{why}; nothing stored.{retry}");
    }
    if rc == 2 {
        let why = if o.auth { format!("did not try this token: {} ({})", o.not_the_token(), o.said()) } else { "failed for a reason other than auth (offline?)".to_string() };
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
            if !free {
                for slot in &list {
                    held.extend(c.s.account(*slot)?.map(|a| a.label));
                }
            }
            let held = label_held(&held.iter().map(String::as_str).collect::<Vec<_>>());
            let offer = held.map(|h| format!(" [{h}]")).unwrap_or_default();
            label_answer(&ask(&format!("account label (its email){offer}: "))?, held)
        }
    };
    if !label_ok(&label) {
        bail!("the label {label:?} is not an email-shaped word; nothing stored.{retry}");
    }
    let minted = stamp(now(), "%Y-%m-%d");
    if free {
        // The slot was chosen before the sign-in, so that it could be said. It is looked at again and taken in one
        // step of the store (`add_account`): of two accounts that are added at once, each gets a slot of its own.
        // The slot that was said is kept while it is free, whatever else has become free since; when another
        // `kfk auth` has filled it meanwhile, the account goes into the next free one.
        let said = list[0];
        let pick = |taken: &[i64]| {
            if !taken.contains(&said) && c.v.get(said).is_none() {
                return Ok(said);
            }
            let (slot, now_passed) = free_slot(c, taken)?;
            say_passed(&now_passed.into_iter().filter(|s| !passed.contains(s)).collect::<Vec<_>>());
            println!("kfk: slot {said} was filled meanwhile; the account goes into slot {slot}");
            Ok(slot)
        };
        let slot = c.s.add_account(&label, &minted, &pick, &|slot| c.v.put(slot, &tok, &label)).map_err(|e| anyhow!("{e}; nothing stored.{retry}"))?;
        (list, slots) = (vec![slot], slot.to_string());
    } else {
        // (once more, and for all of them before any is written: the sign-in took a while)
        let elsewhere = kept.as_ref().map(|p| format!(" The transcript is kept: kfk auth --from-log {p}")).unwrap_or_default();
        no_key_in(c, &list).map_err(|e| anyhow!("{e}; nothing stored.{elsewhere}"))?;
        for slot in &list {
            c.v.put(*slot, &tok, &label).and_then(|_| c.s.put_account(*slot, &label, &minted)).map_err(|e| anyhow!("{e}.{retry}"))?;
        }
    }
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
