//! what a node's pane is waiting for that no LLM can answer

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

/// What Claude Code's limit notice says ("You've hit your Fable limit · resets Dec 9 at 6pm (Asia/Tokyo)").
#[derive(Debug, PartialEq, Clone, Default)]
pub struct LimitNotice {
    /// what it names the limit by, as written ("Fable", "weekly"); `None`: nothing
    pub name: Option<String>,
    /// what stands after "resets"; `None`: it names no time
    pub resets: Option<String>,
}

/// Read the visible tail of a pane. A dialog takes the place of the input box: with the box there, the words of one
/// are only printed. Claude Code asks whether the folder is trusted, and about bypass-permissions mode, before there is
/// any conversation: with output on the screen, their words are printed too.
pub fn pane_wait(pane: &str) -> Option<Wait> {
    let lines = tail(pane);
    let text = lines.join("\n").to_lowercase();
    let has = |x: &str| text.contains(x);
    let input = input_box(&lines);
    let (dialog, talked) = (input.is_none(), lines.iter().any(|l| l.starts_with(['⏺', '●'])));
    if dialog && !talked && has("trust this folder") {
        Some(Wait::Trust)
    } else if dialog && !talked && has("bypass permissions mode") && has("yes, i accept") {
        Some(Wait::Bypass)
    } else if signed_out(&lines) || dialog && (has("select login method") || has("paste code here")) {
        Some(Wait::Login)
    } else if limit_notice(pane).is_some() || dialog && asked(&lines) {
        Some(Wait::Limit)
    } else {
        None
    }
}

/// The limit the screen is at. While Claude Code waits for a reset to go on by itself, it says so below the input box
/// ("⚠ Usage limit reached · limit resets 1:24pm"), whatever has come above it. Otherwise the notice in the
/// conversation counts, only as Claude Code draws it, a line of its own that is not the output of a tool, and only
/// while nothing has come after it, or the question that follows a limit ("What do you want to do?", "Stop and wait for
/// limit to reset") stands in place of the input box. A node that is resumed draws its conversation again, an old limit
/// included, and goes on below it; one that is at work ("esc to interrupt" below the box) is at no limit. What is typed
/// in the box and not sent counts for nothing.
pub fn limit_notice(pane: &str) -> Option<LimitNotice> {
    let lines = tail(pane);
    let input = input_box(&lines);
    let talk = &lines[..input.unwrap_or(lines.len())];
    if at_work(&lines) {
        return None;
    }
    let last = (0..talk.len()).rev().filter(|&i| !printed(talk, i)).find_map(|i| Some((i, notice_in(talk[i])?)));
    if let Some(waits) = below_the_box(&lines).iter().find_map(|l| l.trim().strip_prefix("⚠ Usage limit reached")) {
        let resets = waits.split(" · ").find_map(|part| part.strip_prefix("limit resets ")).map(str::to_string);
        // (the notice says which limit it is, when it is the one of this wait: its time has the zone besides)
        let same = |n: &LimitNotice| resets.as_ref().is_some_and(|at| n.resets.as_ref().is_some_and(|r| r.starts_with(at.as_str())));
        return Some(last.map(|(_, n)| n).filter(same).unwrap_or(LimitNotice { name: None, resets }));
    }
    let (at, notice) = last?;
    let below = &talk[at + 1..];
    let gone_on = below.iter().position(|l| came(l));
    let question = |l: &&str| asks(l) || l.to_lowercase().contains("what do you want to do?");
    gone_on.is_none_or(|end| input.is_none() && (below[..end].iter().any(question) || asked(&lines))).then_some(notice)
}

/// Claude Code says that the sign-in was refused ("OAuth token revoked · Please run /login"), and nothing has come
/// after it, nor was it mended there; a node at work is signed in.
fn signed_out(lines: &[&str]) -> bool {
    let talk = &lines[..input_box(lines).unwrap_or(lines.len())];
    let own = |i: usize| (talk[i].starts_with("  ⎿") || !talk[i].starts_with(char::is_whitespace)) && !printed(talk, i);
    let refused = (0..talk.len()).rev().find(|&i| own(i) && talk[i].to_lowercase().contains("please run /login"));
    !at_work(lines) && refused.is_some_and(|at| !talk[at..].iter().any(|l| came(l) || l.contains("Login successful")))
}

/// the last 25 lines that are not empty
fn tail(pane: &str) -> Vec<&str> {
    let lines: Vec<&str> = pane.lines().filter(|l| !l.trim().is_empty()).collect();
    lines[lines.len().saturating_sub(25)..].to_vec()
}

