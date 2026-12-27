//! the process inside a node's window
use crate::prelude::*;

/// how long a node whose exit could not be put on record waits before it tries again
const RETRY_S: u64 = 5;

/// The seat of a node that is about to start, the slot it starts on and that slot's token. A token that cannot be
/// read is not started without (that would be the saved login), and this process does not end over it either: the
/// window would go with it, and with the last window the tmux session. It says why once, in its window, and tries
/// again after each `pause`, until the node can be started.
pub fn slot_and_token(s: &Store, vault: &dyn Vault, name: &str, pause: &dyn Fn()) -> Result<(Seat, i64, Option<Token>)> {
    let mut told = false;
    loop {
        let seat = s.seat(name)?.ok_or_else(|| anyhow!("no seat {name}"))?;
        let got = ensure_slot(s, vault, &seat).and_then(|slot| match token_of(vault, slot) {
            Ok(None) if slot != LOGIN => Err(anyhow!("slot {slot} holds no token any more; {name} is not started")), // (taken away just now)
            Ok(tok) => Ok((slot, tok)),
            Err(e) => Err(anyhow!("the token store cannot be read ({e}); {name} is not started")),
        });
        match got {
            Ok((slot, tok)) => return Ok((seat, slot, tok)),
            Err(e) if !told => println!("[kfk] {e}. kfk tries again every {RETRY_S}s, and this window stays."),
            Err(_) => {}
        }
        told = true;
        pause();
    }
}

/// runs inside the node's tmux window: claude as a child on the seat's account, then a visible exit line
pub fn node_main(s: Store, vault: &dyn Vault, name: &str, resume: Option<&str>) -> Result<()> {
    let (mut seat, slot, tok) = slot_and_token(&s, vault, name, &|| std::thread::sleep(std::time::Duration::from_secs(RETRY_S)))?;
    // The last look before a session is taken up, with the model and the account the node starts on now: one that
    // does not fit there is given up, and the node starts a new one (`too_large`).
    if let Some(why) = resume.and(too_large(&s, &seat, slot)?) {
        s.seat_renewed(name, &why)?;
        s.event(None, "renew", &format!("{name}: new session ({why})"));
        seat = s.seat(name)?.ok_or_else(|| anyhow!("no seat {name}"))?;
    }
    let label = s.account(slot)?.map(|a| a.label).unwrap_or_default();
    let orchs = s.cfgi("max_orchestrators");
    let text = (if seat.role == "cos" { kfk_roles::COS } else { kfk_roles::ORCH }).replace("{seat}", name).replace("{max}", &orchs.to_string());
    std::fs::create_dir_all(format!("{}/nodes", s.kh))?;
    let exe = std::env::current_exe()?;
    let sf = format!("{}/nodes/{name}.settings.json", s.kh);
    std::fs::write(&sf, node_settings(&exe.to_string_lossy()).to_string())?;
    let mut args: Vec<String> = ["-n", name, "--model", &seat.model, "--effort", &seat.effort, "--append-system-prompt", &text, "--settings", &sf].iter().map(|x| x.to_string()).collect();
    args.extend(s.cfg("node_flags").split_whitespace().map(String::from));
    let sid = match (resume, &seat.sid) {
        (Some(why), Some(sid)) => {
            args.extend(["--resume".to_string(), sid.clone(), resume_prompt(why, name)]);
            sid.clone()
        }
        _ => {
            let sid = uuid::Uuid::new_v4().to_string();
            args.extend(["--session-id".to_string(), sid.clone()]);
            // a session that takes over from one before it is told so first, and where its work is (`renew`)
            args.extend(seat.renew_why.as_deref().map(pickup_prompt));
            sid
        }
    };
    let compact = s.cfg(&format!("{}_compact", if seat.role == "cos" { "cos" } else { "orch" }));
    let mut set = vec![("KFK_SEAT", name.to_string()), ("KFK_SLOT", slot.to_string()), ("KFK_MODEL", seat.model.clone()), ("KFK_ROLE", seat.role.clone()), ("KFK_ACCOUNT", label), ("KFK_HOME", s.kh.clone()), ("CLAUDE_CODE_AUTO_COMPACT_WINDOW", compact)];
    // an orchestrator starts with less than cos: what the settings say (`orch_start`)
    if seat.role != "cos" {
        set.extend(orch_start(&s));
    }
    let env = clean_env(tok.as_ref(), &set);
    let mut p = Command::new(claude_bin()).args(&args).env_clear().envs(env).spawn().map_err(|e| anyhow!("cannot start {}: {e}", claude_bin()))?;
    // (the session first: once the node is up, the slot it runs on is on record)
    s.session_open(&sid, name, &seat.role, slot, &seat.model, &seat.effort)?;
    s.seat_started(name, &sid, p.id() as i64)?;
    s.event(None, "node-start", &format!("{name} slot {slot} {}", if resume.is_some() { "resume" } else { "fresh" }));
    let kh = s.kh.clone();
    drop(s);
    let (rc, at) = (p.wait()?, stamp(now(), "%H:%M:%S"));
    // The store may be one that cannot be opened at this moment (a settings file that cannot be read stops every
    // kfk that opens it). This process does not end over that: the window would go with it, and with the last
    // window the tmux session, and diwan starts nothing in a session that is gone. It says so once, in its window,
    // and tries again until the exit is on record.
    let mut told = false;
    while let Err(e) = Store::open(&kh).and_then(|s| s.seat_exited(name, p.id() as i64)) {
        if !told {
            println!("\n[kfk] node {name} exited ({rc}) at {at}. That cannot be put on record yet: {e}. kfk tries again every {RETRY_S}s, and this window stays.");
        }
        told = true;
        std::thread::sleep(std::time::Duration::from_secs(RETRY_S));
    }
    println!("\n[kfk] node {name} exited ({rc}) at {at}. diwan restarts it; by hand: kfk up");
    std::thread::sleep(std::time::Duration::from_secs(86400 * 365));
    Ok(())
}
