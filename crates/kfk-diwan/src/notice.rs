//! Claude Code's limit notice, told apart from the same words a node only prints

/// what a limit notice on a pane says
#[derive(Debug, PartialEq, Clone)]
pub struct Notice {
    /// the model named in the notice ("Fable" in "You've hit your Fable limit"); None for the general notice
    pub model: Option<String>,
    /// the text after "resets", e.g. "Dec 9 at 6pm (Asia/Tokyo)"
    pub resets: Option<String>,
}

/// The limit notice a pane waits on. It counts only when it is the last thing in the transcript (after it come only
/// the "/..." hint and auto-compact lines, then the input frame), starts its line (bare, or after "⎿"), carries
/// " · resets", is not the output of a tool call, and the status lines show no "esc to interrupt". So a notice a
/// node quotes, one followed by more work, and an old one above kfk's restart message do not count.
pub fn limit_notice(pane: &str) -> Option<Notice> {
    let lines = tail(pane);
    let (talk, chrome) = lines.split_at(frame(&lines).unwrap_or(lines.len()));
    if chrome.iter().any(|l| l.to_ascii_lowercase().contains("esc to interrupt")) {
        return None;
    }
    let i = talk.iter().rposition(|l| !after_notice(l))?;
    let notice = parse(talk[i])?;
    let head = talk[..i].iter().rposition(|l| !l.starts_with(char::is_whitespace));
    match head {
        Some(h) if tool_call(talk[h]) && !talk[h + 1..i].iter().any(|l| l.trim_start().starts_with('⎿')) => None,
        _ => Some(notice),
    }
}

/// the last 25 non-empty lines of a pane
pub(crate) fn tail(pane: &str) -> Vec<&str> {
    let lines: Vec<&str> = pane.lines().filter(|l| !l.trim().is_empty()).collect();
    lines[lines.len().saturating_sub(25)..].to_vec()
}

/// where Claude Code's input frame (a rule, then the "❯" prompt) starts; a dialog takes its place
pub(crate) fn frame(lines: &[&str]) -> Option<usize> {
    let prompt = |l: &str| {
        let t = l.trim();
        t.starts_with('❯') || t == ">" || t.starts_with("> ")
    };
    (0..lines.len().saturating_sub(1)).rev().find(|&i| lines[i].trim().starts_with("──") && prompt(lines[i + 1]))
}

fn after_notice(line: &str) -> bool {
    let t = line.trim();
    t.starts_with('/') || t.contains("auto-compact")
}

fn tool_call(head: &str) -> bool {
    let Some(t) = head.strip_prefix('⏺').or_else(|| head.strip_prefix('●')) else { return false };
    let name = t.trim_start().split_once('(').map_or("", |(n, _)| n);
    !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || "_:-".contains(c))
}

fn parse(line: &str) -> Option<Notice> {
    let t = line.trim_start();
    let s = match t.strip_prefix('⎿') {
        Some(r) => r.trim_start(),
        None if t.len() == line.len() => t,
        None => return None,
    }
    .replace('’', "'");
    let low = s.to_ascii_lowercase();
    let at = low.find(" · resets")?;
    let head = &low[..at];
    let resets = Some(s[at + " · resets".len()..].trim().to_string()).filter(|r| !r.is_empty());
    let model = if let Some(m) = head.strip_prefix("you've hit your ").and_then(|h| h.strip_suffix("limit")) {
        let m = s["you've hit your ".len()..][..m.len()].trim();
        Some(m).filter(|m| !m.is_empty()).map(str::to_string)
    } else if head.ends_with("limit reached") {
        None
    } else {
        return None;
    };
    // a notice is short; a longer line that ends the same way is a sentence about one
    (head.split(' ').count() <= 7).then_some(Notice { model, resets })
}
