//! one attempt: a process of its own that launches the agent, accounts for it, has it judged and gives the verdict
use crate::prelude::*;
use kfk_util::dollars;
use std::os::unix::fs::FileExt;

/// The command that runs kfk as one attempt: this binary with `_attempt`; or what `KFK_ATTEMPT_CMD` names, its
/// words separated by the unit separator (the tests' way in: they have no `kfk` to start).
fn own() -> Result<Vec<String>> {
    let named = std::env::var("KFK_ATTEMPT_CMD").ok().filter(|c| !c.is_empty());
    Ok(named.map(|c| c.split('\x1f').map(str::to_string).collect()).unwrap_or(vec![std::env::current_exe()?.to_string_lossy().into_owned(), "_attempt".to_string()]))
}

/// Start an attempt as a process of its own: `kfk _attempt <run>`, which leads a process group of its own and
/// writes what it has to say for itself into `runs/<run>/kfk.log`. It is told the data home (`KFK_ATTEMPT_HOME`), so
/// that it opens the store its runner has open whatever else would be found, and finds everything else in that
/// store. The agent and the check are not given that variable: their environment is what it was.
///
/// This command line and the attempt's row in the store are all that pass between a runner and its attempts. A
/// runner starts the kfk that is installed when the attempt begins, which may be newer than the runner itself: so
/// neither is changed in a way that an older runner, or an older attempt's row, would not fit.
pub fn start_attempt(s: &Store, rid: i64) -> Result<Child> {
    let rdir = format!("{}/runs/{rid}", s.kh);
    fs::create_dir_all(&rdir)?;
    let log = fs::OpenOptions::new().create(true).append(true).open(format!("{rdir}/kfk.log"))?;
    let cmd = own()?;
    let mut c = Command::new(&cmd[0]);
    c.args(&cmd[1..]).arg(rid.to_string()).env("KFK_ATTEMPT_HOME", &s.kh).stdin(Stdio::null()).stdout(log.try_clone()?).stderr(log).process_group(0);
    c.spawn().map_err(|e| anyhow!("cannot start {} for the attempt: {e}", cmd[0]))
}

/// What `kfk _attempt <run>` is: the one process of an attempt, from before its agent starts until its verdict is
/// on record. Its exit status says only whether it could do its work; what became of the attempt is in the store.
///
/// - It puts itself on record as the attempt's process, with when it started. Only the first to do so for a run is
///   the attempt; another leaves at once, having touched nothing.
/// - The agent and the check run in its process group, so whoever stops the attempt reaches all of it by that
///   group, and by who started whom while this process is there.
/// - Asked to stop (TERM), it does not end at once: it waits for its agent or check to go, gives no verdict, and
///   leaves (see `hold`).
pub fn guard(s: &Store, vault: &dyn Vault, rid: i64) -> i32 {
    heed();
    match s.admit(rid, std::process::id() as i64) {
        Ok(true) => {}
        Ok(false) => return 0,
        Err(e) => {
            eprintln!("kfk: attempt {rid} could not put itself on record: {e}");
            return 1;
        }
    }
    match attempt(s, vault, rid) {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("kfk: {e}");
            let _ = s.run_end(rid, "error", None, &e.to_string());
            1
        }
    }
}

/// What a check exits with to say "not yet": the work is done, and what it waits for outside has not settled.
pub const NOT_YET: i64 = 75;
/// What a check exits with to say that what it needs is not there (git, on a Mac whose Xcode licence is not accepted).
pub const UNUSABLE: i64 = kfk_store::SET_ASIDE;

/// How the note of an attempt begins that started no agent, as the token of its account could not be read (a Keychain
/// that is locked). Its runner waits for the token store then, and the attempt is not counted.
pub(crate) const UNREAD: &str = "the token store cannot be read";
/// What is said of an account of the pool for which no token is kept, where a refused sign-in has Claude Code's words.
pub(crate) const NO_TOKEN: &str = "it holds no token";
/// What is said of an account whose entry holds an API key. In words of its own: a runner of an earlier kfk looks
/// whether an account that "holds no token" holds something by now, takes the key for a token, and would begin one
/// attempt after another there. Of these words it knows nothing, and leaves the account alone for a while.
pub(crate) const A_KEY: &str = "it holds an API key, not a token";

/// How the note of an attempt begins whose account's credential was refused, before Claude Code's own words for it
const REJECTED: &str = "auth rejected on this account";

/// The note of an attempt whose account's credential was refused, with what is known of it (`Parsed::refusal`; it may
/// be nothing), which names what to do: `auth rejected on this account (Not logged in · Please run /login); moved to
/// another`.
fn rejected(said: &str) -> String {
    let said: String = said.chars().take(160).collect();
    format!("{REJECTED}{}; moved to another", if said.is_empty() { said } else { format!(" ({said})") })
}

