//! an account on an API key that agents may run on: its owner's yes to paying for that, and how it stands
use crate::cmd::{accounts, key};
use crate::ctx::Ctx;
use anyhow::{anyhow, bail, Result};
use kfk_store::{Account, Store};
use kfk_token::{host_of, kind_of, Vault, KEY};
use kfk_util::dollars;

/// The address that a key is sent to, as its owner's terminal has it: what `ANTHROPIC_BASE_URL` names, or the API of
/// Anthropic. It is kept with the yes: a node hands its own environment on, and a repository can have set that.
fn address(named: Option<String>, slot: i64, usd: f64) -> Result<String> {
    let to = named.filter(|u| !u.is_empty()).unwrap_or_else(|| kfk_engine::API.to_string());
    if !kfk_store::is_plain(&to) {
        bail!("ANTHROPIC_BASE_URL names a user, a password or a query, or is no http(s) address (it is not shown here). kfk would have to keep that and show it in the arguments of every agent: set one without, then kfk on {slot} --usd {usd}");
    }
    Ok(to)
}

/// What `kfk on` of a key needs before the key is asked: an amount.
fn amount(usd: Option<f64>, slot: i64) -> Result<f64> {
    match usd {
        None => bail!("say up to how much agents may spend on the API key in slot {slot} before kfk turns it off, in US dollars: kfk on {slot} --usd 20"),
        Some(usd) if !(usd.is_finite() && usd >= 0.01) => bail!("--usd takes an amount in US dollars, of 0.01 at the least"),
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
    let to = address(std::env::var("ANTHROPIC_BASE_URL").ok(), slot, usd)?;
    let on_before = |a: &Option<Account>| a.as_ref().is_some_and(|a| a.paid.is_some());
    let was = c.s.account(slot)?;
    let key = match key::asked(c, slot)? {
        Ok(key) => key,
        Err(why) => bail!("slot {slot} stays as it was: {why}"),
    };
    // The yes is for the key that was asked. The question took a while, and another terminal may have put another key
    // there meanwhile, or turned this one off. (The key is compared, and once more after the yes: the account's row does
    // not tell one key from the next. The Keychain is not asked in the middle of a write, which its dialog would hold up.)
    let there = || c.v.read(slot).ok().flatten().is_some_and(|kept| kept == key.secret());
    let other = |so: &str| anyhow!("slot {slot} holds another key by now than the one that was asked, or it cannot be read: {so}. kfk on {slot} --usd {usd} asks the one that is there");
    if !there() {
        return Err(other("it stays as it was"));
    }
    let is = c.s.account(slot)?;
    if on_before(&was) && is.as_ref().is_some_and(|a| a.paid.is_none() && a.unpaid.is_empty()) {
        bail!("slot {slot} was turned off while its key was asked, and stays off: kfk on {slot} --usd {usd} turns it on");
    }
    if let Some(a) = is.filter(|a| a.paid.is_some()) {
        println!("kfk: slot {slot} was on, with {}: the amount begins anew", used(&c.s, &a)?);
    }
    if let n @ 1.. = at_work(c, slot)? {
        println!("kfk: {n} at work there began before this: what they cost is not counted in the new amount");
    }
    if !c.s.pay(slot, usd, &to)? {
        bail!("slot {slot} holds no API key any more");
    }
    if !there() {
        c.s.unpay(slot)?;
        return Err(other("it is off"));
    }
    c.s.event(None, "on", &format!("slot {slot}, an API key: up to {}, sent to {}", dollars(usd), host_of(&to)));
    let each = c.s.goes_by("key_run_usd") as f64;
    let bounds = match usd < each {
        true => format!("it ends an agent at {0}, which is all of the amount, so one runs at a time, and turns the key off at {0}", dollars(usd)),
        false => format!("it ends one agent at {} (key_run_usd), sets as much aside for each that is at work, and turns the key off at {}", dollars(each), dollars(usd)),
    };
    println!("slot {slot} is ON for agents, up to {}: they run on its API key when no subscription that is on has room, or can be used (its sign-in is refused, or it holds no token)", dollars(usd));
    println!("kfk: it is billed by use, to the organization in the Claude Console that the key belongs to. kfk goes by Claude Code's own estimate: {bounds}. The last step of an agent can go past that, and an estimate is no bill: the spend limit that you set in the Console is the one that holds.");
    println!("kfk: no node runs on it. kfk off {slot} stops new agents");
    accounts::say_none_on(c)?;
    Ok(0)
}

/// `$4.10 of $20 used, by estimate; $10 set aside for 1 at work` (nothing, for a key that is off)
fn used(s: &Store, a: &Account) -> Result<String> {
    let stand = s.stand(a)?;
    let aside = if stand.at_work > 0 { format!("; {} set aside for {} at work", dollars(stand.aside), stand.at_work) } else { String::new() };
    Ok(a.paid.as_ref().map_or(String::new(), |p| format!("{} of {} used, by estimate{aside}", dollars(stand.spent), dollars(p.usd))))
}

/// how `kfk accounts` and `kfk status` say that a key stands
pub fn stands(s: &Store, a: &Account) -> Result<String> {
    Ok(match &a.paid {
        Some(_) if s.stand(a)?.used_up => format!("its amount is used up, and no agent is started on it ({})", used(s, a)?),
        Some(_) => format!("on for agents when no subscription has room; {}", used(s, a)?),
        None if !a.unpaid.is_empty() => format!("kfk turned it off ({})", a.unpaid),
        None => "off, no agent runs on it".to_string(),
    })
}

/// whether agents go to it: its owner said yes, and something is left of the amount
pub fn takes(s: &Store, a: &Account) -> Result<bool> {
    Ok(a.paid.is_some() && !s.stand(a)?.used_up)
}

/// the word for it in the table of `kfk accounts` (a key that is off is not asked for in the token store)
pub fn state(s: &Store, vault: &dyn Vault, a: &Account) -> Result<&'static str> {
    Ok(match takes(s, a)? {
        false => "off",
        true if vault.get(a.slot).is_some_and(|kept| kind_of(&kept) == KEY) => "on",
        true => "NO KEY",
    })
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

/// The lines of `kfk status`: of each key that is on, or that kfk turned off; and while one takes agents, of each
/// subscription whose sign-in was refused, as its work costs money until its owner has seen to that. (It names no command:
/// an orchestrator would run it.)
pub fn lines(s: &Store) -> Result<Vec<String>> {
    let pool = s.pool()?;
    let mut all = pool.iter().filter(|a| a.paid.is_some() || !a.unpaid.is_empty()).map(|a| Ok(format!("API key in slot {}: {}", a.slot, stands(s, a)?))).collect::<Result<Vec<_>>>()?;
    let (keys, on): (Vec<Account>, Vec<Account>) = pool.into_iter().filter(|a| a.is_key() || !a.off).partition(Account::is_key);
    if keys.iter().map(|a| takes(s, a)).collect::<Result<Vec<_>>>()?.contains(&true) {
        all.extend(kfk_engine::refused_at_sign_in(s, &on)?.iter().map(|slot| format!("slot {slot} was refused at sign-in, which its owner mends: until then its work goes elsewhere, also to an API key")));
    }
    Ok(all)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_is_turned_on_only_with_an_amount() {
        assert_eq!(amount(None, 3).unwrap_err().to_string(), "say up to how much agents may spend on the API key in slot 3 before kfk turns it off, in US dollars: kfk on 3 --usd 20");
        for usd in [0.0, -5.0, f64::NAN, f64::INFINITY] {
            assert_eq!(amount(Some(usd), 3).unwrap_err().to_string(), "--usd takes an amount in US dollars, of 0.01 at the least");
        }
        assert_eq!(amount(Some(0.5), 3).unwrap(), 0.5);
    }

    #[test]
    fn an_address_with_a_user_a_password_or_a_query_is_refused_and_not_repeated() {
        assert_eq!(address(None, 3, 20.0).unwrap(), "https://api.anthropic.com");
        assert_eq!(address(Some(String::new()), 3, 20.0).unwrap(), "https://api.anthropic.com");
        assert_eq!(address(Some("https://gate.example.com/v1".into()), 3, 20.0).unwrap(), "https://gate.example.com/v1");
        for named in ["https://me:hidden@gate.example.com", "https://me:hid/den@gate.example.com", "https://gate.example.com/?token=hidden", "hidden"] {
            let said = address(Some(named.into()), 3, 0.5).unwrap_err().to_string();
            assert!(said.ends_with("set one without, then kfk on 3 --usd 0.5") && !said.contains("hid") && !said.contains("gate"), "{said}");
        }
    }
}
