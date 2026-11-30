//! one task: attempts with escalation
use crate::prelude::*;

/// the runner of one task: attempts with escalation until its check passes or the attempts run out
pub fn run_task(s: &Store, vault: &dyn Vault, tid: i64) -> Result<()> {
    run_task_with(&carriers, s, vault, tid)
}

/// the same, with the way to find what carries an attempt's mark (see `carriers`) given by the caller
pub fn run_task_with(find: &Find<'_>, s: &Store, vault: &dyn Vault, tid: i64) -> Result<()> {
    let me = std::process::id() as i64;
    // The task was claimed in this runner's name before it was let through its gate (a runner started by an older
    // kfk finds its task claimed for nobody yet, and takes it). It is this runner's while it is running under this
    // runner's name; once it has been taken away (paused and its agent stopped, dropped, requeued, given to
    // another runner) there is nothing left to do here, and every write below is refused by the store.
    if !s.take_over(tid, me)? {
        return Ok(());
    }
    let last = |status: &str, result: &str| s.finish(tid, me, status, result).map(|_| ());
    // What an earlier attempt started may still be running in this task's worktree (its runner was killed before
    // it could clear up). It is found by the attempts' marks, told to stop and made to; if anything is still there
    // after that, nothing new is started beside it.
    let stuck = left_behind(find, s, tid)?;
    if !stuck.is_empty() {
        let pids = stuck.iter().map(|p| p.to_string()).collect::<Vec<_>>().join(", ");
        return last("blocked", &format!("kfk: what an earlier attempt started is still running and could not be stopped (process {pids}); end it, then kfk task reopen {}", s.task(tid)?.label));
    }
    let mut bad: Vec<i64> = vec![];
    let mut dry: Option<f64> = None; // since when no account has had headroom
    loop {
        let t = s.task(tid)?;
        let attempt_no = t.attempts + 1;
        if attempt_no > t.max_attempts.unwrap_or_else(|| s.cfgi("max_attempts")) {
            return last("failed", &format!("check still failing after {} attempts", t.attempts));
        }
        let (model, effort) = route::route(&s.cfg(&format!("ladder_{}", t.class)), attempt_no, &t.model, &t.effort);
        let (rid, slot) = loop {
            match s.begin_run(tid, me, attempt_no, &model, &effort, &bad)? {
                Gate::Started { run, slot } => {
                    dry = None;
                    break (run, slot);
                }
                Gate::Full => std::thread::sleep(Duration::from_millis(1000)),
                Gate::Held => std::thread::sleep(Duration::from_millis(1500)), // paused: wait here to be resumed
                Gate::Busy => {
                    // another attempt is still at work in this worktree; if its runner is dead, that is found out here
                    recover(s)?;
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
        match attempt(s, vault, &t, rid, slot, &model, &effort) {
            Err(e) => {
                s.run_end(rid, "error", None, &e.to_string())?;
                return last("blocked", &format!("kfk could not run it: {e}"));
            }
            Ok(Outcome::Limit) => {
                bad.push(slot);
                s.unattempt(tid, me)?;
            }
            Ok(Outcome::Pass(note)) => {
                let br = if std::path::Path::new(&format!("{}/wt/{}", s.kh, t.slug())).is_dir() { format!("branch kfk/{}, ", t.slug()) } else { String::new() };
                // the attempt passed and the task is done: one write, so that a runner that dies here leaves either both or neither
                s.pass(rid, tid, me, &note, &format!("{br}check passed on attempt {attempt_no} ({model}/{effort}, slot {})", if slot == LOGIN { "login".into() } else { slot.to_string() }))?;
                return Ok(());
            }
            Ok(Outcome::Fail) => {}
            Ok(Outcome::Stopped) => return Ok(()),
        }
    }
}
