//! the task's check command decides
use crate::prelude::*;

/// run the task's check in `wd` by hand (`kfk task done`): its exit status, output into `log`
pub fn check(s: &Store, t: &Task, wd: &str, log: &str) -> Result<i64> {
    check_with(s, t, wd, log, None)
}

/// The same; as part of an attempt when `attempt` is the attempt (`runs.id`) and its mark. Then the check carries
/// the mark in its environment, as the agent did, so that what it starts is found with the rest; it is in the
/// attempt's process group, not one of its own, so that whoever stops the attempt reaches it; and it is put on
/// record as what the attempt has at work. If the attempt is asked to stop while the check runs, the check is
/// waited for and its exit status means nothing (-1).
pub fn check_with(s: &Store, t: &Task, wd: &str, log: &str, attempt: Option<(i64, &str)>) -> Result<i64> {
    let f = File::create(log)?;
    let mut c = Command::new("bash");
    c.args(["-c", &t.chk]).current_dir(wd).env_remove("CLAUDE_CODE_OAUTH_TOKEN").env_remove("KFK_ATTEMPT_HOME").env_remove("KFK_ATTEMPT_CMD").env_remove(MARK).envs(attempt.map(|a| (MARK, a.1)));
    GIT_ELSEWHERE.iter().for_each(|k| { c.env_remove(k); });
    c.env("KFK_TASK", t.env_id()).env("KFK_DIR", wd).stdin(Stdio::null()).stdout(f.try_clone()?).stderr(f);
    if attempt.is_none() {
        c.process_group(0);
    }
    let mut p = c.spawn()?;
    let _ = attempt.map(|a| s.run_work(a.0, p.id() as i64));
    // (ended or asked to stop in the moment before the check was there: see the same for the agent)
    if attempt.is_some_and(|a| over(s, a.0)) {
        kill_group(&mut p, 5);
        return Ok(-1);
    }
    Ok(match wait_heeding(&mut p, s.cfgi("check_timeout_s").max(1) as u64) {
        Waited::Ended(rc) => rc as i64,
        Waited::Asked => {
            hold(&mut p);
            -1
        }
        Waited::Late => {
            kill_group(&mut p, 10);
            let _ = fs::OpenOptions::new().append(true).open(log).map(|mut f| std::io::Write::write_all(&mut f, b"\n[kfk] the check itself ran past its time limit\n"));
            124
        }
    })
}
