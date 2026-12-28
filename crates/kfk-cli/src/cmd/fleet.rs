//! the fleet: cos, orchestrators on demand, diwan
use crate::cli::OrchCmd;
use crate::ctx::Ctx;
use super::start_dir::start_dir;
use anyhow::{anyhow, bail, Result};
use kfk_diwan as dw;
use std::os::unix::process::CommandExt;

/// when `kfk up` is worth running again
fn once(why: &dw::Barred) -> &'static str {
    match why {
        dw::Barred::Unread(_) => "the store can be read",
        dw::Barred::NoToken(_) => "one is signed in",
    }
}

pub fn up(c: &Ctx, dir: Option<String>, fresh: bool) -> Result<i32> {
    // While the fleet is held, a node that was told of the hold is stopped below and started again. A node that ran
    // this would so stop its own window, and this command with it, before the hold is lifted.
    if let (Some(seat), Some(_)) = (std::env::var("KFK_SEAT").ok().filter(|n| !n.is_empty()), c.s.fleet_hold()?) {
        bail!("the fleet is held (kfk down), and bringing it up again is the owner's to do, in a terminal of their own: run by {seat}, kfk up would stop the node that runs it. Nothing was changed.");
    }
    // A node that is at work where tmux shows no window of it is not started a second time. Where tmux shows nothing of
    // the fleet at all, it is another tmux than the one the fleet is on, or cannot be asked: there is nothing to do here.
    let was = dw::session_there(&c.s);
    if let dw::There::Unasked(why) = &was {
        bail!("{why}, so which nodes are up is not known. Nothing was changed: kfk up again once tmux ls answers");
    }
    let unseen = dw::unseen(&c.s)?;
    if !unseen.is_empty() {
        let said = dw::not_seen(&unseen);
        if was == dw::There::Gone {
            bail!("{said}. Nothing was changed");
        }
        println!("kfk: {said}. Not started a second time");
    }
    let dir = start_dir(c, dir)?;
    // Called in a directory that is gone, kfk goes to the one it starts in before it starts anything. What it
    // starts is started where kfk is, and a tmux server that is started in a directory that is not there puts
    // every window there, whatever directory the window is given (seen with tmux 3.7 on macOS).
    if std::env::current_dir().is_err() {
        std::env::set_current_dir(&dir).map_err(|e| anyhow!("{dir} could not be entered: {e}"))?;
    }
    // The default is written when it leads somewhere else than where this start is, and when it is no full path: a
    // path from here leads elsewhere when kfk is called from elsewhere, and nodes are started in the default as it
    // is written, where `~` is no directory. A full path that leads there, by a link or in another spelling, is
    // left as the owner wrote it.
    let real = |p: &str| std::fs::canonicalize(p).ok().map(|p| p.to_string_lossy().into_owned());
    let set = c.s.cfg("project_dir");
    if !set.starts_with('/') || real(&set).as_deref() != Some(dir.as_str()) {
        c.s.set_cfg("project_dir", &dir)?;
        println!("kfk: {dir} is the default directory from now on ({})", kfk_store::kept::file_of(&c.s.kh));
    }
    // A node that is up is not moved: it stays where it was started. Said of every node that stands somewhere else
    // than this start is in, whether the default was changed just now or by `kfk config` before; asked before
    // this command starts anything, because what it starts is started there.
    let stay: Vec<String> = c.s.seats()?.into_iter().filter(|s| dw::node_state(&c.s, s) == "up" && dw::pane_dir(&c.s, &s.seat).is_ok_and(|at| real(&at).as_deref() != Some(dir.as_str()))).map(|s| s.seat).collect();
    if !stay.is_empty() {
        let (is, it) = if stay.len() == 1 { ("is up and stays", "it was") } else { ("are up and stay", "they were") };
        println!("kfk: note - {} {is} in the directory {it} started in; a node starts in {dir} when it is next started{}", stay.join(", "), if stay.iter().any(|s| s == "cos") { " (cos: kfk down, then kfk up)" } else { "" });
    }
    c.s.put_seat("cos", "cos", &c.s.cfg("cos_model"), &c.s.cfg("cos_effort"))?;
    // A loop of kfk exec that is gone is started again where kfk knows what ended it. Where the fleet is gone as a
    // whole, that ended every loop, and not one alone: nothing took the fleet down and nothing of it is left (after
    // a logout), or a kfk down of before v0.0.22 took it down, which marked none of the loops it ended. Each is
    // marked now, as kfk down marks its own, before this command stops or starts anything.
    let gone = super::resume::fleet_is_gone(c)?;
    if c.s.fleet_hold()?.map_or(gone, |hold| !hold.marks) {
        kfk_engine::keep_loops(&c.s)?;
    }
    // A `kfk down` that was interrupted while it waited for a node leaves that node up, told in the middle of its
    // turn that the fleet is being taken down. It is started again with the others, so that it is told that the
    // fleet is up: nothing else would tell it. (Not while nothing can be started on the accounts that are on: it
    // would not come back, and the hold stays, so what it was told is still so.)
    let mut bar = dw::barred(c.v.as_ref(), &c.s.pool()?);
    if let Some(hold) = c.s.fleet_hold()?.filter(|_| bar.is_none()) {
        for seat in c.s.seats()?.into_iter().filter(|s| s.wound == Some(hold.since) && dw::node_state(&c.s, s) == "up") {
            dw::stop_node(&c.s, &seat.seat, "kfk up, after a kfk down that was interrupted")?;
            c.s.seat_state(&seat.seat, "down")?;
        }
    }
    // What is started: cos when its node is not up; every orchestrator whose node is gone though nothing stopped
    // it; and every orchestrator that `kfk down` stopped while it owned open work (state `down`). Each is put on
    // the account that suits it now, by what every account says when it is asked about its model (answers younger
    // than probe_fresh_s are taken as they are); cos is placed first.
    let wanted = |s: &kfk_store::Seat| s.role == "cos" || s.state == "up" || (s.state == "down" && c.s.busy(&s.seat).unwrap_or(false));
    let there = |s: &kfk_store::Seat| matches!(dw::node_state(&c.s, s), "up" | "unknown");
    let starting: Vec<kfk_store::Seat> = c.s.seats()?.into_iter().filter(|s| wanted(s) && !there(s)).collect();
    let asked = if starting.is_empty() { dw::Warmed::default() } else { dw::warm(&c.s, c.v.as_ref(), &starting.iter().map(|s| s.model.as_str()).collect::<Vec<_>>(), c.s.cfgi("probe_fresh_s") as f64)? };
    for line in asked.lines() {
        println!("kfk: {line}");
    }
    // (`bar` holds back the loops too, whose agents run on the same accounts: while the token store cannot be read (a
    // Keychain that is still locked after a restart) every agent would only wait for its token, and while no account
    // that is on holds one, every task would be set aside. Also where an API key could take them: agents that cost money
    // by use would be at work while no node can start that watches them.)
    // whether a node has its place, and can start
    let placed = |seat: &kfk_store::Seat| -> Result<Option<dw::Barred>> {
        let p = dw::place_asked(&c.s, c.v.as_ref(), &seat.seat, None, &asked)?;
        if let Some(b) = &p.barred {
            println!("kfk: {}. {} is not started without its token: kfk up again once {}", p.why, seat.seat, once(b));
        } else if p.note {
            println!("kfk: {}", p.why);
        }
        Ok(p.barred)
    };
    let mut go = vec![];
    for seat in &starting {
        match placed(seat)? {
            None => go.push(seat),
            why => bar = why,
        }
    }
    // A fleet that `kfk down` took down is held: lifted here. The loops on record whose process is gone are started
    // again where kfk knows what ended them (`kfk down`, a restart of the machine, or whatever took the whole fleet
    // with them), before the nodes: an orchestrator that runs `kfk exec` again then joins the loop that is there.
    //
    // Not while nothing can be started on the accounts that are on: the hold stays, and no loop is started, until a
    // `kfk up` finds that it can. Nothing starts an agent meanwhile.
    let (mut lifted, mut loops) = (None, vec![]);
    if let Some(why) = &bar {
        let stays = if c.s.fleet_hold()?.is_some() { "the fleet stays held, and no loop of kfk exec is started again" } else { "no loop of kfk exec is started again" };
        println!("kfk: {}", match why {
            dw::Barred::Unread(_) => format!("the token store cannot be read, so no agent is started: {stays}. kfk up again once it can be read (after a restart: unlock the Keychain, or log in at the machine itself)."),
            dw::Barred::NoToken(_) => format!("{why}, so no agent is started: {stays}. kfk up again once {} (with every account off, kfk off <slot>, all runs on the login Claude Code has).", once(why)),
        });
    } else {
        lifted = c.s.lift_hold()?;
        if let Some(hold) = &lifted {
            println!("kfk: the fleet was held since {} (kfk down); the hold is lifted", kfk_util::stamp(hold.since, "%m-%d %H:%M"));
        }
        loops = super::resume::loops(c, &[])?;
    }
    let start = |seat: &kfk_store::Seat| -> Result<()> {
        dw::answers(&c.s).map_err(|e| anyhow!("{} was not started: {e}", seat.seat))?;
        // A node takes its session up again while that is small. One that has grown is not taken up (`spent`), and
        // neither is the one of cos when a new one is asked for: the node starts a new session, which picks its
        // work up from the store (kfk brief).
        let new = if fresh && seat.role == "cos" { Some("asked for with kfk up --fresh".to_string()) } else { dw::spent(&c.s, seat) }.filter(|_| dw::may_renew(seat));
        if let Some(why) = &new {
            c.s.seat_renewed(&seat.seat, why)?;
            c.s.event(None, "renew", &format!("{}: new session ({why})", seat.seat));
            println!("kfk: {} starts with a new session ({why}); it picks its work up from kfk brief", seat.seat);
        }
        dw::start_node(&c.s, &seat.seat, (seat.sid.is_some() && new.is_none()).then_some(if seat.state == "down" { "kfk up, after kfk down" } else { "kfk up" }))
    };
    let begun: Vec<String> = go.iter().map(|seat| seat.seat.clone()).collect();
    // One that tmux refuses holds up no other. Where there is no fleet then (tmux gave no window at all, or there was
    // none and tmux stopped answering before the first), that is the end of it: diwan starts no node in a fleet that is
    // not there. Where tmux stopped answering later, nodes may well be up, and the loops are: diwan sees to the rest.
    let mut refused: Vec<(kfk_store::Seat, anyhow::Error)> = go.into_iter().filter_map(|seat| Some((seat.clone(), start(seat).err()?))).collect();
    let none = was == dw::There::Gone && refused.len() == begun.len();
    if !refused.is_empty() && (none || dw::session_there(&c.s) == dw::There::Gone) {
        return Err(refused.remove(0).1);
    }
    for (seat, e) in &refused {
        left_to_diwan(c, seat, e)?;
    }
    // A `kfk down` that still waited in another terminal went on until it saw the hold gone. Once it has ended,
    // what it took down after this command had looked is started here: a loop that it ended, and a node that it
    // stopped. Nothing else would start them, while both commands say that the fleet is up.
    if lifted.as_ref().is_some_and(super::resume::down_has_ended) {
        super::resume::loops(c, &loops)?;
        for seat in c.s.seats()?.into_iter().filter(|s| wanted(s)) {
            // A node that this command started is on record as up from then on: one that is `down` now was stopped
            // after. One that was up all along is looked at as it is. One that had no place was said above.
            let stopped = if begun.contains(&seat.seat) { seat.state == "down" } else { !starting.iter().any(|x| x.seat == seat.seat) && !there(&seat) };
            if stopped {
                println!("kfk: {} was stopped by the kfk down that was still at work: it is started again", seat.seat);
                if placed(&seat)?.is_none() {
                    if let Err(e) = start(&seat) {
                        left_to_diwan(c, &seat, &e)?;
                        refused.push((seat, e));
                    }
                }
            }
        }
    }
    println!("{}", dw::diwan_start(&c.s.kh)?);
    match kfk_web::web_start(&c.s.kh, &c.s.cfg("web_addr")) {
        Ok(m) => println!("{m}"),
        Err(e) => println!("web: {e}"),
    }
    let wait = first_screen(c);
    super::seats::ls(c)?;
    if let Some(w) = wait {
        println!("\ncos: {}", w.note());
    }
    println!("\nproject dir: {dir}\ndata: {}\ntalk to cos: kfk attach   (orchestrators appear as cos starts them)", c.s.kh);
    Ok(!(refused.is_empty() && unseen.is_empty()) as i32)
}

