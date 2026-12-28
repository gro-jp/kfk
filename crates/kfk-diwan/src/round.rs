//! one round of diwan
use crate::prelude::*;

/// one round of diwan; returns what it did
pub fn round(s: &Store, vault: &dyn Vault) -> Result<Vec<String>> {
    let mut acts = vec![];
    let n = kfk_engine::recover(s)?;
    if n > 0 {
        acts.push(format!("requeued {n} task(s) whose runner died"));
    }
    let up = session_up(s);
    for seat in s.seats()? {
        // (as it stands now: the nodes before it may have taken a while, and it may have been stopped or started)
        let Some(seat) = s.seat(&seat.seat)? else { continue };
        // (a tmux that does not answer for one answers for none)
        let st = match look(s, &seat) {
            Ok(st) => st,
            Err(e) => {
                acts.push(format!("{e}: the nodes were not looked at"));
                break;
            }
        };
        let act = match st {
            "stopped" => Ok(vec![]),
            "unknown" => out_of_sight(s, &seat),
            "up" => s.seat_born(&seat).and_then(|_| tend(s, vault, &seat)),
            // (in a session that is gone diwan starts nothing: that is kfk up's)
            _ if !up => Ok(vec![]),
            _ => revive(s, vault, &seat, st).map(|act| act.into_iter().collect()),
        };
        // (what went wrong with one node keeps neither the others waiting nor what a round does after them)
        acts.extend(act.unwrap_or_else(|e| vec![format!("{}: {e}", seat.seat)]));
    }
    if up {
        // after every node has been seen to: a round in which accounts are asked never holds up a move
        match sweep(s, vault) {
            Ok(said) => acts.extend(said),
            Err(e) => acts.push(format!("accounts not asked: {e}")),
        }
    }
    if let Err(e) = fold_sessions(s) {
        acts.push(format!("node spend not read: {e}"));
    }
    // what is wrong with the fleet as a whole is said to the owner, where they have set a place for it
    if s.cfg("notify") == "on" {
        match said(s, vault) {
            Ok(said) => acts.extend(said),
            Err(e) => acts.push(format!("notice not sent: {e}")),
        }
    }
    // The day's tidy, where it is turned on: a process of its own, which a round does not wait for. (That it was
    // started is on record before it is: one that cannot start is not tried again in every round.)
    match kfk_engine::tidy_due(s, now()) {
        Ok(true) => {
            s.event(None, "tidy", "started by diwan");
            match kfk_engine::launch(&["tidy".to_string(), "--yes".to_string()], "tidy", false) {
                Ok(tidy) => acts.push(format!("started the day's tidy (pid {}; its log is {}/log/tidy.log)", tidy.pid, s.kh)),
                Err(e) => acts.push(format!("the day's tidy was not started: {e}")),
            }
        }
        Ok(false) => {}
        Err(e) => acts.push(format!("whether a tidy is due could not be told: {e}")),
    }
    Ok(acts)
}

/// the troubles of the fleet as this round leaves it, said where they are due (`notify`)
fn said(s: &Store, vault: &dyn Vault) -> Result<Option<String>> {
    let seats: Vec<(Seat, &str)> = s.seats()?.into_iter().map(|seat| (node_state(s, &seat), seat)).map(|(st, seat)| (seat, st)).collect();
    let t = now();
    notify(s, vault, &curl_bin(), &troubles(&session_there(s), s.fleet_hold()?.is_some(), &seats, t), t)
}

/// A node that is at work where tmux shows no window of it is left as it is. That stands on its seat until the window
/// is seen again, or the node has ended and is started again; it is said once. What is left of a node whose window was
/// closed is ended in the round after the one that first saw it, and a later round starts the node again.
fn out_of_sight(s: &Store, seat: &Seat) -> Result<Vec<String>> {
    if seat.note == NOT_SEEN {
        let gone = end_left_over(seat).then(|| format!("{}: its window was closed, and its Claude Code (process {}) had not ended with it: ended", seat.seat, seat.pid.unwrap_or_default()));
        return Ok(gone.into_iter().collect());
    }
    s.seat_note(&seat.seat, NOT_SEEN)?;
    Ok(vec![format!("{}: left as it is", not_seen(std::slice::from_ref(seat)))])
}

