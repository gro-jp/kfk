//! Where a seat's work stands, for a node that starts a new session: what the session before left for it, and its
//! open tickets as the store has them. A page of plain text with a bound: a model reads it at the start of every
//! new session, and what it leaves out is one `kfk task show` away.
use anyhow::Result;
use kfk_store::{Seat, Store, Task, TaskFilter};
use kfk_util::{ago, stamp};

/// how many characters the page may have; what is beyond is left out, and said to be
pub const PAGE_MAX: usize = 24000;
/// how far back the page looks for what was closed, where the session before left no mark of when it ended
const BACK_S: f64 = 12.0 * 3600.0;

/// one line: `text` with its line ends as spaces, and no more than its first `n` characters
fn cut(text: &str, n: usize) -> String {
    let one = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if one.chars().count() <= n { one } else { format!("{}...", one.chars().take(n).collect::<String>()) }
}

/// the tickets beneath one, by where they stand: "5 below: 2 running, 1 todo, 2 done"
fn counts(below: &[Task]) -> String {
    let n = |st: &str| below.iter().filter(|k| k.status == st).count();
    let parts: Vec<String> = ["running", "todo", "blocked", "failed", "done", "cancelled"].iter().filter(|st| n(st) > 0).map(|st| format!("{} {st}", n(st))).collect();
    if below.is_empty() { "nothing below it yet".into() } else { format!("{} below: {}", below.len(), parts.join(", ")) }
}

/// The lines of one open milestone: where it stands, then what is running, blocked and failed beneath it (`below`)
/// and the last note on it. `who` names its orchestrator, on the page of cos.
fn milestone(s: &Store, m: &Task, below: &[Task], who: &str, t: f64) -> Result<Vec<String>> {
    let mut out = vec![format!("{} {who}{}{} | {} | {}", m.label, m.status, if m.paused { " (paused)" } else { "" }, counts(below), cut(&m.title, 70))];
    if m.status == "blocked" {
        out.push(format!("    blocked: {}", cut(&m.result, 160)));
    }
    let at = |st: &str| below.iter().filter(|k| k.status == st).collect::<Vec<_>>();
    if !at("running").is_empty() {
        out.push(format!("    running: {}", at("running").iter().map(|k| k.label.as_str()).collect::<Vec<_>>().join(", ")));
    }
    for st in ["blocked", "failed"] {
        let v = at(st);
        out.extend(v.iter().rev().take(3).map(|k| format!("    {st} {}: {}", k.label, cut(&k.result, 120))));
        if v.len() > 3 {
            out.push(format!("    and {} more {st}: kfk task ls --parent {} --status {st}", v.len() - 3, m.label));
        }
    }
    if let Some((ts, actor, _, text)) = s.events(Some(m.id), &["note"], 1)?.pop() {
        out.push(format!("    note by {actor}, {} ago: {}", ago(Some(ts), t), cut(&text, 140)));
    }
    Ok(out)
}

/// the page of cos: every open goal with its open milestones, what closed since the session before, what waits for
/// the owner, and the orchestrators
fn cos_page(s: &Store, seat: &Seat, t: f64, out: &mut Vec<String>) -> Result<()> {
    let open = |kind: &str| s.tasks(&TaskFilter { kind: Some(kind.into()), open: true, limit: 500, ..Default::default() });
    let (goals, miles, seats) = (open("goal")?, open("milestone")?, s.seats()?);
    let who = |m: &Task| match seats.iter().find(|x| x.seat == m.owner) {
        Some(x) if x.state == "up" => format!("{} ", m.owner),
        Some(_) => format!("{} (not running) ", m.owner),
        None => "(no orchestrator) ".to_string(),
    };
    let lines = |m: &Task| -> Result<Vec<String>> { Ok(milestone(s, m, &s.descendants(m.id)?, &who(m), t)?.into_iter().map(|l| format!("  {l}")).collect()) };
    out.push(format!("open goals and their open milestones ({} and {}):", goals.len(), miles.len()));
    for g in &goals {
        out.push(format!("{} {}{} | {}", g.label, g.status, if g.paused { " (paused)" } else { "" }, cut(&g.title, 90)));
        if g.status == "blocked" {
            out.push(format!("    blocked: {}", cut(&g.result, 160)));
        }
        let mine: Vec<&Task> = miles.iter().filter(|m| m.parent == Some(g.id)).collect();
        if mine.is_empty() {
            out.push("  no open milestone under it".into());
        }
        for m in mine {
            out.extend(lines(m)?);
        }
    }
    let loose: Vec<&Task> = miles.iter().filter(|m| !goals.iter().any(|g| Some(g.id) == m.parent)).collect();
    if !loose.is_empty() {
        out.push("open milestones under no open goal:".into());
        for m in loose {
            out.extend(lines(m)?);
        }
    }
    let since = [seat.handoff_at, seat.said_at, seat.told_at].into_iter().flatten().fold(None, |a: Option<f64>, b| Some(a.map_or(b, |a| a.max(b)))).unwrap_or(t - BACK_S);
    let closed = s.closed_since("milestone", since, 20)?;
    if !closed.is_empty() {
        out.push(format!("milestones closed in the last {} (since {}), the last one first:", ago(Some(since), t), stamp(since, "%m-%d %H:%M")));
        out.extend(closed.iter().map(|k| format!("  {} {} ({}, {} ago){}", k.label, k.status, if k.owner.is_empty() { "-" } else { &k.owner }, ago(Some(k.updated), t), if k.result.is_empty() { String::new() } else { format!(": {}", cut(&k.result, 100)) })));
    }
    let blocked = s.tasks(&TaskFilter { status: Some("blocked".into()), limit: 500, ..Default::default() })?;
    let needs: Vec<&Task> = blocked.iter().filter(|k| k.result.starts_with("needs owner")).collect();
    if !blocked.is_empty() {
        out.push(format!("blocked tickets: {}, {} of them waiting for the owner (kfk task ls --status blocked){}", blocked.len(), needs.len(), if needs.is_empty() { "" } else { "; the newest of those:" }));
        out.extend(needs.iter().rev().take(5).map(|k| format!("  {} ({}): {}", k.label, if k.owner.is_empty() { "-" } else { &k.owner }, cut(&k.result, 140))));
    }
    let mut orchs = vec![];
    for x in seats.iter().filter(|x| x.role == "orch") {
        let (r, w, b) = s.open_counts(&x.seat)?;
        orchs.push(format!("{} {} ({r} running, {w} todo, {b} blocked)", x.seat, if x.state == "up" { "up" } else { "not running" }));
    }
    out.push(format!("orchestrators: {}", if orchs.is_empty() { "none yet".into() } else { orchs.join("; ") }));
    out.push("next: what closed is the owner's to hear of, as your role says. An orchestrator that is not running does nothing for the milestones it owns: kfk up starts those that kfk down stopped. Then go on from what the session before left you.".into());
    Ok(())
}

