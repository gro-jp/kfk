//! running tasks: one agent per attempt; everything under a ticket in parallel
use crate::ctx::Ctx;
use anyhow::{bail, Result};
use kfk_engine::{gone, launch, recover};
use kfk_store::Task;
use kfk_util::{alive_as, ktok, table};

fn outcome(c: &Ctx, id: i64) -> Result<i32> {
    let t = c.s.task(id)?;
    for r in c.s.runs_of(id)? {
        println!("{}", super::task_show::run_line(&r));
    }
    println!("{} {} | {}", t.label, t.status.to_uppercase(), if t.result.is_empty() { &t.title } else { &t.result });
    // (not left for the work to say: nothing is wrong with a task that only waits for the fleet)
    if t.status == "todo" && c.s.fleet_hold()?.is_some() {
        println!("kfk: the fleet is held (kfk down): {} waits in the queue until kfk up", t.label);
    }
    Ok(if t.status == "done" { 0 } else { 3 })
}

/// Nothing is started while the fleet is held: said to whoever asks for it, with what lifts the hold.
fn not_held(c: &Ctx) -> Result<()> {
    match c.s.fleet_hold()? {
        Some(hold) => bail!("the fleet is held since {} (kfk down): nothing is started until kfk up, which goes on with the work", kfk_util::stamp(hold.since, "%m-%d %H:%M")),
        None => Ok(()),
    }
}

pub fn run(c: &Ctx, id: &str, detach: bool) -> Result<i32> {
    let t = c.s.find(id)?;
    let l = &t.label;
    not_held(c)?;
    if let Some(h) = c.s.held_by(t.id)? {
        bail!("{l} is paused{}: kfk task resume {}", if h.id == t.id { String::new() } else { format!(" (held by {})", h.label) }, h.label);
    }
    if !matches!(t.status.as_str(), "todo" | "blocked" | "failed") {
        bail!("{l} is {}: not runnable (already claimed, or finished); kfk task show {l}", t.status);
    }
    // The runner is started first, held at its gate, and the task is claimed in its name: a running task has its
    // runner from the first moment. A runner whose task was not claimed for it leaves by itself. It is started as
    // nobody's process (`launch`), so that it outlives this command and whoever ran this command.
    let since = kfk_util::now();
    let mut p = launch(&["_runner".into(), t.id.to_string()], &t.slug(), true)?;
    let runner = p.pid;
    let won = c.s.claim(t.id, runner);
    p.open_gate();
    if !won? {
        bail!("{l} is {}: not runnable (already claimed, or finished); kfk task show {l}", c.s.task(t.id)?.status);
    }
    if detach {
        println!("{l} started; kfk wait {l}");
        return Ok(0);
    }
    gone(runner);
    // The runner is not this command's child, so how it ended cannot be seen. It died without a verdict when it is
    // gone with the task still its own; or when someone else has recovered the task already, which is on record:
    // an attempt of this very runner that was lost, or the task put back since this command began because its
    // runner died.
    let own = c.s.mine(t.id, runner)?;
    if own {
        recover(&c.s)?;
    }
    let lost = c.s.runs_of(t.id)?.iter().any(|r| r.runner == Some(runner) && r.status == "lost");
    let put_back = c.s.events(Some(t.id), &["requeued"], 20)?.iter().any(|e| e.0 >= since && e.3 == "runner died");
    if (own || lost || put_back) && c.s.task(t.id)?.status == "todo" {
        eprintln!("kfk: the runner of {l} died without a verdict (see {}/log/{}.log); {l} is back in the queue", c.s.kh, t.slug());
        return Ok(3);
    }
    outcome(c, t.id)
}

