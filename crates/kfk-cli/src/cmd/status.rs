//! the fleet at a glance
use crate::ctx::{ran_on, Ctx};
use anyhow::Result;
use kfk_usage::{util, LOGIN};
use kfk_util::{ago, ktok, now, table, weighted};

/// how many of the tickets each owner has, the one with the most first: "o5 12, o2 3, - 1"
pub fn by_owner<'a>(tickets: impl Iterator<Item = &'a kfk_store::Task>) -> String {
    let mut by: Vec<(String, usize)> = vec![];
    for t in tickets {
        let own = if t.owner.is_empty() { "-".to_string() } else { t.owner.clone() };
        match by.iter_mut().find(|x| x.0 == own) {
            Some(x) => x.1 += 1,
            None => by.push((own, 1)),
        }
    }
    by.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    by.iter().map(|(who, n)| format!("{who} {n}")).collect::<Vec<_>>().join(", ")
}

/// the blocked tickets, the newest last
fn blocked(c: &Ctx, limit: i64) -> Result<Vec<kfk_store::Task>> {
    c.s.tasks(&kfk_store::TaskFilter { status: Some("blocked".into()), limit, ..Default::default() })
}

pub fn status(c: &Ctx, json: bool) -> Result<i32> {
    kfk_engine::recover(&c.s)?;
    let (seats, running) = (c.s.seats()?, c.s.running()?);
    let label = |id: i64| c.s.task(id).map(|t| t.label).unwrap_or_default();
    let fleet = kfk_diwan::session_there(&c.s);
    if json {
        let up = match &fleet { kfk_diwan::There::Unasked(_) => None, x => Some(*x == kfk_diwan::There::Yes) };
        // (`state` is what is on record: up is a node that is to run. `node` is how it is, as the table shows it)
        let seats = seats.iter().map(|s| {
            let mut seat = serde_json::to_value(s)?;
            seat["node"] = kfk_diwan::shown_state(&c.s, s).into();
            Ok(seat)
        }).collect::<Result<Vec<_>>>()?;
        let blocked = blocked(c, 200)?.iter().map(|t| super::task::json(c, t)).collect::<Result<Vec<_>>>()?;
        let running = running.iter().map(|r| super::task::run_json(c, r)).collect::<Result<Vec<_>>>()?;
        println!("{}", serde_json::json!({"fleet_up": up, "held_since": c.s.fleet_hold()?.map(|h| h.since), "diwan": kfk_diwan::diwan_pid(&c.s.kh), "seats": seats, "running": running, "blocked": blocked}));
        return Ok(0);
    }
    println!("fleet: {} | diwan: {} | project: {} | data: {}", match fleet { kfk_diwan::There::Yes => "up", kfk_diwan::There::Gone => "down", kfk_diwan::There::Unasked(_) => "unknown" }, if kfk_diwan::diwan_pid(&c.s.kh).is_some() { "on" } else { "off" }, c.s.cfg("project_dir"), c.s.kh);
    if let kfk_diwan::There::Unasked(why) = &fleet {
        println!("{why}: whether the nodes are up is not known");
    }
    if let Some(hold) = c.s.fleet_hold()? {
        println!("held since {} (kfk down): no agent starts and no attempt begins; kfk up lifts the hold and goes on with the work", kfk_util::stamp(hold.since, "%m-%d %H:%M"));
    }
    let (mut rows, mut notes) = (vec![], vec![]);
    for s in &seats {
        let node = kfk_diwan::shown_state(&c.s, s);
        // (that a process is alive is no longer so once it has ended, though diwan has not looked since)
        if !s.note.is_empty() && s.state == "up" && (s.note != kfk_diwan::NOT_SEEN || node == "unknown" && s.at_work()) {
            notes.push(format!("{}: {}", s.seat, s.note));
        }
        let u = c.s.account(s.slot.unwrap_or(LOGIN))?.and_then(|a| util(&a.wins, &s.model, now()).0);
        let (r, t, b) = c.s.open_counts(&s.seat)?;
        rows.push(vec![s.seat.clone(), node.to_string(), super::seats::pinned_slot(s), u.map(|u| format!("{}%", u as i64)).unwrap_or_else(|| "?".into()), format!("{}/{}", s.model, s.effort),
                       s.ctx.map(ktok).unwrap_or_else(|| "-".into()), r.to_string(), t.to_string(), b.to_string()]);
    }
    println!("{}", table(&["seat", "node", "slot", "usage", "model", "ctx", "running", "todo", "blocked"], &rows));
    notes.iter().for_each(|note| println!("{note}"));
    let waiting = running.iter().filter(|r| r.pending_since.is_some()).count();
    println!("\norchestrators up: {} of at most {} (max_orchestrators)", seats.iter().filter(|s| s.role == "orch" && s.state == "up").count(), c.s.cfgi("max_orchestrators"));
    println!("agents running: {} of {}{}", running.len() - waiting, c.s.cfgi("max_agents"), if waiting > 0 { format!(" (and {waiting} check(s) that wait for something outside: no agent, no place)") } else { String::new() });
    for r in &running {
        let title: String = c.s.task(r.task).map(|t| t.title).unwrap_or_default().chars().take(60).collect();
        println!("  {} run {} | {}/{} slot {} | {} | {title}", label(r.task), r.id, r.model, r.effort, ran_on(r), ago(Some(r.started), now()));
    }
    for line in super::paid::lines(&c.s)? {
        println!("{line}");
    }
    // What waits for the owner, each with what it asks. Of the rest that is blocked only how much, by the node that
    // owns it: that is the node's to mend or to ask about, and can be a great deal (every task a check set aside).
    let (asks, rest): (Vec<_>, Vec<_>) = blocked(c, 5000)?.into_iter().partition(|t| t.asks_owner());
    let own = |t: &kfk_store::Task| if t.owner.is_empty() { "-".to_string() } else { t.owner.clone() };
    for t in &asks {
        println!("needs you: {} ({}): {}", t.label, own(t), t.result);
    }
    if !rest.is_empty() {
        println!("blocked otherwise: {} ({}): theirs to mend or to ask about (kfk task ls --status blocked)", rest.len(), by_owner(rest.iter()));
    }
    // where the open milestones stand, and why what is to do beneath them has not begun (kfk report says which)
    let st = kfk_engine::standing(&c.s, &kfk_util::alive_as)?;
    if !st.miles.is_empty() {
        println!("{}\n{}", st.line(), st.todo_line());
    }
    let day = c.s.runs_since(now() - 86400.0)?;
    let nodes: i64 = c.s.spend_since(now() - 86400.0)?.iter().map(|x| x.weighted()).sum();
    if !day.is_empty() || nodes > 0 {
        let w: i64 = day.iter().map(|r| weighted(r.in_tok, r.cw_tok, r.cr_tok, r.out_tok)).sum();
        let pass = day.iter().filter(|r| r.status == "pass").count();
        println!("last 24h: {} agent runs, {pass} passed | weighted tokens: agents {}, nodes {}{}", day.len(), ktok(w), ktok(nodes), if pass > 0 { format!(" | {} per passed task, all in", ktok((w + nodes) / pass as i64)) } else { String::new() });
    }
    Ok(0)
}
