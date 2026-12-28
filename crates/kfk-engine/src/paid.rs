//! an attempt on an API key, which is paid by use: what it takes to start one, and what its end says of the key
use crate::prelude::*;
use kfk_store::{Account, Allowed, Run};
use kfk_token::{key_settings, Key};
use kfk_util::dollars;

/// The path of the kfk that Claude Code runs for the key: this one; or what `KFK_KEY_HELPER` names (the tests' way in:
/// they have no `kfk`).
fn helper() -> Result<String> {
    let named = std::env::var("KFK_KEY_HELPER").ok().filter(|h| !h.is_empty());
    Ok(named.unwrap_or(std::env::current_exe()?.to_string_lossy().into_owned()))
}

/// the flags of its owner (`agent_flags`) name settings of their own: of two, Claude Code reads the last only
pub fn names_settings(flags: &[String]) -> bool {
    flags.iter().any(|f| f == "--settings" || f.starts_with("--settings="))
}

/// the flag by which Claude Code ends a session at a limit of its cost, in US dollars
pub(crate) const BUDGET: &str = "--max-budget-usd";

/// The limit of a session's cost that its owner's flags name, if they do: the last one, as Claude Code reads it.
fn own_budget(flags: &[String]) -> Option<f64> {
    let named = flags.iter().enumerate().rev().find_map(|(i, f)| match f.strip_prefix(BUDGET)? {
        "" => flags.get(i + 1).map(String::as_str),
        joined => joined.strip_prefix('='),
    });
    named?.parse().ok()
}

/// What an attempt on an API key is started with.
pub(crate) struct OnKey {
    /// (to take it out of what Claude Code says; the session has it from the helper)
    key: Key,
    /// the value of `--settings`
    pub settings: String,
    /// the address that the key is sent to
    pub to: String,
    /// up to how much it may cost
    pub allowed: Allowed,
    /// where that limit stands
    pub by: &'static str,
}

/// The note of an attempt on a key that is off, or that kfk turned off (`why`). In words of its own: a runner looks for
/// a token on an account whose sign-in was refused (`was_rejected`), and none is ever here.
fn off(slot: i64, why: &str) -> String {
    match why {
        "" => format!("the API key in slot {slot} is off; moved to another"),
        why => format!("the API key in slot {slot} was turned off ({why}); moved to another"),
    }
}

/// The key is left alone for a while, for models of this one's family; the note that the attempt ends with.
fn leave(s: &Store, run: &Run, why: &str) -> Result<String> {
    let mark = Win { util: Some(100.0), status: Some("rejected".into()), reset: Some(now() + KEPT_OUT_S) };
    s.record_windows(run.slot, &[("blocked".to_string(), mark)].into_iter().collect(), &run.model)?;
    Ok(format!("the API key in slot {} {why}; moved to another", run.slot))
}

/// How an attempt ends that was begun on a key whose owner gave the yes anew before its agent was there: it belongs to
/// neither yes, the new one counts from the next attempt on. Its runner begins that one at once.
pub(crate) const RENEWED: &str = "the yes to its API key was given anew before its agent was started; the next attempt goes by that one";

/// What an attempt on the account `a`, which is on an API key, is started with; or the note it ends with, not counted:
/// its owner has given no yes to paying (`Store::pay`); or the key cannot be used, and then kfk turns it off. An error
/// (`RENEWED`) where the yes was given after this attempt had begun. One that cannot be read just now is left alone for a while: unlike a token it is not
/// waited for, as it is the last place that a task goes to, and what goes before it may have room meanwhile.
pub(crate) fn on_key(s: &Store, vault: &dyn Vault, run: &Run, a: &Account, flags: &[String]) -> Result<Result<OnKey, String>> {
    let Some(paid) = &a.paid else { return Ok(Err(off(run.slot, ""))) };
    if paid.after >= run.id {
        return Err(anyhow!("{RENEWED}"));
    }
    let unfit = |why: &str| s.stop_paying(run, why).map(|_| Err(off(run.slot, why)));
    if names_settings(flags) {
        return unfit("agent_flags name --settings, which kfk needs to hand over the key");
    }
    match vault.read(run.slot) {
        Err(e) => leave(s, run, &format!("could not be read ({e})")).map(Err),
        Ok(kept) => match kept.as_deref().and_then(Key::of) {
            None => unfit("no API key is kept for it"),
            Some(key) => {
                let allowed = s.allowed(run);
                let (allowed, by) = match own_budget(flags) {
                    Some(usd) if usd < allowed.usd => (Allowed { usd, rest: false }, "--max-budget-usd in agent_flags"),
                    _ => (allowed, "key_run_usd"),
                };
                Ok(Ok(OnKey { key, settings: key_settings(&helper()?, run.slot, None, Some(&paid.to)), to: paid.to.clone(), allowed, by }))
            }
        },
    }
}