pub fn wait(c: &Ctx, id: &str) -> Result<i32> {
    let id = c.s.find(id)?.id;
    loop {
        let t = c.s.task(id)?;
        if t.status != "running" {
            return outcome(c, id);
        }
        if !t.runner.map(|p| alive_as(p, t.runner_start)).unwrap_or(false) {
            recover(&c.s)?;
        }
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
}

/// One line per task under the ticket and one for the ticket; exit 0 only when every task that counts is done. What
/// counts is what `kfk exec` runs (see `kfk_engine::tally`): a task left open under a ticket that was closed above
/// it is listed, and left out of the count.
pub fn summary(c: &Ctx, top: &Task) -> Result<i32> {
    let below = c.s.descendants(top.id)?;
    let above: Vec<Task> = std::iter::once(top.clone()).chain(c.s.ancestors(top.id)?).collect();
    let t = kfk_engine::tally(&below, &above);
    let (mut rows, mut total) = (vec![], 0);
    for (k, counts) in t.counted.iter().map(|k| (k, true)).chain(t.skipped.iter().map(|k| (k, false))) {
        let runs = c.s.runs_of(k.id)?;
        let w: i64 = runs.iter().map(|r| r.weighted()).sum();
        total += w;
        rows.push(vec![k.label.clone(), if counts { k.status.clone() } else { format!("{}, closed above", k.status) }, k.attempts.to_string(), runs.last().map(|r| format!("{}/{}", r.model, r.effort)).unwrap_or_else(|| "-".into()), ktok(w),
                       (if k.result.is_empty() { &k.title } else { &k.result }).chars().take(90).collect()]);
    }
    println!("{}", table(&["id", "status", "tries", "last model", "weighted", "result"], &rows));
    // (where its tasks left commits: work in a plain directory has no branch to name)
    let (branches, unasked) = if t.all() && top.kind == "milestone" { kfk_engine::branches_to_record(&c.s, top)? } else { Default::default() };
    unasked.iter().for_each(|e| eprintln!("kfk: note: whether tasks left commits there could not be told: {e}"));
    let some = |n: usize, what: &str| if n > 0 { format!(", {n} {what}") } else { String::new() };
    println!("{}: {}/{} done, {} failed, {} blocked{}{}{} | {} weighted tokens{}", top.label, t.done, t.n, t.failed, t.blocked, some(t.paused, "paused"), some(t.waiting, "waiting on a dependency that did not finish"),
             some(t.skipped.len(), "under a closed ticket and not counted"), ktok(total),
             if t.all() { format!(" | all of it done: integrate, then {}kfk task done {}", branches.iter().map(|b| format!("{b} and ")).collect::<String>(), top.label) } else { String::new() });
    Ok(if t.all() { 0 } else { 3 })
}

pub fn exec(c: &Ctx, id: &str, jobs: Option<usize>, detach: bool) -> Result<i32> {
    let t = c.s.find(id)?;
    let l = &t.label;
    not_held(c)?;
    let below = c.s.descendants(t.id)?;
    let kids = kfk_engine::leaves(&below, &[]);
    if kids.is_empty() {
        bail!("{l} holds no task to execute: kfk task add \"...\" --parent {l} ...{}", if below.is_empty() && t.kind == "task" { format!(" (to run {l} itself: kfk run {l})") } else { String::new() });
    }
    let bad: Vec<&str> = kids.iter().filter(|k| k.task.status == "todo" && !k.task.runnable()).map(|k| k.task.label.as_str()).collect();
    if !bad.is_empty() {
        bail!("these lack a spec, a definition of done or a check: {} (kfk task set <id> spec=... dod=... check='...')", bad.join(", "));
    }
    // (none given: 0, which lets the exec loop follow max_agents, and not count a runner whose check only waits)
    let jobs = jobs.map(|j| j.max(1)).unwrap_or(0);
    // The loop is nobody's process (`launch`): it, its runners and their agents outlive this command and whoever
    // ran it, an orchestrator whose node is restarted among them. One loop runs a ticket: where one is at it already
    // (an earlier `kfk exec`, of a session of this node that is gone, say), this command waits for that one and
    // starts none of its own.
    let pid = match c.s.exec_loop(t.id)?.filter(|(pid, born)| alive_as(*pid, *born)) {
        Some((pid, _)) => pid,
        None => launch(&["_exec".into(), t.id.to_string(), jobs.to_string()], &format!("exec-{}", t.slug()), false)?.pid,
    };
    if detach {
        println!("{l} executing ({} tasks); kfk task ls --parent {l}", kids.len());
        return Ok(0);
    }
    gone(pid);
    recover(&c.s)?; // a runner that died as the loop ended: its task is back in the queue before the count
    let rc = summary(c, &t)?;
    // (the loop was ended by `kfk down`, and not by the work: what is left is not waiting for anything but the fleet)
    if c.s.fleet_hold()?.is_some() {
        println!("kfk: the fleet was taken down while this ran (kfk down). What is left under {l} goes on after kfk up, which starts its loop again; kfk exec {l} then joins it.");
    }
    Ok(rc)
}
