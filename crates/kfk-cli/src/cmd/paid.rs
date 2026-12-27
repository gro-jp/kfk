//! an account on an API key that agents may run on: its owner's yes to paying for that, and how it stands
use crate::cmd::{accounts, key};
use crate::ctx::Ctx;
use anyhow::{bail, Result};
use kfk_store::{Account, Store};
use kfk_token::{host_of, kind_of, Vault, KEY};
use kfk_util::dollars;

/// The address that a key is sent to, as its owner's terminal has it: what `ANTHROPIC_BASE_URL` names, or the API of
/// Anthropic. It is kept with the yes: a node hands its own environment on, and a repository can have set that.
fn address(named: Option<String>, slot: i64) -> Result<String> {
    let to = named.filter(|u| !u.is_empty()).unwrap_or_else(|| kfk_engine::API.to_string());
    if !kfk_store::is_plain(&to) {
        bail!("ANTHROPIC_BASE_URL names a user, a password or a query, or is no http(s) address (its host: {}). kfk would have to keep that and show it in the arguments of every agent: set one without, then kfk on {slot} again", host_of(&to));
    }
    Ok(to)
}

/// What `kfk on` of a key needs before the key is asked: an amount.
fn amount(usd: Option<f64>, slot: i64) -> Result<f64> {
    match usd {
        None => bail!("say up to how much agents may spend on the API key in slot {slot} before kfk turns it off, in US dollars: kfk on {slot} --usd 20"),
        Some(usd) if !(usd.is_finite() && usd > 0.0) => bail!("--usd takes an amount in US dollars above 0"),
        Some(usd) => Ok(usd),
    }
}

/// `kfk on <slot> --usd <dollars>`: the owner's yes to paying for agents on a key. What can say no for nothing is asked
/// first, and the key, which is paid for, last.
pub fn on(c: &Ctx, slot: i64, usd: Option<f64>) -> Result<i32> {
    if key::in_a_session() {
        bail!("slot {slot} holds an API key: what runs on it is paid by use, so turning it on is for its owner, in a terminal of their own");
    }
    let usd = amount(usd, slot)?;
    if kfk_engine::names_settings(&kfk_engine::agent_start(&c.s).0) {
        bail!("agent_flags name --settings, which kfk needs to hand over the key: take it out (kfk config agent_flags), then kfk on {slot} --usd {usd}");
    }
    let to = address(std::env::var("ANTHROPIC_BASE_URL").ok(), slot)?;
    if let Err(why) = key::asked(c, slot)? {
        bail!("slot {slot} stays as it was: {why}");
    }
    if let Some(was) = c.s.account(slot)?.filter(|a| a.paid.is_some()) {
        println!("kfk: slot {slot} was on, with {}: the amount begins anew", used(&c.s, &was)?);
    }
    if let n @ 1.. = at_work(c, slot)? {
        println!("kfk: {n} at work there began before this: what they cost is not counted in the new amount");
    }
    if !c.s.pay(slot, usd, &to)? {
        bail!("slot {slot} holds no API key any more");
    }
    c.s.event(None, "on", &format!("slot {slot}, an API key: up to {}, sent to {}", dollars(usd), host_of(&to)));
    println!("slot {slot} is ON for agents, up to about {}: they run on its API key when no subscription that is on has room", dollars(usd));
    println!("kfk: it is billed by use, to the organization in the Claude Console that the key belongs to. kfk counts by Claude Code's own estimate and turns the key off at {}; agents at work then go on to their end, so it can come to more. The spend limit in the Console is the one that holds.", dollars(usd));
    println!("kfk: no node runs on it. kfk off {slot} stops new agents");
    accounts::say_none_on(c)?;
    Ok(0)
}

/// `$4.10 of $20 used` (nothing, for a key that is off)
fn used(s: &Store, a: &Account) -> Result<String> {
    Ok(match &a.paid {
        Some(p) => format!("{} of {} used", dollars(s.spent(a.slot)?), dollars(p.usd)),
        None => String::new(),
    })
}

/// how `kfk accounts` and `kfk status` say that a key stands
pub fn stands(s: &Store, a: &Account) -> Result<String> {
    Ok(match &a.paid {
        Some(_) => format!("on for agents when no subscription has room; {} by Claude Code's estimate", used(s, a)?),
        None if !a.unpaid.is_empty() => format!("kfk turned it off ({})", a.unpaid),
        None => "off, no agent runs on it".to_string(),
    })
}

/// the word for it in the table of `kfk accounts` (a key that is off is not asked for in the token store)
pub fn state(vault: &dyn Vault, a: &Account) -> &'static str {
    match a.paid.is_some() {
        false => "off",
        true if vault.get(a.slot).is_some_and(|kept| kind_of(&kept) == KEY) => "on",
        true => "NO KEY",
    }
}

/// how many agents are at work there (an attempt whose agent has gone, and that waits for its check, costs no more)
fn at_work(c: &Ctx, slot: i64) -> Result<usize> {
    Ok(c.s.running()?.iter().filter(|r| r.slot == slot && r.pending_since.is_none()).count())
}

/// what `kfk off` of a key says: what is at work there is paid for all the same
pub fn none_starts(c: &Ctx, slot: i64) -> Result<String> {
    Ok(match at_work(c, slot)? {
        0 => "no agent is started on its API key".to_string(),
        n => format!("no agent is started on its API key; {n} at work there go on to their end, and are paid for (kfk task pause <id> --stop ends one)"),
    })
}

/// the lines of `kfk status`: of each key that is on, or that kfk turned off
pub fn lines(s: &Store) -> Result<Vec<String>> {
    s.pool()?.iter().filter(|a| a.paid.is_some() || !a.unpaid.is_empty()).map(|a| Ok(format!("API key in slot {}: {}", a.slot, stands(s, a)?))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_is_turned_on_only_with_an_amount() {
        assert_eq!(amount(None, 3).unwrap_err().to_string(), "say up to how much agents may spend on the API key in slot 3 before kfk turns it off, in US dollars: kfk on 3 --usd 20");
        for usd in [0.0, -5.0, f64::NAN, f64::INFINITY] {
            assert_eq!(amount(Some(usd), 3).unwrap_err().to_string(), "--usd takes an amount in US dollars above 0");
        }
        assert_eq!(amount(Some(0.5), 3).unwrap(), 0.5);
    }

    #[test]
    fn an_address_with_a_user_a_password_or_a_query_is_refused_and_only_its_host_is_said() {
        assert_eq!(address(None, 3).unwrap(), "https://api.anthropic.com");
        assert_eq!(address(Some(String::new()), 3).unwrap(), "https://api.anthropic.com");
        assert_eq!(address(Some("https://gate.example.com/v1".into()), 3).unwrap(), "https://gate.example.com/v1");
        for named in ["https://me:hidden@gate.example.com", "https://gate.example.com/?token=hidden", "gate.example.com"] {
            let said = address(Some(named.into()), 3).unwrap_err().to_string();
            assert!(said.contains("(its host: gate.example.com)") && !said.contains("hidden"), "{said}");
        }
    }
}