/// What the end of an attempt says of the API key it ran on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum KeyEnd {
    /// nothing: the attempt is judged by its check, as any other
    Served,
    /// too many requests at once, or a server that is busy or was not reached: the key is left alone for a while
    Busy,
    /// the key has no such model, or there is none: it is left alone for models of that family
    NoModel,
    /// Claude Code could not get the key from kfk: the next attempt looks itself at what is kept (`on_key`)
    NotHanded,
    /// anything else that the API said no to: the key was refused, its organization has no credit or is at its own
    /// limit; and what kfk does not know
    Unfit,
}

/// What the end of an attempt says of its key, by what Claude Code reports of the error it ended on, and not by words: an
/// agent may write "rate limit" itself. What kfk does not know turns the key off. That can stop work for nothing; the
/// other way, attempts would fail one after another and climb to dearer models, on a key that is paid by use.
///
/// What is wrong with the request is the task's fault and not the key's: the next key would meet the same. (Claude Code's
/// words are read for one of these, a prompt that is too long, which it reports as it does a limit of the organization.)
pub fn key_end(o: &Parsed) -> KeyEnd {
    let too_long = || o.said().to_lowercase().contains("prompt is too long");
    match (o.api_error.as_str(), o.api_kind.as_str(), o.api_status) {
        ("", _, 0) | ("max_output_tokens", ..) | ("invalid_request", _, 413) => KeyEnd::Served,
        ("invalid_request", "request_too_large" | "many_image_dimension_limit" | "tool_history_mismatch", _) => KeyEnd::Served,
        ("invalid_request", kind, _) if kind.starts_with("pdf_") || too_long() => KeyEnd::Served,
        ("invalid_request", _, 401) => KeyEnd::NotHanded,
        ("model_not_found", ..) => KeyEnd::NoModel,
        ("rate_limit" | "overloaded" | "server_error", ..) | ("unknown", _, 0) | (_, _, 408 | 429 | 500..=599) => KeyEnd::Busy,
        // (a 403 of something between here and the API: a firewall, or a place it is not served from)
        (_, "request_forbidden" | "network_edge_blocked", _) => KeyEnd::Busy,
        _ => KeyEnd::Unfit,
    }
}

impl OnKey {
    /// The flags that go last, after those of its owner: Claude Code reads the last of each.
    pub fn flags(&self) -> [String; 4] {
        [BUDGET.to_string(), format!("{:.2}", self.allowed.usd), "--settings".to_string(), self.settings.clone()]
    }
    /// After the agent has gone: what is kept of the key by how the attempt ended, and the note that the attempt ends with
    /// if it is not to be judged. An error of the API is judged by the check only where the task is at fault (`key_end`):
    /// any other would be a failed attempt, and the next one would run on a dearer model.
    pub fn ended(&self, s: &Store, run: &Run, o: &Parsed) -> Result<Option<String>> {
        // (a session that had its key from elsewhere was not paid with this one; its work is judged all the same)
        match o.key_source.as_str() {
            "" | BY_HELPER => false,
            "none" => s.stop_paying(run, "Claude Code did not use it: it ran on no key, but on a token or a login")?,
            other => s.stop_paying(run, &format!("Claude Code did not use it: it had a key from {other}"))?,
        };
        // (Where Claude Code ended it at what was left of the amount, that is not the task's fault, and its next attempt
        // goes on from what is there. At the limit that every attempt has, it is judged, as at its time limit.)
        if o.over_budget && self.allowed.rest {
            return Ok(Some(format!("the {} that were left of the amount for the API key in slot {} are used; moved to another", dollars(self.allowed.usd), run.slot)));
        }
        let status = if o.api_status > 0 { format!(", status {}", o.api_status) } else { String::new() };
        match key_end(o) {
            KeyEnd::Served => return Ok(None),
            KeyEnd::Unfit => self.unfit(s, run, o, &status),
            KeyEnd::Busy => leave(s, run, &format!("was not served ({}{status})", o.api_error)),
            KeyEnd::NoModel => leave(s, run, &format!("has no model {}", run.model)),
            KeyEnd::NotHanded => leave(s, run, "was not handed over: Claude Code could not get it from kfk"),
        }
        .map(Some)
    }
    /// kfk turns the key off, with Claude Code's words for why. The note says so unless the key is on all the same: its
    /// owner has said yes again since this attempt began.
    fn unfit(&self, s: &Store, run: &Run, o: &Parsed, status: &str) -> Result<String> {
        let said: String = self.key.out_of(o.said()).chars().take(160).collect();
        let why = if said.is_empty() { format!("{}{status}", o.api_error) } else { said };
        s.stop_paying(run, &why)?;
        Ok(match s.account(run.slot)?.is_some_and(|a| a.paid.is_some()) {
            true => format!("the API key in slot {} was not served ({why}), and its owner has said yes to it again since; moved to another", run.slot),
            false => off(run.slot, &why),
        })
    }
}
