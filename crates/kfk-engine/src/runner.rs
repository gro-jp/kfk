//! one task: attempts with escalation
use crate::prelude::*;

/// the runner of one task: attempts with escalation until its check passes or the attempts run out
pub fn run_task(s: &Store, tid: i64) -> Result<()> {
    let me = std::process::id() as i64;
    // The task was claimed in this runner's name before it was let through its gate (a runner started by an older
    // kfk finds its task claimed for nobody yet, and takes it). It is this runner's while it is running under this
    // runner's name; once it has been taken away (paused and its agent stopped, dropped, requeued, given to
    // another runner) there is nothing left to do here, and every write below is refused by the store.
    if !s.take_over(tid, me)? {
        return Ok(());
    }
    let last = |status: &str, result: &str| s.finish(tid, me, status, result).map(|_| ());
    let began = now(); // (of the task's attempts, this runner goes by those that end while it has the task)
    let mut dry: Option<f64> = None; // since when the task has had no account
    let mut unmade: Option<Instant> = None; // since when the task's worktree has been there and not finished
    let mut unread = false; // the task says that it waits for the settings file to be put right
    loop {
        let t = s.task(tid)?;
        let attempt_no = t.attempts + 1;
        if attempt_no > t.max_attempts.unwrap_or_else(|| s.cfgi("max_attempts")) && s.mine(tid, me)? {
            if !s.held(tid)? {
                return last("failed", &format!("check still failing after {} attempts", t.attempts));
            }
            s.waiting(tid, me, "waiting: to be resumed; it has no attempt left")?; // (nothing is decided on it before)
            std::thread::sleep(Duration::from_millis(1500));
            continue;
        }
        // A worktree that is not whole is not worked in. The git of an earlier attempt's runner may still be making
        // it (the task was stopped and resumed meanwhile, or that runner died): it is waited for, before a place
        // among the agents is asked for, and the task says what it waits for. One that stays so is given up on: the
        // task is set aside, and told what to do. Nothing is decided while the task is held or an earlier attempt
        // of it is at work (whatever state its worktree is in), and the time does not run; nor does it while the
        // machine sleeps. A task that was taken away is left. One that is given another worktree goes on in that.
        if let Some(NotWhole(why)) = worktree_unfinished(s, &t, unmade.is_some()) {
            if !s.mine(tid, me)? {
                return Ok(());
            }
            let busy = s.runs_of(tid)?.iter().any(|r| r.status == "running");
            let held = busy || s.held(tid)?;
            let since = *if held { unmade.insert(Instant::now()) } else { unmade.get_or_insert_with(Instant::now) };
            let over = !held && since.elapsed().as_secs_f64() >= s.cfgi("worktree_wait_s") as f64;
            // (looked at once more, now that nobody was seen at work on it: they may have left it whole since)
            if let Some(NotWhole(why)) = over.then(|| worktree_unfinished(s, &t, true)).flatten() {
                return last("blocked", &format!("kfk could not run it: {why}. {}", another(&t)));
            }
            if busy {
                let _ = recover(s);
            }
            s.waiting(tid, me, &if busy { BUSY.to_string() } else { format!("waiting: {why}") })?;
            std::thread::sleep(Duration::from_millis(1500));
            continue;
        }
        // (the wait is over: what the task was waiting for is not left on it)
        if unmade.take().is_some() {
            s.runs_again(tid, me)?;
        }
        // No attempt begins while the settings file cannot be read: the kfk that would be its process stops on the
        // file, as every kfk does that starts then, and the runner would begin one attempt after another over a file
        // that is broken for a moment (an editor that writes in place, a slip of the hand), each given its place and
        // ended as an error that is not counted (below). The runner waits for it to be put right instead, and the
        // task says what it waits for; then it goes on by itself. A task that was taken away meanwhile is left.
        if let Err(e) = kfk_store::settings::read(&s.kh) {
            if !s.mine(tid, me)? {
                return Ok(());
            }
            unread = true;
            s.waiting(tid, me, &format!("waiting: {e}"))?;
            std::thread::sleep(Duration::from_millis(1500));
            continue;
        }
        // (that wait is over too: also where no attempt begins yet, because the task is paused or no place is free)
        if std::mem::take(&mut unread) {
            s.runs_again(tid, me)?;
        }
        // (asked again after every wait below, with the task and its worktree looked at anew: a wait can be long)
        let (model, effort) = route::route(&s.cfg(&format!("ladder_{}", t.class)), attempt_no, &t.model, &t.effort);
        // An account that refused an attempt of this runner for a limit is left alone for a while, and then tried
        // again: a runner that waits is not kept from it for good. What the task met before this runner had it does
        // not count: a runner that is started by hand tries at once, as its owner means it to.
        let kept = kept_from(s, tid, began, &model)?;
        let rid = match s.begin_run(tid, me, attempt_no, &model, &effort, &kept.iter().map(|k| k.slot).collect::<Vec<_>>())? {
            Gate::Started { run, .. } => run,
            Gate::Full => {
                // (A place may be held by the attempt of a dead runner that nobody has ended yet. If the
                // recovery fails, this runner goes on waiting: it does not give up its task over that.)
                let _ = recover(s);
                std::thread::sleep(Duration::from_millis(1000));
                continue;
            }
            Gate::Held => {
                std::thread::sleep(Duration::from_millis(1500)); // paused: wait here to be resumed
                continue;
            }
            Gate::Busy => {
                // Another attempt is still at work in this worktree (the task was put back by hand while its
                // agent worked). If its runner is dead, that is found out here; if not, it is waited for, and
                // the task says what it waits for.
                let _ = recover(s);
                s.waiting(tid, me, BUSY)?;
                std::thread::sleep(Duration::from_millis(1500));
                continue;
            }
            Gate::Lost => return Ok(()), // taken away, before the first attempt or while this runner waited
            Gate::NoAccount => {
                let why = no_account(s, &model, &kept)?;
                if now() - *dry.get_or_insert_with(now) >= s.cfgi("capacity_wait_s") as f64 {
                    return last("blocked", &why);
                }
                s.waiting(tid, me, &format!("waiting: {why}"))?;
                std::thread::sleep(Duration::from_millis(2000));
                continue;
            }
        };
        // (the wait for an account is over, unless this attempt is refused for a limit as well: below)
        let waited = dry.take();
        let _ = s.runs_again(tid, me); // (a text that is tidied: the attempt goes on without it)
        // Where the attempt works is decided here, and its worktree made, before the attempt's process is there
        // (`place`): a stop reaches that process and all it has started; it does not reach this runner.
        //
        // The attempt is a process of its own (`kfk _attempt`). It gives its verdict itself, and what became of it
        // is read from the store when it has ended.
        let started = place(s, rid).and_then(|_| start_attempt(s, rid)).map(|mut p| p.wait());
        let run = s.run(rid)?;
        match (started, run.status.as_str()) {
            (Ok(_), "pass") => return Ok(()),
            (Ok(_), "fail") => {}
            // Refused for a limit: not counted, and this runner leaves the account alone for a while (above). An
            // attempt that was refused before it did anything has not ended the task's wait for an account: the
            // time waited goes on, so that `capacity_wait_s` bounds the whole of it. One that worked first has
            // ended it: hours of work between two limits are no time spent waiting.
            (Ok(_), "limit") => {
                s.unattempt(tid, me)?;
                if run.weighted() == 0 {
                    dry = waited;
                }
            }
            // It never had a process: there was no place for it to work, or kfk could not be started. It is not
            // counted. A worktree that turned out not to be whole is waited for, above; for anything else the task
            // is set aside, if it is not paused: then its place is decided again when it is resumed.
            (Err(e), "running") => {
                s.never_ran(rid, tid, me, &e.to_string())?;
                if e.is::<NotWhole>() {
                    unmade.get_or_insert_with(Instant::now);
                } else if !s.held(tid)? {
                    return last("blocked", &format!("kfk could not run it: {e}"));
                }
                std::thread::sleep(Duration::from_millis(1500));
            }
            // Ended from outside while it ran: its ticket was paused and its agent stopped, or this runner was
            // taken for dead. This runner has no word of its own on it. What the agent had spent is put on record
            // (once more, if the attempt's own process got to it before it was made to stop).
            (_, "paused" | "lost") => return account_late(s, &run),
            // Its process ended and never put itself on record: the kfk that was started for it could not begin (one
            // that starts while the settings file cannot be read stops there, with the reason: the file broke after
            // this runner looked at it, above, while the attempt was given its place, which on a first attempt is a
            // whole `git worktree add`). No agent was started, so nothing is left at work and nothing was spent. It
            // is not counted, like one that never had a process: the rung of the ladder it was on is the next
            // attempt's. While the file still cannot be read, the task is not set aside over it: the wait above has
            // it, says what is wrong, and goes on when the file is right (or leaves a task that was taken away).
            // Otherwise (the file is right again by now, or the process ended for another reason) the task is set
            // aside with what that process said.
            (Ok(_), "running") if run.pid.is_none() => {
                let why = said_before_it_began(s, rid);
                s.never_ran(rid, tid, me, &why)?;
                if kfk_store::settings::read(&s.kh).is_err() {
                    continue;
                }
                return last("blocked", &format!("kfk could not run it: {why}"));
            }
            // It could not do its work, or ended without a verdict (it was killed). What it may have left at work
            // is stopped: this runner started it a moment ago and vouches for it.
            _ => {
                stop_groups(&[kfk_store::Left { run: rid, pid: run.pid.unwrap_or(0), start: run.pid_start, runner: Some(me), runner_start: kfk_util::started(me), work: run.work }], ORPHAN_GRACE);
                let why = if run.status == "error" { run.note.clone() } else { format!("its process ended without a verdict; what it said is in {}/runs/{rid}/kfk.log", s.kh) };
                s.run_end(rid, "error", None, &why)?;
                last("blocked", &format!("kfk could not run it: {why}"))?;
                return account_late(s, &run);
            }
        }
    }
}

