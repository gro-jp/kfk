//! one attempt: launch, account for it, judge it
use crate::prelude::*;

#[derive(Debug, PartialEq)]
pub enum Outcome {
    /// The check passed; with what to note on the attempt. The attempt is still open: the runner ends it and
    /// closes the task in one write.
    Pass(String),
    Fail,
    Limit,
    /// the attempt was ended from outside while it ran: its ticket was paused and its agent stopped
    Stopped,
}

/// One attempt: the agent in the task's worktree, then the check. Whatever the two started and left running (a
/// server, a watcher, a tool that outlived a killed agent) is stopped when the attempt is over, however it ended:
/// after the check, so that a check can use what its agent brought up, and before anyone can start the next
/// attempt in the same worktree.
pub fn attempt(s: &Store, vault: &dyn Vault, t: &Task, rid: i64, slot: i64, model: &str, effort: &str) -> Result<Outcome> {
    // (no mark: an attempt that a kfk before v0.0.8 began and this one carries on; nothing is looked for then)
    let marks: Vec<String> = s.run(rid)?.mark.into_iter().collect();
    let out = work(s, vault, t, rid, slot, model, effort, &marks);
    stop_found(&|| carriers(&marks), 5);
    out
}

#[allow(clippy::too_many_arguments)]
fn work(s: &Store, vault: &dyn Vault, t: &Task, rid: i64, slot: i64, model: &str, effort: &str, marks: &[String]) -> Result<Outcome> {
    let mark = marks.first().cloned().unwrap_or_default();
    let rdir = format!("{}/runs/{}", s.kh, rid);
    fs::create_dir_all(&rdir)?;
    let wd = workdir(s, t)?;
    fs::write(format!("{rdir}/prompt.md"), prompt(s, t, rid, &wd))?;
    s.run_place(rid, &rdir, &wd)?;
    let timeout = t.timeout_s.unwrap_or_else(|| s.cfgi("timeout_s")).max(1) as u64;
    let tok = vault.get(slot);
    let env = clean_env(tok.as_deref(), &[("KFK_TASK", t.env_id().to_string()), ("KFK_SLOT", slot.to_string()), (MARK, mark), ("CLAUDE_CODE_AUTO_COMPACT_WINDOW", s.cfg("agent_compact"))]);
    let out = File::create(format!("{rdir}/stream.jsonl"))?;
    let mut p = Command::new(claude_bin())
        .args(["-p", "--model", model, "--effort", effort, "--output-format", "stream-json", "--verbose"])
        .args(s.cfg("agent_flags").split_whitespace())
        .current_dir(&wd)
        .env_clear()
        .envs(env)
        .stdin(File::open(format!("{rdir}/prompt.md"))?)
        .stdout(out.try_clone()?)
        .stderr(out)
        .process_group(0)
        .spawn()
        .map_err(|e| anyhow!("cannot start {}: {e}", claude_bin()))?;
    if let Err(e) = s.run_pid(rid, p.id() as i64) {
        kill_group(&mut p, 5); // nothing names it for a pause or a recovery to find: it does not stay
        return Err(e);
    }
    // A pause that stops agents ends the attempt itself and stops the process it finds recorded. It may land
    // while the agent is still being set up, before its process is recorded: so look again now that it is.
    let ended = |s: &Store| s.run(rid).map(|r| r.status != "running").unwrap_or(false);
    if ended(s) {
        kill_group(&mut p, 5);
        return Ok(Outcome::Stopped);
    }
    let mut note = String::new();
    if wait_timeout(&mut p, timeout).is_none() {
        note = format!("killed at its {timeout}s limit; ");
        kill_group(&mut p, 10);
    }
    let o = stream::parse(&fs::read_to_string(format!("{rdir}/stream.jsonl")).unwrap_or_default());
    fs::write(format!("{rdir}/result.md"), &o.text)?;
    s.record_windows(slot, &o.wins, model)?;
    s.run_usage(rid, &o)?;
    // stopped by a pause: what it spent is on record; its cut-off output says nothing about the account, there is
    // no check to run and no verdict to give
    if ended(s) {
        return Ok(Outcome::Stopped);
    }
    if o.auth || (o.limited && (o.error || !o.result)) {
        if !o.wins.values().any(|w| w.status.as_deref() == Some("rejected")) {
            // nothing said which window is full: keep this account out of the choice for a while
            let w: Wins = [("blocked".to_string(), Win { util: Some(100.0), status: Some("rejected".into()), reset: Some(now() + if o.auth { 3600.0 } else { 900.0 }) })].into_iter().collect();
            s.record_windows(slot, &w, model)?;
        }
        s.run_end(rid, "limit", None, &format!("{} on this account; moved to another", if o.auth { "auth rejected" } else { "usage limit" }))?;
        return Ok(Outcome::Limit);
    }
    // while the check runs it is the process a pause stops; one that landed before the check was on record stops it here
    let rc = check_with(s, t, &wd, &format!("{rdir}/check.log"), marks.first().map(String::as_str), &|pid| s.run_pid(rid, pid).is_ok() && !ended(s))?;
    if ended(s) {
        return Ok(Outcome::Stopped);
    }
    // The check has given its verdict: what the attempt started and left running ends here, and the attempt says so.
    if !carriers(marks).is_empty() {
        stop_found(&|| carriers(marks), 5);
        note.push_str("stopped what it left running; ");
    }
    if rc == 0 {
        // the runner ends the attempt and closes the task in one write (`Store::pass`)
        return Ok(Outcome::Pass(format!("{note}check passed")));
    }
    s.run_end(rid, "fail", Some(rc), &format!("{note}check exit {rc}: kfk task show {}", t.label))?;
    Ok(Outcome::Fail)
}