/// Whether an attempt's note is one of `rejected`, and what it says of the refusal.
pub(crate) fn was_rejected(note: &str) -> Option<&str> {
    let rest = note.strip_prefix(REJECTED)?;
    Some(rest.strip_prefix(" (").and_then(|r| r.strip_suffix("); moved to another")).unwrap_or_default())
}

/// One attempt, in the process that is the attempt (`guard`): the agent in the task's worktree, then the check, then
/// the verdict. The agent and the check carry the attempt's mark in their environment (`MARK`), and with them what
/// they start. However it ends, it is in the store when this returns: passed (and then its task is done, in the
/// same write), failed, set aside for its account's limit, or nothing, when the attempt was ended from outside (its
/// ticket was paused with stop) or this process was asked to stop.
pub fn attempt(s: &Store, vault: &dyn Vault, rid: i64) -> Result<()> {
    let run = s.run(rid)?;
    let (t, slot, mark) = (s.task(run.task)?, run.slot, run.mark.clone().unwrap_or_default());
    // Where it works was decided by whoever started it, and is on record (`place`). This process makes no
    // worktree: it is what a stop reaches.
    let (rdir, wd) = (format!("{}/runs/{}", s.kh, rid), run.wd.clone());
    if !std::path::Path::new(&wd).is_dir() {
        return Err(anyhow!("the place it was given to work in is not there: {}", if wd.is_empty() { "none was given" } else { wd.as_str() }));
    }
    fs::create_dir_all(&rdir)?;
    fs::write(format!("{rdir}/prompt.md"), prompt(s, &t, rid, &wd))?;
    let timeout = t.timeout_s.unwrap_or_else(|| s.goes_by("timeout_s")).max(1) as u64; // (a task's own limit too is no less than a second)
    // (what the settings give it: its flags, and with what its session starts)
    let (mut flags, set) = agent_start(s);
    let on_key = match s.account(slot)?.filter(|a| a.is_key()).map(|a| on_key(s, vault, &run, &a, &flags)).transpose()? {
        Some(Err(note)) => return s.run_end(rid, "limit", None, &note),
        found => found.and_then(Result::ok),
    };
    // No agent of an account of the pool is started without its token: it would run on the login Claude Code has,
    // outside the choice of accounts. An account that holds none is left for another, as after a refused sign-in,
    // which its owner mends as well. (With no mark on it: a node that runs there has the token it was started with.)
    let tok = match &on_key {
        _ if slot == LOGIN => None,
        Some(_) => None, // (nor without its key: `on_key` has seen that there is one)
        None => match vault.read(slot).map(|entry| entry.map(|secret| Token::of(&secret))) {
            Ok(None) => return s.run_end(rid, "limit", None, &rejected(NO_TOKEN)),
            Ok(Some(None)) => return s.run_end(rid, "limit", None, &rejected(A_KEY)),
            Ok(Some(tok)) => tok,
            Err(e) => return Err(anyhow!("{UNREAD} ({e})")),
        },
    };
    let mut extra = vec![("KFK_TASK", t.env_id().to_string()), ("KFK_SLOT", slot.to_string()), (MARK, mark.clone())];
    extra.extend(set);
    let mut env = clean_env(tok.as_ref(), &extra);
    if let Some(k) = &on_key {
        flags.extend(k.flags());
        env = for_a_key(env, Some(&k.to));
    }
    let out = File::create(format!("{rdir}/stream.jsonl"))?;
    // ended from outside (a pause that stops), or asked to stop: nothing more is started, and no verdict is given
    if over(s, rid) {
        return Ok(());
    }
    let mut p = Command::new(claude_bin())
        .args(["-p", "--model", &run.model, "--effort", &run.effort, "--output-format", "stream-json", "--verbose"])
        .args(&flags)
        .current_dir(&wd)
        .env_clear()
        .envs(env)
        .stdin(File::open(format!("{rdir}/prompt.md"))?)
        .stdout(out.try_clone()?)
        .stderr(out)
        .spawn()
        .map_err(|e| anyhow!("cannot start {}: {e}", claude_bin()))?;
    // (what the attempt has at work is put on record beside the attempt's own process: by it the agent is still
    // known for sure if this process is killed. The attempt goes on without it if it cannot be written.)
    let _ = s.run_work(rid, p.id() as i64);
    // Ended or asked to stop in the moment before the agent was there: the request did not reach the agent, so it
    // is asked here, and given five seconds.
    if over(s, rid) {
        kill_group(&mut p, 5);
    }
    let mut note = String::new();
    match wait_heeding(&mut p, timeout) {
        Waited::Ended(_) => {}
        Waited::Asked => hold(&mut p),
        Waited::Late => {
            note = format!("killed at its {timeout}s limit; ");
            kill_group(&mut p, 10);
        }
    }
    let o = account(s, &run)?;
    // stopped: what it spent is on record; its cut-off output says nothing about the account, there is no check to
    // run and no verdict to give
    if over(s, rid) {
        return Ok(());
    }
    if let Some(k) = &on_key {
        let ended = k.ended(s, &run, &o)?;
        s.settle(slot, t.id)?; // (after that: what the API said against the key is the better reason to turn it off)
        if let Some(note) = ended {
            return s.run_end(rid, "limit", None, &note);
        }
    }
    if let Some(k) = on_key.as_ref().filter(|_| o.over_budget) {
        note.push_str(&format!("Claude Code ended it at {}, its limit on an API key (key_run_usd); ", dollars(k.allowed.usd)));
    }
    // (what follows reads words as well, for the token of a subscription and its windows)
    let refused = on_key.is_none() && o.refused(tok.is_some());
    if refused || (on_key.is_none() && o.limited && (o.error || !o.result)) {
        if !o.wins.values().any(|w| w.status.as_deref() == Some("rejected")) {
            // nothing said which window is full: keep this account out of the choice for a while
            let w: Wins = [("blocked".to_string(), Win { util: Some(100.0), status: Some("rejected".into()), reset: Some(now() + if refused { SIGN_IN_OUT_S } else { KEPT_OUT_S }) })].into_iter().collect();
            s.record_windows(slot, &w, &run.model)?;
        }
        return s.run_end(rid, "limit", None, &if refused { rejected(&o.refusal()) } else { "usage limit on this account; moved to another".to_string() });
    }
    if o.auth && on_key.is_none() {
        // A refusal that is not the token's (`Parsed::refused`): the session did not read the token, or had a key
        // of its own. That says nothing of the account, which is not marked: the attempt is judged as any other,
        // and its note says what happened.
        note.push_str(&format!("{}; ", o.not_the_token()));
    }
    let (log, runner) = (format!("{rdir}/check.log"), run.runner.unwrap_or_default());
    let mut rc = check_with(s, &t, &wd, &log, Some((rid, &mark)))?;
    // "Not yet": the agent's work is done, and what the check waits for outside (a build or a service elsewhere) has
    // not settled. The check alone is run again, now and then, without an agent and without holding an agent's
    // place, until it says yes or no or its time is up. Not for a task that was stopped or taken away meanwhile.
    let (gone, waited) = (|| over(s, rid) || !s.mine(t.id, runner).unwrap_or(true), rc == NOT_YET);
    if waited && !gone() {
        s.run_pending(rid)?;
        let end = Instant::now() + Duration::from_secs(s.goes_by("check_wait_s") as u64);
        while rc == NOT_YET && Instant::now() < end {
            let every = s.goes_by("check_retry_s");
            let _ = s.waiting(t.id, runner, &format!("waiting: its check says not yet (exit {NOT_YET}); kfk runs it again every {every}s"));
            if nap(every as u64, &gone) {
                break;
            }
            // (the check as it is now: someone may have mended it meanwhile)
            rc = check_with(s, &s.task(t.id)?, &wd, &log, Some((rid, &mark)))?;
        }
    }
    if over(s, rid) {
        return Ok(());
    }
    if waited && !s.mine(t.id, runner)? {
        // (taken away while its check waited: nobody's word is wanted on it, and its runner leaves it so)
        return s.run_end(rid, "lost", Some(rc), "its task was taken away while its check waited");
    }
    if rc == NOT_YET || rc == UNUSABLE {
        let why = match rc == NOT_YET {
            true => format!("kfk could not finish it: its check still said not yet (exit {NOT_YET}) after {}s. The agent's work is done: see what the check waits for (kfk task show {1}); once it has settled, kfk run {1} goes on, on the same rung", s.goes_by("check_wait_s"), t.label),
            // (a review says so that it asks for changes: that is its verdict, and nothing is missing)
            false if t.reviews.is_some() => format!("{} (exit {UNUSABLE}): {}", kfk_store::CHANGES_ASKED, tail_lines(&fs::read_to_string(&log).unwrap_or_default(), 3, 400)),
            // (for whoever owns it to mend or to ask about: a check does not call for the owner by itself)
            false => format!("set aside: {} (exit {UNUSABLE}): {}", kfk_store::CHECK_UNUSABLE, tail_lines(&fs::read_to_string(&log).unwrap_or_default(), 3, 400)),
        };
        s.set_aside(rid, t.id, runner, rc, &format!("{note}check exit {rc}: set aside"), &why)?;
    } else if rc == 0 {
        // the attempt has passed and its task is done: one write, so that a process that dies here leaves both or neither
        s.pass(rid, t.id, runner, &format!("{note}check passed"), &format!("{}check passed on attempt {} ({}/{}, slot {})", work_is_on(s, &t, &wd), run.attempt, run.model, run.effort, match slot { LOGIN => "login".into(), _ if run.on_key() => format!("{slot} (API key)"), _ => slot.to_string() }))?;
    } else {
        s.failed(rid, t.id, runner, rc, &format!("{note}check exit {rc}: kfk task show {}", t.label))?;
    }
    note_left(s, rid);
    Ok(())
}