/// Where the input box starts: a rule, which carries the session's name when it has one ("──── o1 ─"), the "❯" line
/// below it, and another rule further down.
fn input_box(lines: &[&str]) -> Option<usize> {
    let rule = |l: &str| l.starts_with("───");
    (1..lines.len()).rev().find(|&i| rule(lines[i - 1]) && lines[i].starts_with('❯') && lines[i + 1..].iter().any(|l| rule(l))).map(|i| i - 1)
}

/// the lines below the input box, where there is one: Claude Code's own
fn below_the_box<'a>(lines: &'a [&'a str]) -> &'a [&'a str] {
    let end = input_box(lines).and_then(|_| lines.iter().rposition(|l| l.starts_with("───")));
    &lines[end.unwrap_or(lines.len())..]
}

fn at_work(lines: &[&str]) -> bool {
    below_the_box(lines).iter().any(|l| l.contains("esc to interrupt"))
}

/// the question that follows a limit is the last thing on the screen
fn asked(lines: &[&str]) -> bool {
    lines.iter().rposition(|l| asks(l)).is_some_and(|at| !lines[at..].iter().any(|l| came(l)))
}

fn asks(line: &str) -> bool {
    line.to_lowercase().contains("stop and wait for limit to reset")
}

/// The node went on: output ("⏺", or "●" where the terminal has no "⏺"; "  Ran 2 shell commands", the calls of a turn
/// folded into a line), a message that was sent ("❯ <text>", or "› <text>" from another session, at the start of its
/// line: a "❯" further in is the cursor of a dialog), or the reset that Claude Code waited for. A command by itself
/// ("❯ /context", "❯ /login") is none of them: where it sends something, output comes after it.
fn came(line: &str) -> bool {
    let command = |said: &str| said.split_whitespace().next().and_then(|w| w.strip_prefix('/')).is_some_and(|w| w.chars().all(|c| c.is_alphanumeric() || "_:-".contains(c)));
    let sent = |said: &str| !said.trim().is_empty() && !command(said);
    line.trim_start().starts_with('⏺')
        || line.starts_with('●')
        || line.starts_with("  Ran ")
        || line.strip_prefix(['❯', '›']).is_some_and(sent)
        || line.contains("Usage limit reset · Continuing")
        || line.contains("Usage limit available again")
}

/// Line `i` is the first that a tool printed: "  ⎿  <line>" under the call, "⏺ Bash(cat notes.txt)" or "⏺ files - read
/// (MCP)(...)". Those after it stand further in, as the rest of a long call does; a second "⎿" under the same call is
/// Claude Code's own. A sentence that begins with "pane_wait(pane)" is no call: the name of a tool has a capital.
fn printed(talk: &[&str], i: usize) -> bool {
    let above = talk[..i].iter().rev().take_while(|l| !l.starts_with("  ⎿")).find(|l| !l.starts_with("   "));
    let call = above.and_then(|l| l.strip_prefix(['⏺', '●'])).map(str::trim_start).unwrap_or_default();
    let tool = call.split_once('(').map_or("", |(tool, _)| tool);
    let named = (tool.starts_with(char::is_uppercase) || tool.starts_with("mcp__")) && tool.chars().all(|c| c.is_alphanumeric() || "_:-".contains(c));
    talk[i].starts_with("  ⎿") && (named || call.contains(" (MCP)("))
}

/// The notice on a line, if it is one: at the start of the line or after "  ⎿", in a few words that name the limit,
/// with the time after a " · ". A line that starts with a sign ("∷ Usage limit reached · ...") says it again below the
/// notice, or is something else. A limit of the session's context is not one of the account's.
fn notice_in(line: &str) -> Option<LimitNotice> {
    let said = line.strip_prefix("  ⎿").map_or(line, str::trim_start).replace('’', "'");
    if !said.starts_with(char::is_alphanumeric) {
        return None;
    }
    let name = said.split(" · ").find_map(|part| {
        let words: Vec<&str> = part.split_whitespace().collect();
        let low: Vec<String> = words.iter().map(|w| w.to_lowercase()).collect();
        match low.iter().map(String::as_str).collect::<Vec<_>>()[..] {
            // (a notice is short: a longer line that begins with these words is a sentence about one)
            ["you've", "hit", "your", .., "limit"] if words.len() <= 7 => Some(words[3..words.len() - 1].join(" ")),
            ["usage" | "5-hour" | "weekly" | "session" | "spend", "limit", "reached"] => Some(String::new()),
            _ => None,
        }
    })?;
    let resets = said.split(" · ").find_map(|part| part.strip_prefix("resets")).unwrap_or_default().trim().to_string();
    Some(LimitNotice { name: Some(name).filter(|x| !x.is_empty()), resets: Some(resets).filter(|x| !x.is_empty()) })
}