/// A node that tmux did not start for `kfk up`: it is to be up like the others, so diwan starts it in a later round.
fn left_to_diwan(c: &Ctx, seat: &kfk_store::Seat, e: &anyhow::Error) -> Result<()> {
    println!("kfk: {e}; diwan tries it again");
    // (not one that has a process on record: diwan sees by itself whether that is alive, or it has just started it)
    c.s.seat_starting(&seat.seat, None)
}

/// what cos shows once its first screen is drawn (up to 10 s): a dialog only the owner can answer, or nothing
fn first_screen(c: &Ctx) -> Option<dw::Wait> {
    for _ in 0..20 {
        std::thread::sleep(std::time::Duration::from_millis(500));
        let pane = dw::capture(&c.s, "cos").ok()?;
        let wait = dw::pane_wait(&pane);
        if wait.is_some() || pane.contains("ctx ") {
            return wait;
        }
    }
    None
}

pub fn attach(c: &Ctx) -> Result<i32> {
    dw::answers(&c.s).map_err(|e| anyhow!("{e}, so whether the fleet is up is not known: kfk attach again once tmux ls answers"))?;
    if !dw::session_up(&c.s) {
        bail!("the fleet is not up (kfk up)");
    }
    let sess = format!("={}", c.s.cfg("tmux_session"));
    // Inside tmux this terminal is a client of the server $TMUX names (its socket, before the first comma), and
    // it is switched to cos only when that is the server the fleet is on. A client of another server cannot be
    // switched by the fleet's, and tmux attaches no terminal that is in tmux already.
    let fleet = String::from_utf8_lossy(&dw::tmux(&["display-message", "-p", "-t", &format!("{sess}:=cos"), "#{socket_path}"]).stdout).trim().to_string();
    let verb = match std::env::var("TMUX") {
        Err(_) => "attach-session",
        Ok(t) if t.split(',').next() == Some(fleet.as_str()) => "switch-client",
        Ok(_) => bail!("this shell is inside another tmux server than the fleet's ({fleet}): run kfk attach in a terminal outside tmux, or detach first"),
    };
    // on the tmux server the fleet is on: the one KFK_TMUX_SOCKET names, as for every other tmux call of kfk
    let mut tmux = std::process::Command::new("tmux");
    if let Ok(socket) = std::env::var("KFK_TMUX_SOCKET") {
        tmux.args(["-L", &socket]);
    }
    let e = tmux.args([verb, "-t", &format!("{sess}:=cos")]).exec();
    bail!("cannot run tmux: {e}")
}