/// Where an attempt is to work: the task's worktree, made now if it is not there, or its plain directory; and the
/// attempt's own directory under `runs/`. Decided once, from the task as it is at this moment, by whoever starts
/// the attempt, before the attempt has a process, and put on record with the attempt. The attempt's process takes
/// what is on record.
///
/// So a worktree is never made by a process that a stop reaches: a `git worktree add` that is stopped half-way
/// leaves half a worktree, which no later attempt could work in.
pub fn place(s: &Store, rid: i64) -> Result<String> {
    let t = s.task(s.run(rid)?.task)?;
    let wd = workdir_while(s, &t, &|| s.run(rid).map(|r| r.status == "running").unwrap_or(true))?;
    s.run_place(rid, &format!("{}/runs/{rid}", s.kh), &wd)?;
    Ok(wd)
}

/// An attempt is over before its verdict: it was ended from outside (its ticket was paused with stop, its runner was
/// taken for dead), or the process that is the attempt was asked to stop.
pub fn over(s: &Store, rid: i64) -> bool {
    asked() || s.run(rid).map(|r| r.status != "running").unwrap_or(false)
}

/// What an attempt's agent spent and said, read from what it printed: put on record with the attempt, and its last
/// words into `result.md`. The attempt's own process does this when the agent has gone.
pub fn account(s: &Store, run: &kfk_store::Run) -> Result<Parsed> {
    let rdir = format!("{}/runs/{}", s.kh, run.id);
    // (as bytes: one that is no text, from whatever else wrote there, does not make all of it unread)
    let mut said = fs::read(format!("{rdir}/stream.jsonl")).unwrap_or_default();
    if run.on_key() {
        cover(&format!("{rdir}/stream.jsonl"), &mut said)?;
    }
    let mut o = stream::parse(&String::from_utf8_lossy(&said));
    if run.on_key() && o.cost > 0.0 {
        o.cost += kfk_store::priced(o.tail.0, o.tail.1); // (cut short after a result: the cost covers no more than that)
    }
    fs::write(format!("{rdir}/result.md"), &o.text)?;
    // (an API key has no usage windows: what a stream says of any is not the account's)
    if !run.on_key() {
        s.record_windows(run.slot, &o.wins, &run.model)?;
    }
    s.run_usage(run.id, &o)?;
    Ok(o)
}

