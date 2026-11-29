//! pausing and resuming a ticket: the same calls for the command line and for the web view
use crate::prelude::*;

/// one line per agent at work at or under a ticket: `T-3.1 run 55 | sonnet/medium | 4m12s`
pub fn at_work(s: &Store, id: i64) -> Result<Vec<String>> {
    Ok(s.at_work(id)?.iter().map(|(t, run)| match run {
        Some(r) => { let d = (now() - r.started).max(0.0) as i64; format!("{} run {} | {}/{} | {}m{:02}s", t.label, r.id, r.model, r.effort, d / 60, d % 60) }
        None => format!("{} about to start", t.label),
    }).collect())
}

/// ask a process group to stop; after `grace` seconds, make it
fn stop_group(pid: i64, grace: u64) {
    unsafe { libc::killpg(pid as i32, libc::SIGTERM) };
    let end = Instant::now() + Duration::from_secs(grace);
    while alive(pid) && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(100));
    }
    if alive(pid) {
        unsafe { libc::killpg(pid as i32, libc::SIGKILL) };
    }
}

/// Pause a ticket and everything beneath it. `stop` ends what agents are doing there now (their attempts are not
/// counted); without it they finish their attempts and nothing new starts. Says what it did.
pub fn pause(s: &Store, id: i64, stop: bool) -> Result<String> {
    let busy = s.at_work(id)?.len();
    let pids = s.pause(id, stop)?;
    for p in &pids {
        stop_group(*p, 5);
    }
    let t = s.task(id)?;
    Ok(match (busy, stop) {
        (0, _) => format!("{} paused", t.label),
        (n, true) => format!("{} paused; {n} agent(s) stopped, their attempts are not counted", t.label),
        (n, false) => format!("{} paused; {n} agent(s) finish the attempt they are on, then nothing new starts", t.label),
    })
}

/// Resume a ticket. Work goes on where a `kfk exec` is waiting for it; says so when a ticket above still holds it.
pub fn resume(s: &Store, id: i64) -> Result<String> {
    s.resume(id)?;
    let t = s.task(id)?;
    Ok(match s.held_by(id)? {
        Some(above) => format!("{} resumed, but {} above it is still paused (kfk task resume {})", t.label, above.label, above.label),
        None => format!("{} resumed", t.label),
    })
}