pub fn orch(c: &Ctx, cmd: OrchCmd) -> Result<i32> {
    match cmd {
        OrchCmd::Start { model, effort } => {
            dw::answers(&c.s).map_err(|e| anyhow!("{e}: no orchestrator was started"))?;
            if !dw::session_up(&c.s) {
                bail!("the fleet is not up (kfk up)");
            }
            println!("{}", dw::orch_start(&c.s, c.v.as_ref(), model.as_deref(), effort.as_deref())?);
        }
        OrchCmd::Stop { name } => {
            match c.s.seat(&name)? {
                Some(s) if s.role == "orch" => {}
                _ => bail!("{name:?} is not an orchestrator (kfk orch ls)"),
            }
            if c.s.busy(&name)? {
                bail!("{name} still owns open tasks (kfk task ls --owner {name} --open)");
            }
            dw::stop_node(&c.s, &name, "kfk orch stop")?;
            println!("{name} stopped");
        }
        OrchCmd::Ls => return super::seats::ls(c),
    }
    Ok(0)
}

pub fn diwan(c: &Ctx, action: &str) -> Result<i32> {
    match action {
        "start" => println!("{}", dw::diwan_start(&c.s.kh)?),
        "stop" => println!("{}", dw::diwan_stop(&c.s.kh)),
        "once" => {
            let acts = dw::round(&c.s, c.v.as_ref())?;
            println!("{}", if acts.is_empty() { "nothing to do".to_string() } else { acts.join("\n") });
        }
        "status" => {
            println!("diwan: {}", dw::diwan_pid(&c.s.kh).map(|p| format!("running, pid {p}")).unwrap_or_else(|| "not running".into()));
            for (ts, _, kind, data) in c.s.events(None, &["rotate", "renew", "compact", "requeued", "node-start", "node-stop", "swap", "settings", "config", "notice", "tidy"], 10)? {
                println!("  {} {kind} {data}", kfk_util::stamp(ts, "%m-%d %H:%M"));
            }
        }
        _ => bail!("diwan: start | stop | status | once"),
    }
    Ok(0)
}