/// Covers every API key in what an attempt on one printed (`said`, as read from `file`), there and in the file: the
/// address that it was sent to may repeat it in its answer. Each is written over where it stands, so that the file stays
/// as long as it was: the archive of the logs reads it by its length, and something that the agent left behind may still
/// write to it.
fn cover(file: &str, said: &mut [u8]) -> Result<()> {
    for key in kfk_token::keys_in(said) {
        said[key.clone()].fill(b'*');
        File::options().write(true).open(file)?.write_all_at(&said[key.clone()], key.start as u64)?;
    }
    Ok(())
}

/// The same, by an attempt's runner once the attempt's process is gone, for an attempt that got no verdict: it was
/// stopped from outside, and whoever stopped it may have had to make its own process stop with the agent; or that
/// process was killed. (Once more, if that process got to it first.) Nothing is done where no agent said anything.
pub fn account_late(s: &Store, run: &kfk_store::Run) -> Result<()> {
    if fs::metadata(format!("{}/runs/{}/stream.jsonl", s.kh, run.id)).map(|m| m.len() > 0).unwrap_or(false) {
        account(s, run)?;
        if run.on_key() {
            s.settle(run.slot, run.task)?;
        }
    }
    Ok(())
}

/// After an attempt's verdict is on record: what the attempt left running is said on the attempt, if anything of
/// it can be found (see `left_note`). Nothing is stopped, and the verdict stands whether or not this can be said.
pub fn note_left(s: &Store, rid: i64) {
    let Ok(Some(mark)) = s.run(rid).map(|r| r.mark) else { return };
    if let Some(note) = left_note(kfk_util::carrying(MARK), &mark) {
        let _ = s.run_noted(rid, &note);
    }
}