/// the page of an orchestrator: its open milestones, and what else it owns that is open
fn orch_page(s: &Store, seat: &Seat, t: f64, out: &mut Vec<String>) -> Result<()> {
    let own = |kind: Option<&str>| s.tasks(&TaskFilter { owner: Some(seat.seat.clone()), kind: kind.map(String::from), open: true, limit: 500, ..Default::default() });
    let (miles, mut under) = (own(Some("milestone"))?, vec![]);
    out.push(if miles.is_empty() { "you own no open milestone".to_string() } else { format!("your open milestones ({}):", miles.len()) });
    for m in &miles {
        let below = s.descendants(m.id)?;
        out.extend(milestone(s, m, &below, "", t)?);
        under.extend(below.iter().map(|k| k.id));
    }
    let others: Vec<String> = own(None)?.into_iter().filter(|k| k.kind != "milestone" && !under.contains(&k.id)).map(|k| k.label).collect();
    if !others.is_empty() {
        out.push(format!("open tickets of yours under none of them: {}{}", others.iter().take(30).cloned().collect::<Vec<_>>().join(", "), if others.len() > 30 { format!(" and {} more (kfk task ls --owner {} --open)", others.len() - 30, seat.seat) } else { String::new() }));
    }
    out.push("next: for each milestone that has tasks running or waiting, run `kfk exec <milestone>` again in the background: it joins what is running and ends with the summary. A milestone with nothing below it is yours to cut. Then go on from what the session before left you.".into());
    Ok(())
}

/// the page for a seat, at `t`
pub fn brief(s: &Store, seat: &Seat, t: f64) -> Result<String> {
    let mut out = vec![
        format!("kfk brief for {} ({}), {}", seat.seat, if seat.role == "cos" { "chief of staff" } else { "orchestrator" }, stamp(t, "%Y-%m-%d %H:%M")),
        "The work is on record in kfk, and this page says where it stands; `kfk task show <label>` says more of one ticket.".to_string(),
        String::new(),
    ];
    if seat.handoff.is_empty() {
        out.push("No hand-off is on record for this seat.".into());
    } else if seat.handoff_old {
        // (a session went since that wrote none: it was replaced in the middle of a turn, or without being asked)
        let head = format!("The session before yours left no hand-off. The one on record is older: a session before that one wrote it, {} ago. Some of it may be done or overtaken since: where it and the tickets differ, the tickets are right.", ago(seat.handoff_at, t));
        out.extend([head, seat.handoff.clone(), "(end of the older hand-off)".to_string()]);
    } else {
        out.extend([format!("left for you by the session before, {} ago:", ago(seat.handoff_at, t)), seat.handoff.clone(), "(end of what it left)".to_string()]);
    }
    // (what it was told and what it said after its hand-off, or without one: a session that ended with no time to
    // write. In the order they came: a prompt after its last word is one it had not answered.)
    let after = |text: &str, at: Option<f64>| (!text.is_empty() && at.unwrap_or(0.0) > seat.handoff_at.unwrap_or(0.0)).then(|| at.unwrap_or(0.0));
    let (told, said) = (after(&seat.told, seat.told_at), after(&seat.said, seat.said_at));
    let open = told.is_some_and(|at| at > seat.said_at.unwrap_or(0.0));
    let mut last = vec![
        told.map(|at| (at, format!("the last thing it was told, {} ago{}: {}", ago(Some(at), t), if open { ", which it had not answered" } else { "" }, cut(&seat.told, 1000)))),
        said.map(|at| (at, format!("the last thing it said, {} ago: {}", ago(Some(at), t), cut(&seat.said, 600)))),
    ];
    last.sort_by(|a, b| a.as_ref().map(|x| x.0).partial_cmp(&b.as_ref().map(|x| x.0)).unwrap_or(std::cmp::Ordering::Equal));
    out.extend(last.into_iter().flatten().map(|(_, line)| line));
    out.push(String::new());
    if seat.role == "cos" {
        cos_page(s, seat, t, &mut out)?;
    } else {
        orch_page(s, seat, t, &mut out)?;
    }
    let page = out.join("\n");
    Ok(if page.chars().count() > PAGE_MAX { format!("{}\n(the page is cut here, at {PAGE_MAX} characters: kfk task ls --open says the rest)", page.chars().take(PAGE_MAX).collect::<String>()) } else { page })
}
