//! starting and stopping nodes
use crate::prelude::*;

pub fn start_node(s: &Store, seat: &str, resume: Option<&str>) -> Result<()> {
    let (sess, exe) = (s.cfg("tmux_session"), std::env::current_exe()?);
    let mut dir = s.cfg("project_dir");
    if dir.is_empty() {
        dir = std::env::current_dir()?.to_string_lossy().into_owned();
    }
    let q = |x: &str| format!("'{}'", x.replace('\'', "'\\''"));
    let mut cmd = format!("{} _node {}", q(&exe.to_string_lossy()), seat);
    if let Some(why) = resume {
        cmd += &format!(" --resume {}", q(why));
    }
    let mut env: Vec<String> = vec![];
    for k in ["PATH", "HOME", "LANG", "KFK_HOME", "KFK_CLAUDE", "KFK_TOKEN_FILE", "KFK_TMUX_SOCKET", "LLVM_PROFILE_FILE"] {
        if let Ok(v) = std::env::var(k) {
            env.extend(["-e".to_string(), format!("{k}={v}")]);
        }
    }
    let envr: Vec<&str> = env.iter().map(|x| x.as_str()).collect();
    let target = format!("={sess}:={seat}");
    let o = if !session_up(s) {
        tmux(&[&["new-session", "-d", "-s", &sess, "-n", seat, "-c", &dir, "-x", "220", "-y", "50"], &envr[..], &[&cmd]].concat())
    } else if window_up(s, seat) {
        tmux(&[&["respawn-window", "-k", "-t", &target, "-c", &dir], &envr[..], &[&cmd]].concat())
    } else {
        tmux(&[&["new-window", "-d", "-t", &format!("={sess}:"), "-n", seat, "-c", &dir], &envr[..], &[&cmd]].concat())
    };
    if !o.status.success() {
        bail!("tmux could not start {seat}: {}", String::from_utf8_lossy(&o.stderr).trim());
    }
    s.seat_starting(seat)?;
    Ok(())
}

pub fn stop_node(s: &Store, seat: &str, why: &str) -> Result<()> {
    if window_up(s, seat) {
        tmux(&["kill-window", "-t", &format!("={}:={}", s.cfg("tmux_session"), seat)]);
    }
    s.seat_state(seat, "stopped")?;
    s.event(None, "node-stop", &format!("{seat}: {why}"));
    Ok(())
}

/// Start an orchestrator on demand (cos calls this through `kfk orch start`); returns its name. The accounts are
/// asked first, which takes seconds; the name is chosen after that, so that it is marked up a moment after it was
/// chosen, and two that start at once do not get the same one.
pub fn orch_start(s: &Store, vault: &dyn Vault, model: Option<&str>, effort: Option<&str>) -> Result<String> {
    let max = s.cfgi("max_orchestrators");
    let full = || anyhow!("all {max} orchestrators are up; route the milestone to one of them (kfk status)");
    s.free_orch(max)?.ok_or_else(full)?;
    let (dm, de) = (s.cfg("orch_model"), s.cfg("orch_effort"));
    let (model, effort) = (model.unwrap_or(&dm), effort.unwrap_or(&de));
    let asked = warm(s, vault, &[model], s.cfgi("probe_fresh_s") as f64)?;
    let name = s.free_orch(max)?.ok_or_else(full)?;
    s.put_seat(&name, "orch", model, effort)?;
    // The name may be one that still owns open work (its node was stopped with it): the new session is told to pick
    // that up. Otherwise what the node that had the name left for a next session is not for this one.
    if s.busy(&name)? {
        s.seat_renewed(&name, "its node was started again with kfk orch start")?;
    } else {
        s.seat_forget(&name)?;
    }
    s.seat_fresh(&name)?; // a fresh context, and a fresh choice of account
    let p = place_asked(s, vault, &name, None, &asked)?;
    if let Some(e) = p.unreadable {
        bail!("the token store cannot be read ({e}); {name} is not started without its token");
    }
    start_node(s, &name, None)?;
    Ok(name)
}