fn recent(seat: &Seat, t: f64) -> Vec<f64> {
    seat.restarts.iter().copied().filter(|x| *x > t - 3600.0).collect()
}

/// a node whose claude or window is gone is started again, at most 3 times an hour, on the account that suits it
/// now (`place`); not while nothing can be started on the accounts that are on, which uses up none of the three, and
/// not in the moment in which a tmux that hung goes on: a window that it was told to open before is only coming up
fn revive(s: &Store, vault: &dyn Vault, seat: &Seat, st: &str) -> Result<Option<String>> {
    if just_back() {
        return Ok(None);
    }
    // (one that was to be stopped as idle: tmux gave no answer to that, and closed the window later)
    if let Some(act) = idle(s, seat)? {
        return Ok(Some(act));
    }
    let (t, mut hist) = (now(), recent(seat, now()));
    if t - seat.since.unwrap_or(0.0) < 20.0 || hist.len() >= 3 {
        return Ok(None);
    }
    let p = place(s, vault, &seat.seat, None)?;
    if p.barred.is_some() {
        return Ok(Some(format!("{} ({st}) not restarted: {}", seat.seat, p.why)));
    }
    // (accounts may have been asked for that, which takes a while: not one that was stopped or started meanwhile)
    if s.seat(&seat.seat)?.is_none_or(|x| x.state != "up" || x.pid != seat.pid) {
        return Ok(None);
    }
    answers(s)?;
    hist.push(t);
    // Its session is taken up again, unless it is one that has grown (`spent`) or the node keeps exiting with it: then
    // the node starts a new one, and picks its work up from the store.
    let new = if hist.len() >= 3 { Some("its node had exited three times within the hour".to_string()) } else { spent(s, seat) }.filter(|_| may_renew(seat));
    if let Some(why) = &new {
        s.seat_renewed(&seat.seat, why)?;
        s.event(None, "renew", &format!("{}: new session ({why})", seat.seat));
    }
    // (or its session was given up before, and tmux did not start the node with the new one)
    let new = new.or_else(|| seat.renew_why.clone().filter(|_| seat.sid.is_none()));
    start_node(s, &seat.seat, if new.is_none() && seat.sid.is_some() { Some("it had exited") } else { None })?;
    s.seat_restarts(&seat.seat, &hist)?; // (a start that tmux refused is none)
    Ok(Some(format!("restarted {} ({st}){}{}", seat.seat, new.map(|why| format!(", with a new session ({why})")).unwrap_or_default(), if p.moved() { format!("; {}", p.why) } else { String::new() })))
}

