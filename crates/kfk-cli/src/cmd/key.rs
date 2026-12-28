//! accounts on an API key of the Claude Console, which is paid by use: entering one, asking one, and the helper by
//! which Claude Code comes by one
use crate::cmd::{accounts, ask, auth};
use crate::ctx::Ctx;
use anyhow::{anyhow, bail, Result};
use kfk_token::{enter as enters, key_for_helper, label_ok, no_label, not_a_key, Key, KEY, OF_A_SESSION};
use kfk_usage::Said;
use std::io::IsTerminal;
use std::time::Duration;

/// how long a key has to answer
const EACH: Duration = Duration::from_secs(30);

fn set(name: &str) -> bool {
    std::env::var_os(name).is_some_and(|v| !v.is_empty())
}

/// Whether a node, an agent or a session of Claude Code runs this. A question on a key is paid for, and a line of kfk
/// that names a command is one that an orchestrator runs: so it is its owner's to ask, and theirs to enter, where no
/// transcript has it. (`kfk as` hands this on to its command: `kfk_token::IN_SESSION`.)
pub fn in_a_session() -> bool {
    ["KFK_SEAT", "KFK_TASK"].iter().chain(&OF_A_SESSION).any(|name| set(name))
}

/// Where the key goes, if that is not to the API of Anthropic itself
fn say_host() {
    if let Some(url) = std::env::var("ANTHROPIC_BASE_URL").ok().filter(|u| !u.is_empty()) {
        println!("kfk: the key is sent to {}", kfk_token::host_to_show(&url).map_or("the address that ANTHROPIC_BASE_URL names".into(), |host| format!("{host}, which ANTHROPIC_BASE_URL names")));
    }
}

/// `kfk _key <slot> [<asked>]`: what Claude Code runs to be given the key of a slot (`kfk_token::key_for_helper`). The
/// file `asked` is made as the key is given (`kfk_token::key_settings`).
pub fn helper(slot: i64, asked: Option<&str>) -> i32 {
    let out = std::io::stdout();
    match key_for_helper(kfk_token::vault().as_ref(), slot, OF_A_SESSION.iter().any(|name| set(name)), out.is_terminal()) {
        Ok(key) => {
            if let Some(asked) = asked {
                let _ = std::fs::File::create_new(asked); // (Claude Code may ask more than once)
            }
            println!("{key}");
            0
        }
        Err(why) => {
            eprintln!("kfk: {why}");
            1
        }
    }
}

/// `kfk check <slot>` of an account on a key: one small question, for which Claude Code asks `kfk _key` for the key, as
/// every session on it will. Nothing of the answer is put on record: a key has no usage windows.
pub fn check(c: &Ctx, slot: i64) -> Result<i32> {
    if in_a_session() {
        println!("slot {slot}: not asked: a question to an API key is paid by use, and is for its owner to ask, in a terminal of their own");
        return Ok(1);
    }
    let said = asked(c, slot)?;
    println!("slot {slot}: {}", said.as_ref().err().map_or("ok", String::as_str));
    Ok(said.is_err() as i32)
}

/// Asks the key in a slot as `check` says, for its owner: the key that was served, or what was the matter.
pub fn asked(c: &Ctx, slot: i64) -> Result<Result<Key, String>> {
    let key = match c.v.read(slot) {
        Err(e) => Err(format!("the token store cannot be read ({e})")),
        Ok(kept) => kept.as_deref().and_then(Key::of).ok_or_else(|| format!("no API key is kept for it ({} takes one)", enters(KEY, slot))),
    };
    let key = match key {
        Err(why) => return Ok(Err(format!("not asked: {why}"))),
        Ok(key) => key,
    };
    say_host();
    let kfk = std::env::current_exe().map_err(|e| anyhow!("kfk does not know its own path: {e}"))?;
    Ok(match kfk_engine::ask_key(&key, Some((&kfk.to_string_lossy(), slot)), EACH) {
        (Said::Ok, _) => Ok(key),
        (Said::Auth, why) => Err(format!("REJECTED ({why}): {} takes another key", enters(KEY, slot))),
        (_, why) => Err(format!("call failed ({why})")),
    })
}

/// One key goes into one slot. (`slot`: the one that was named, whose key is entered again. A slot that was only said to
/// be the next free one may hold an account by now, which is another's.)
fn only_here(c: &Ctx, slot: Option<i64>, key: &Key) -> Result<()> {
    for a in c.s.pool()?.iter().filter(|a| a.is_key() && Some(a.slot) != slot) {
        if c.v.get(a.slot).is_some_and(|k| k == key.secret()) {
            bail!("this key is in slot {} already; nothing stored", a.slot);
        }
    }
    Ok(())
}

/// `kfk auth --api-key`: a key that its owner enters, which is tried and then kept. One key goes into one slot.
pub fn enter(c: &Ctx, slots: Option<String>, label: Option<String>) -> Result<i32> {
    if in_a_session() {
        bail!("an API key is entered by its owner, in a terminal of their own: here it would be in the transcript of a session. Nothing was read");
    }
    if let Some(l) = label.as_deref().filter(|l| !label_ok(l)) {
        bail!("{}; nothing stored", no_label(l));
    }
    let to = auth::place(c, KEY, slots.as_deref())?;
    let [slot] = to.slots[..] else { bail!("an API key goes into one slot: name one, or none for the next free one (kfk auth --api-key)") };
    let named = (!to.free).then_some(slot);
    let label_there = || anyhow::Ok(named.map(|slot| c.s.account(slot)).transpose()?.flatten().map(|a| a.label));
    let held = label_there()?;
    println!("kfk: an API key is billed by use, to the organization in the Claude Console that it belongs to. The spend limit that is set there is the one that holds.");
    println!("kfk: no agent runs on it until you turn it on with an amount, and no node ever does. It is asked one small question now, and one at each kfk check {slot} and kfk on {slot}, which are paid for.");
    say_host();
    if let Some(its) = &held {
        println!("kfk: slot {slot} ({its}) is an account on an API key: this key takes its place once it has been tried, and until then nothing changes");
    }
    let given = ask::secret("the API key (it is not shown): ")?;
    let Some(key) = Key::of(&given) else { bail!("{}; nothing stored", not_a_key(&given)) };
    only_here(c, named, &key)?;
    match kfk_engine::ask_key(&key, None, EACH) {
        (Said::Ok, _) => {}
        (Said::Auth, why) => bail!("the server refused this key ({why}); nothing stored"),
        (_, why) => bail!("the call that tries the key failed ({why}), which says nothing of the key itself; nothing stored"),
    }
    // (once more, and the label as it is by now: the questions took a while)
    only_here(c, named, &key)?;
    let label = label.or(label_there()?).unwrap_or_else(|| "api-key".into());
    let slot = auth::keep_key(c, &to, key.secret(), &label)?;
    c.s.event(None, "auth", &format!("slot {slot} = {label}, an API key"));
    println!("slot {slot} = {label}, an API key, verified ok. It is off: no agent runs on it until you turn it on (kfk on {slot} --usd 20)");
    if held.is_some() {
        println!("kfk: note - a key that was there before stays valid until it is revoked in the Claude Console");
    }
    accounts::say_none_on(c)?;
    Ok(0)
}
