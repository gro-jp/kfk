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
    c.args(["-c", &t.chk]).current_dir(wd).env_remove("KFK_ATTEMPT_HOME").env_remove("KFK_ATTEMPT_CMD").env_remove(MARK).envs(attempt.map(|a| (MARK, a.1)));
    GIT_ELSEWHERE.iter().for_each(|k| { c.env_remove(k); });
    // (What the caller holds for Claude is not handed on to a check: not the account's token, and not a key or a
    // token that the shell which started the work happens to hold. A check is a command that an orchestrator wrote,
    // and a tool in it would use such a key unasked. It still runs as the owner: this is not a wall.)
    std::env::vars_os().filter_map(|(k, _)| k.into_string().ok()).filter(|k| of_the_caller(k)).for_each(|k| { c.env_remove(k); });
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

/// What is said of a review as it is added (`kfk task add --reviews`), made one (`kfk task set <id> reviews=`) or
/// opened again: where the piece of work it reads stands in its rounds, once that matters. The rounds are bounded
/// by what orchestrators and cos are told: `FULL_REVIEWS` full reviews, after those only checks that the findings
/// before were mended, and no further round once changes were asked `ROUNDS` times. kfk says so and refuses
/// nothing: what happens then is decided by cos or the owner, and may be one more round.
pub fn review_notes(s: &Store, t: &Task) -> Result<Vec<String>> {
    let Some(piece) = t.reviews else { return Ok(vec![]) };
    let (of, all) = (s.task(piece)?.label, s.reviews_of(piece)?);
    let (had, asked) = kfk_store::rounds(&all);
    // (with the rounds that are to come before this one: the reviews added before it that have given no verdict yet)
    let before = had + all.iter().filter(|r| r.id < t.id && r.to_come()).count() as i64;
    Ok(if asked >= kfk_store::ROUNDS {
        vec![format!("changes were asked {asked} times on {of}: no further round. What happens next is decided above its orchestrator (M-<m> ask: ...)")]
    } else if before >= kfk_store::FULL_REVIEWS {
        vec![format!("{of} has its {} full reviews: this one only checks that the findings before it were mended (its spec names them)", kfk_store::FULL_REVIEWS)]
    } else {
        vec![]
    })
}

/// What looks wrong with a task's spec or check when it is written, said and not refused (a check that bash cannot
/// parse may still run: `bash -n` does not see what `shopt` changes). The check is never run here.
pub fn doubts(spec: &str, chk: &str) -> Vec<String> {
    let mut said = vec![];
    let placeholder = |x: &str| ["tbd", "todo", "fixme", "..."].contains(&x.trim().to_lowercase().as_str());
    if placeholder(spec) || placeholder(chk) {
        said.push("its spec or check is a placeholder: an agent would run against it".to_string());
    }
    if ["false", "exit 1"].contains(&chk.trim()) {
        said.push("its check always fails: every attempt would climb the ladder for nothing".to_string());
    }
    let watch = chk.split(|c: char| c.is_whitespace() || c == ';' || c == '&' || c == '|').any(|w| w == "--watch");
    if watch || chk.contains("gh run watch") {
        said.push("its check waits for something that may not end (CI, a watcher): a check looks once and ends, with 75 for what has not settled yet".to_string());
    }
    let merge = chk.split(['\n', ';', '&', '|']).filter(|c| c.contains("gh pr merge")).any(|c| c.split_whitespace().any(|w| w == "-d" || w == "--delete-branch"));
    if merge {
        said.push("its check merges and deletes the branch: in a worktree, git cannot then go back to the base, and the check fails after the merge".to_string());
    }
    // (by the bash that the check itself runs under)
    let parsed = Command::new("bash").args(["-n", "-c", chk]).env_clear().env("PATH", std::env::var("PATH").unwrap_or_default()).stdin(Stdio::null()).output();
    if let Some(o) = parsed.ok().filter(|o| !chk.trim().is_empty() && !o.status.success()) {
        said.push(format!("bash cannot parse its check ({}); it may still run, where `shopt` changes how it is read", String::from_utf8_lossy(&o.stderr).lines().next().unwrap_or("").trim()));
    }
    said
}