/// Why an attempt's process ended before it was the attempt, as that process said it: the last lines of its log
/// that are not blank (kfk's own word on why it stops is its last line; another program's may be several), no
/// more of them than a result can carry, and where the log is.
fn said_before_it_began(s: &Store, rid: i64) -> String {
    let log = format!("{}/runs/{rid}/kfk.log", s.kh);
    let all = String::from_utf8_lossy(&fs::read(&log).unwrap_or_default()).into_owned();
    let said = tail_lines(&all.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n"), 5, 600);
    match said.is_empty() {
        false => format!("its process ended before it started an agent, and said: {} (all it said is in {log})", said.strip_prefix("kfk: ").unwrap_or(&said)),
        true => format!("its process ended before it started an agent, and said nothing (its log is {log})"),
    }
}

/// How long an account is left alone after it refused a request for a limit and named no window, in seconds: by
/// every choice, where the refusal is on record as the `blocked` mark (an attempt's, or that of a question: see
/// `answer`); and by the runner of the task whose attempt was refused, whatever is on record.
pub const KEPT_OUT_S: f64 = 900.0;

/// An account that a runner leaves alone, because it refused an attempt of the runner's task for a limit.
#[derive(Debug, Clone, PartialEq)]
pub struct Kept {
    pub slot: i64,
    /// until when
    pub until: f64,
    /// what the refusal was, as the attempt's note has it: `usage limit`, `auth rejected`
    pub said: String,
}

/// The accounts that refused an attempt of the task for a limit since `began`, and that its runner still leaves
/// alone. Each until the refusal is over, as it is on record with its end: a window that binds `model` and stands
/// refused on the account (the one the server named; or the `blocked` mark, which stands for a refusal that named
/// none). Where nothing of the refusal is on record any more, or no end of it is known: for `KEPT_OUT_S` after the
/// attempt ended.
///
/// That is all the record says to a runner about the login Claude Code has saved, which no reading of kfk's keeps
/// work from (`kfk_usage::pick`): the server refused this task there, and said until when.
pub fn kept_from(s: &Store, tid: i64, began: f64, model: &str) -> Result<Vec<Kept>> {
    let mut kept = vec![];
    for (slot, ended, note) in s.limited_since(tid, began)? {
        let wins = s.account(slot)?.map(|a| a.wins).unwrap_or_default();
        // (a refusal that was over before the attempt ended is not the one the attempt met)
        let refused = wins.iter().filter(|(k, w)| kfk_usage::binds(k, model) && w.status.as_deref() == Some("rejected")).filter_map(|(_, w)| w.reset).filter(|end| *end >= ended);
        let end = refused.reduce(f64::max).unwrap_or(ended + KEPT_OUT_S);
        if end > now() {
            kept.push(Kept { slot, until: end, said: note.split(" on this account").next().unwrap_or_default().to_string() });
        }
    }
    Ok(kept)
}

/// Why a task was given no account, as the task says it. Every account that is on is at its limit for the model,
/// by what is on record. Or one would take the task, and its runner leaves it alone because it refused the task's
/// last attempt there (`kept_from`): then that account is named, and when it is tried again; the first to be
/// tried, of several. The saved login is such an account whenever no account is on. For a credential that was
/// refused it also names what mends it.
fn no_account(s: &Store, model: &str, kept: &[Kept]) -> Result<String> {
    let on: Vec<_> = s.pool()?.into_iter().filter(|a| !a.off).collect();
    let limit = s.cfgi("agent_max_util") as f64;
    let has_room = |slot: i64| match on.is_empty() {
        true => slot == LOGIN,
        false => on.iter().any(|a| a.slot == slot && kfk_usage::util(&a.wins, model, now()).0.is_none_or(|u| u < limit)),
    };
    Ok(match kept.iter().filter(|k| has_room(k.slot)).min_by(|a, b| a.until.total_cmp(&b.until)) {
        Some(k) => {
            let (who, mend) = if k.slot == LOGIN { ("the saved login".to_string(), "run claude, then /login".to_string()) } else { (format!("slot {}", k.slot), format!("kfk auth {}", k.slot)) };
            // (a credential that was refused is not mended by waiting: what mends it is named)
            let said = if k.said == "auth rejected" { format!("{}: {mend}", k.said) } else { k.said.clone() };
            format!("{who} refused its last attempt ({said}); earliest retry {}", until(Some(k.until)))
        }
        None => {
            let reset = on.iter().filter_map(|a| kfk_usage::util(&a.wins, model, now()).1).fold(None, |m: Option<f64>, r| Some(m.map_or(r, |m| m.min(r))));
            format!("no account has headroom for {model}; earliest reset {}", until(reset))
        }
    })
}

/// what a task waits for whose earlier attempt is still at work
const BUSY: &str = "waiting: an earlier attempt of this task is still running (kfk task pause --stop ends it)";