/// a live node: stop it when idle, note what its pane waits for, move it off an account at its limit
fn tend(s: &Store, vault: &dyn Vault, seat: &Seat) -> Result<Vec<String>> {
    if let Some(act) = idle(s, seat)? {
        return Ok(vec![act]);
    }
    let mut acts = vec![];
    match renewed(s, vault, seat)? {
        Some(Renewal::Done(act)) => return Ok(vec![act]),
        Some(Renewal::Kept(why)) => acts.push(why), // (the node goes on, and is looked after as any)
        None => {}
    }
    let pane = capture(s, &seat.seat)?;
    let wait = pane_wait(&pane);
    // (no more than three restarts an hour: one that has had them is not asked about either until the oldest of the
    // three is an hour old, and a limit that comes on its screen meanwhile is noted in words that say so)
    let (t, mut hist) = (now(), recent(seat, now()));
    let held = (hist.len() >= 3).then(|| {
        let mut h = hist.clone();
        h.sort_by(f64::total_cmp);
        h[h.len() - 3] + 3600.0
    });
    let note = note_for(wait, &seat.note, held);
    if note != seat.note {
        s.seat_note(&seat.seat, &note)?;
    }
    if held.is_some() {
        return Ok(acts);
    }
    // (what was asked about it is said, also when it stays)
    let run = running_slot(s, seat)?;
    let off = off_limit(s, vault, seat, wait == Some(Wait::Limit))?;
    acts.extend(off.said);
    // (after the question, and before the node leaves its account: only an account that said nothing is marked. The
    // question that follows a limit can stand on the screen without the notice, which names the time)
    if wait == Some(Wait::Limit) {
        acts.extend(mark_full(s, seat, run, &limit_notice(&pane).unwrap_or_default(), t)?);
    }
    let Some((why, p)) = off.moved else { return Ok(acts) };
    hist.push(t);
    if let Err(e) = start_node(s, &seat.seat, Some(&why)) {
        acts.push(format!("{}: {e}", seat.seat));
        return Ok(acts);
    }
    s.seat_restarts(&seat.seat, &hist)?;
    let msg = format!("{} | restarted, session kept ({why})", p.why);
    s.event(None, "rotate", &msg);
    acts.push(format!("rotated {msg}"));
    Ok(acts)
}

/// what became of a session that is due for a new one
enum Renewal {
    Done(String),
    Kept(String),
}

/// A node whose session is due for a new one gets it (`renew_now`): its window is started again without the session
/// it had, and the new one picks the work up from the store. Not while someone is typing in its window, unless the
/// session is one that has to go whoever is there; and not while nothing can be started on the accounts that are on:
/// that would end a node that works, and the new session could not begin.
fn renewed(s: &Store, vault: &dyn Vault, seat: &Seat) -> Result<Option<Renewal>> {
    // (the seat as it stands now, and not as it stood when the round began: the nodes before it may have taken a
    // while, accounts are asked for them, and a turn may have begun in this one since)
    let Some(seat) = s.seat(&seat.seat)? else { return Ok(None) };
    let Some((why, forced)) = renew_now(&seat, s.cfgi("node_compactions"), s.cfgi("node_fresh")) else { return Ok(None) };
    if !forced && typed_ago(s, &seat.seat)?.is_some_and(|ago| ago < ATTENDED_S) {
        return Ok(None);
    }
    if let Some(b) = barred_for(s, vault, &seat)? {
        return Ok(Some(Renewal::Kept(format!("{} keeps its session for now ({why}): a new one cannot start: {b}", seat.seat))));
    }
    answers(s)?;
    // (a session whose turn had ended is given up only while that still holds: a turn that begins in this very
    // moment keeps it, and it is replaced when that turn ends)
    if forced {
        s.seat_renewed(&seat.seat, &why)?;
    } else if !s.seat_renewed_from(&seat.seat, &why, kfk_store::stage::READY)? {
        return Ok(None);
    }
    let msg = format!("{}: new session ({why})", seat.seat);
    s.event(None, "renew", &msg);
    start_node(s, &seat.seat, None)?;
    Ok(Some(Renewal::Done(msg)))
}

/// an orchestrator with no open task for `orch_idle_s` is stopped
fn idle(s: &Store, seat: &Seat) -> Result<Option<String>> {
    if seat.role != "orch" {
        return Ok(None);
    }
    if s.busy(&seat.seat)? {
        if seat.idle_since.is_some() {
            s.seat_idle(&seat.seat, None)?;
        }
        return Ok(None);
    }
    let (t, max) = (now(), s.cfgi("orch_idle_s") as f64);
    let since = seat.idle_since.unwrap_or(t);
    if seat.idle_since.is_none() {
        s.seat_idle(&seat.seat, Some(t))?;
    }
    if t - since < max || t - seat.since.unwrap_or(t) < max {
        return Ok(None);
    }
    stop_node(s, &seat.seat, "idle")?;
    Ok(Some(format!("stopped {} (no open task for {}s)", seat.seat, (t - since) as i64)))
}
