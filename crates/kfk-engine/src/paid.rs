//! an attempt on an API key, which is paid by use: what it takes to start one, and what its end says of the key
use crate::prelude::*;
use kfk_store::{Account, Run};
use kfk_token::{key_settings, Key};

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

/// What an attempt on an API key is started with.
pub(crate) struct OnKey {
    /// (to take it out of what Claude Code says; the session has it from the helper)
    key: Key,
    /// the value of `--settings`
    pub settings: String,
    /// the address that the key is sent to
    pub to: String,
}

/// The note of an attempt on a key that is off, or that kfk turned off (`why`). In words of its own: a runner looks for
/// a token on an account whose sign-in was refused (`was_rejected`), and none is ever here.
fn off(slot: i64, why: &str) -> String {
    match why {
        "" => format!("the API key in slot {slot} is off; moved to another"),
        why => format!("the API key in slot {slot} was turned off ({why}); moved to another"),
    }
}

/// What an attempt on the account `a`, which is on an API key, is started with; or the note it ends with, not counted:
/// its owner has given no yes to paying (`Store::pay`), or gave it after this attempt had begun; or the key cannot be
/// used, and then kfk turns it off. An error, as for a token, where the store cannot be read.
pub(crate) fn on_key(s: &Store, vault: &dyn Vault, run: &Run, a: &Account, flags: &[String]) -> Result<Result<OnKey, String>> {
    let Some(paid) = a.paid.as_ref().filter(|p| p.after < run.id) else { return Ok(Err(off(run.slot, ""))) };
    let unfit = |why: &str| s.stop_paying(run, why).map(|_| Err(off(run.slot, why)));
    if names_settings(flags) {
        return unfit("agent_flags name --settings, which kfk needs to hand over the key");
    }
    match vault.read(run.slot) {
        Err(e) => Err(anyhow!("{UNREAD} ({e})")),
        Ok(kept) => match kept.as_deref().and_then(Key::of) {
            None => unfit("no API key is kept for it"),
            Some(key) => Ok(Ok(OnKey { key, settings: key_settings(&helper()?, run.slot, None, Some(&paid.to)), to: paid.to.clone() })),
        },
    }
}

/// What the end of an attempt says of the API key it ran on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum KeyEnd {
    /// nothing: the attempt is judged by its check, as any other
    Served,
    /// too many requests at once, or a server that does not answer: the key is left alone for a while
    Busy,
    /// anything else that the API said no to: the key was refused, its organization has no credit or is at its own
    /// limit, it may not use the model; and what kfk does not know
    Unfit,
}

/// What the end of an attempt says of its key, by what Claude Code reports of the error it ended on, and not by words: an
/// agent may write "rate limit" itself. What kfk does not know turns the key off. That can stop work for nothing; the
/// other way, attempts would fail one after another and climb to dearer models, on a key that is paid by use.
///
/// (Claude Code's own words are read for one error, which it reports as it does a limit of the organization: a prompt
/// that is too long is the task's fault and not the key's.)
pub fn key_end(o: &Parsed) -> KeyEnd {
    let too_long = o.api_error == "invalid_request" && o.said().to_lowercase().contains("prompt is too long");
    match (o.api_error.as_str(), o.api_status) {
        ("", 0) | ("max_output_tokens", _) => KeyEnd::Served,
        _ if too_long => KeyEnd::Served,
        ("rate_limit" | "overloaded" | "server_error", _) | (_, 429 | 500..=599) => KeyEnd::Busy,
        _ => KeyEnd::Unfit,
    }
}

impl OnKey {
    /// After the agent has gone: what is kept of the key by how the attempt ended, and the note that the attempt ends with
    /// if it is not to be judged. An error of the API is never judged by the check: that would be a failed attempt, and
    /// the next one would run on a dearer model.
    pub fn ended(&self, s: &Store, run: &Run, o: &Parsed) -> Result<Option<String>> {
        let said: String = self.key.out_of(o.said()).chars().take(160).collect();
        // (a session that had its key from elsewhere was not paid with this one; its work is judged all the same)
        let elsewhere = !o.key_source.is_empty() && o.key_source != BY_HELPER;
        if elsewhere {
            s.stop_paying(run, &format!("Claude Code did not use it: it had a key from {}", o.key_source))?;
        }
        match key_end(o) {
            KeyEnd::Served => Ok(None),
            KeyEnd::Busy => {
                let mark = Win { util: Some(100.0), status: Some("rejected".into()), reset: Some(now() + KEPT_OUT_S) };
                s.record_windows(run.slot, &[("blocked".to_string(), mark)].into_iter().collect(), &run.model)?;
                let status = if o.api_status > 0 { format!(", status {}", o.api_status) } else { String::new() };
                Ok(Some(format!("the API key in slot {} was not served ({}{status}); moved to another", run.slot, o.api_error)))
            }
            KeyEnd::Unfit => {
                let why = if said.is_empty() { format!("{}, status {}", o.api_error, o.api_status) } else { said };
                s.stop_paying(run, &why)?;
                Ok(Some(off(run.slot, &why)))
            }
        }
    }
}
