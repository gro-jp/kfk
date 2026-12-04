//! what a node's pane is waiting for that no LLM can answer
use crate::notice::{frame, limit_notice, tail};

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Wait {
    /// Claude asks whether the project folder is trusted: the owner's call, never kfk's
    Trust,
    /// first use of bypass-permissions mode on this machine
    Bypass,
    /// the account's token no longer works
    Login,
    /// the account hit a usage limit in mid-session
    Limit,
}

impl Wait {
    pub fn note(self) -> &'static str {
        match self {
            Wait::Trust => "waiting for the owner: accept the folder trust dialog (kfk attach)",
            Wait::Bypass => "waiting for the owner: accept bypass-permissions mode (kfk attach)",
            Wait::Login => "its account needs a new sign-in (kfk auth <slot>, then kfk swap)",
            Wait::Limit => "its account hit a usage limit",
        }
    }
}

/// The note to keep on a node's seat for what its screen waits for (`Wait::note`; `was`: the note it has). `held`:
/// diwan may not restart the node before then (it did 3 times in the last hour), so it neither asks about a limit
/// nor moves the node. A limit that comes meanwhile is noted in other words, which say so: the round that may move
/// the node again then takes the limit for one that is on the screen for the first time, and asks its account at
/// once (`off_limit`). A limit that was noted before stays noted as it was.
pub fn note_for(wait: Option<Wait>, was: &str, held: Option<f64>) -> String {
    match (wait, held) {
        (Some(Wait::Limit), Some(t)) if was != Wait::Limit.note() => format!("{}; diwan restarted it 3 times in the last hour, and does not move it before {}", Wait::Limit.note(), kfk_util::until(Some(t))),
        _ => wait.map(Wait::note).unwrap_or_default().to_string(),
    }
}

/// read the visible tail of a pane. Trust, bypass and the sign-in dialogs replace Claude Code's input frame, so with
/// the frame on screen their words are only printed. A limit with the frame on screen is what `limit_notice` finds;
/// without it, a dialog or a part of a screen is read by `at_limit`.
pub fn pane_wait(pane: &str) -> Option<Wait> {
    let lines = tail(pane);
    let dialog = frame(&lines).is_none();
    let low: Vec<String> = lines.iter().map(|l| l.to_lowercase()).collect();
    let text = low.join("\n");
    let has = |x: &str| text.contains(x);
    if dialog && has("trust this folder") {
        Some(Wait::Trust)
    } else if dialog && has("bypass permissions mode") && has("yes, i accept") {
        Some(Wait::Bypass)
    } else if (dialog && (has("select login method") || has("paste code here"))) || has("please run /login") {
        Some(Wait::Login)
    } else if limit_notice(pane).is_some() || (dialog && at_limit(&low)) {
        Some(Wait::Limit)
    } else {
        None
    }
}

/// A screen without the input frame is at a limit: nothing has come after the last line that names one, or the question that follows a
/// limit ("stop and wait for limit to reset", "what do you want to do?") stands below it before anything else has
/// come. A node that is resumed draws its conversation again, an old limit included, and goes on below it (Claude
/// Code 2.1.337): what comes after it is output (a line that starts with "⏺") or a prompt that was sent ("❯ <text>"
/// at the start of a line). The words of the question in output, or in a prompt, are no question on the screen.
fn at_limit(tail: &[String]) -> bool {
    let named = |l: &str| l.contains("hit your limit") || hit_a_named_limit(l) || l.contains("usage limit reached") || l.contains("limit reached ·");
    let asks = |l: &str| l.contains("stop and wait for limit to reset");
    let Some(at) = tail.iter().rposition(|l| named(l) || asks(l)) else { return false };
    // (a prompt that was sent stands at the start of its line; a "❯" further in is the cursor of a dialog)
    let sent = |l: &str| l.strip_prefix('❯').is_some_and(|rest| !rest.trim().is_empty());
    let drawn = |l: &str| !l.trim_start().starts_with('⏺') && !sent(l);
    let Some(more) = tail.iter().enumerate().skip(at + 1).position(|(_, l)| !drawn(l)) else { return true };
    tail.iter().enumerate().take(at + more + 1).skip(at).any(|(_, l)| drawn(l) && (asks(l) || l.contains("what do you want to do?")))
}

/// "you've hit your fable limit", "...your weekly limit": a limit that Claude Code names by one word
fn hit_a_named_limit(line: &str) -> bool {
    line.match_indices("hit your ").any(|(at, said)| {
        let rest = &line[at + said.len()..];
        let word = rest.find(|c: char| !c.is_alphanumeric() && c != '-').unwrap_or(rest.len());
        word > 0 && rest[word..].starts_with(" limit")
    })
}
