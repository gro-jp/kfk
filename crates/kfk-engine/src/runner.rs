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
    let mut bad: Vec<i64> = vec![];
    let mut dry: Option<f64> = None; // since when no account has had headroom
    let mut unmade: Option<f64> = None; // since when the task's worktree has been there and not finished
    loop {
        let t = s.task(tid)?;
        let attempt_no = t.attempts + 1;
        if attempt_no > t.max_attempts.unwrap_or_else(|| s.cfgi("max_attempts")) {
            return last("failed", &format!("check still failing after {} attempts", t.attempts));
        }
        // A worktree that git has not finished making is not worked in. The git of an earlier attempt's runner may
        // still be at it (the task was stopped and resumed meanwhile, or that runner died): it is waited for,
        // before a place among the agents is asked for, and the task says what it waits for. One that stays
        // unfinished was left half-made: the task is set aside, and only then told what to do about it (a command
        // that removes a worktree is not left standing on a task whose worktree git is busy with). While the task
        // is paused nothing is decided on it and its time does not run. A task that was taken away is left.
        if let Some((why, what_to_do)) = worktree_unfinished(s, &t) {
            if !s.mine(tid, me)? {
                return Ok(());
            }
            let held = s.held_by(tid)?.is_some();
            let since = *if held { unmade.insert(now()) } else { unmade.get_or_insert_with(now) };
            if !held && now() - since >= s.cfgi("worktree_wait_s") as f64 {
                return last("blocked", &format!("kfk could not run it: {why}. {what_to_do}"));
            }
            s.waiting(tid, me, &format!("waiting: {why}"))?;
            std::thread::sleep(Duration::from_millis(1500));
            continue;
        }
        // (the wait is over: what the task was waiting for is not left on it beside an agent at work)
        if unmade.take().is_some() {
            s.waiting(tid, me, "")?;
        }
        let (model, effort) = route::route(&s.cfg(&format!("ladder_{}", t.class)), attempt_no, &t.model, &t.effort);
        let (rid, slot) = loop {
            match s.begin_run(tid, me, attempt_no, &model, &effort, &bad)? {
                Gate::Started { run, slot } => {
                    dry = None;
                    break (run, slot);
                }
                Gate::Full => {
                    // (A place may be held by the attempt of a dead runner that nobody has ended yet. If the
                    // recovery fails, this runner goes on waiting: it does not give up its task over that.)
                    let _ = recover(s);
                    std::thread::sleep(Duration::from_millis(1000));
                }
                Gate::Held => std::thread::sleep(Duration::from_millis(1500)), // paused: wait here to be resumed
                Gate::Busy => {
                    // Another attempt is still at work in this worktree (the task was put back by hand while its
                    // agent worked). If its runner is dead, that is found out here; if not, it is waited for, and
                    // the task says what it waits for.
                    let _ = recover(s);
                    s.waiting(tid, me, "waiting: an earlier attempt of this task is still running (kfk task pause --stop ends it)")?;
                    std::thread::sleep(Duration::from_millis(1500));
                }
                Gate::Lost => return Ok(()), // taken away, before the first attempt or while this runner waited
                Gate::NoAccount => {
                    let reset = s.pool()?.iter().filter(|a| !a.off).filter_map(|a| kfk_usage::util(&a.wins, &model, now()).1).fold(None, |m: Option<f64>, r| Some(m.map_or(r, |m| m.min(r))));
                    let why = format!("no account has headroom for {model}; earliest reset {}", until(reset));
                    if now() - *dry.get_or_insert_with(now) >= s.cfgi("capacity_wait_s") as f64 {
                        return last("blocked", &why);
                    }
                    s.waiting(tid, me, &format!("waiting: {why}"))?;
                    std::thread::sleep(Duration::from_millis(2000));
                }
            }
        };
        s.runs_again(tid, me)?;
        // Where the attempt works is decided here, and its worktree made, before the attempt's process is there
        // (`place`): a stop reaches that process and all it has started; it does not reach this runner.
        //
        // The attempt is a process of its own (`kfk _attempt`). It gives its verdict itself, and what became of it
        // is read from the store when it has ended.
        let started = place(s, rid).and_then(|_| start_attempt(s, rid)).and_then(|mut p| Ok(p.wait()?));
        let run = s.run(rid)?;
        match (started, run.status.as_str()) {
            (Ok(_), "pass") => return Ok(()),
            (Ok(_), "fail") => {}
            (Ok(_), "limit") => {
                bad.push(slot);
                s.unattempt(tid, me)?;
            }
            // Ended from outside while it ran: its ticket was paused and its agent stopped, or this runner was
            // taken for dead. This runner has no word of its own on it. What the agent had spent is put on record
            // (once more, if the attempt's own process got to it before it was made to stop).
            (Ok(_), "paused" | "lost") => return account_late(s, &run),
            // It could not be started, could not do its work, or ended without a verdict (it was killed). What it
            // may have left at work is stopped: this runner started it a moment ago and vouches for it.
            (started, _) => {
                stop_groups(&[kfk_store::Left { run: rid, pid: run.pid.unwrap_or(0), start: run.pid_start, runner: Some(me), runner_start: kfk_util::started(me), work: run.work }], ORPHAN_GRACE);
                let why = started.err().map(|e| e.to_string()).or((run.status == "error").then(|| run.note.clone())).unwrap_or(format!("its process ended without a verdict; what it said is in {}/runs/{rid}/kfk.log", s.kh));
                s.run_end(rid, "error", None, &why)?;
                last("blocked", &format!("kfk could not run it: {why}"))?;
                return account_late(s, &run);
            }
        }
    }
}
