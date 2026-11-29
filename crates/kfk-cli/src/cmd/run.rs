//! running tasks: one agent per attempt; everything under a ticket in parallel
use crate::ctx::Ctx;
use anyhow::{bail, Result};
use kfk_engine::spawn_detached;
use kfk_store::Task;
use kfk_util::{alive, ktok, table};

fn outcome(c: &Ctx, id: i64) -> Result<i32> {
    let t = c.s.task(id)?;
    for r in c.s.runs_of(id)? {
        println!("{}", super::task_show::run_line(&r));
    }
    println!("{} {} | {}", t.label, t.status.to_uppercase(), if t.result.is_empty() { &t.title } else { &t.result });
    Ok(if t.status == "done" { 0 } else { 3 })
}

pub fn run(c: &Ctx, id: &str, detach: bool) -> Result<i32> {
    let t = c.s.find(id)?;
    let l = &t.label;
    if let Some(h) = c.s.held_by(t.id)? {
        bail!("{l} is paused{}: kfk task resume {}", if h.id == t.id { String::new() } else { format!(" (held by {})", h.label) }, h.label);
    }
    if !c.s.claim(t.id)? {
        bail!("{l} is {}: not runnable (already claimed, or finished); kfk task show {l}", c.s.task(t.id)?.status);
    }
    let mut p = spawn_detached(&c.s.kh, &["_runner".into(), t.id.to_string()], &t.slug())?;
    if detach {
        println!("{l} started; kfk wait {l}");
        return Ok(0);
    }
    p.wait()?;
    outcome(c, t.id)
}

pub fn wait(c: &Ctx, id: &str) -> Result<i32> {
    let id = c.s.find(id)?.id;
    loop {
        let t = c.s.task(id)?;
        if t.status != "running" {
            return outcome(c, id);
        }
        if t.runner.map(|p| !alive(p)).unwrap_or(false) {
            c.s.reconcile(&alive)?;
        }
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
}

/// one line per task under the ticket and one for the ticket; exit 0 only when every task that was not cancelled is done
pub fn summary(c: &Ctx, top: &Task) -> Result<i32> {
    let below = c.s.descendants(top.id)?;
    // every task and sub task that holds nothing, also under a ticket that has since been closed
    let holds: std::collections::HashSet<i64> = below.iter().filter_map(|t| t.parent).collect();
    let kids: Vec<&Task> = below.iter().filter(|t| matches!(t.kind.as_str(), "task" | "sub") && !holds.contains(&t.id)).collect();
    let (mut rows, mut total) = (vec![], 0);
    let count = |st: &str| kids.iter().filter(|k| k.status == st).count();
    for k in &kids {
        let runs = c.s.runs_of(k.id)?;
        let w: i64 = runs.iter().map(|r| r.weighted()).sum();
        total += w;
        rows.push(vec![k.label.clone(), k.status.clone(), k.attempts.to_string(), runs.last().map(|r| format!("{}/{}", r.model, r.effort)).unwrap_or_else(|| "-".into()), ktok(w),
                       (if k.result.is_empty() { &k.title } else { &k.result }).chars().take(90).collect()]);
    }
    println!("{}", table(&["id", "status", "tries", "last model", "weighted", "result"], &rows));
    let n = kids.len() - count("cancelled");
    let all = n > 0 && count("done") == n;
    let above: Vec<Task> = std::iter::once(top.clone()).chain(c.s.ancestors(top.id)?).collect();
    let held = kfk_engine::leaves(&below, &above).iter().filter(|l| l.held && l.task.status == "todo").count();
    let waiting = count("todo") - held.min(count("todo"));
    println!("{}: {}/{n} done, {} failed, {} blocked{}{} | {} weighted tokens{}", top.label, count("done"), count("failed"), count("blocked"),
             if held > 0 { format!(", {held} paused") } else { String::new() },
             if waiting > 0 { format!(", {waiting} waiting on a dependency that did not finish") } else { String::new() }, ktok(total),
             if all { format!(" | all of it done: integrate, then kfk task done {}", top.label) } else { String::new() });
    Ok(if all { 0 } else { 3 })
}

pub fn exec(c: &Ctx, id: &str, jobs: Option<usize>, detach: bool) -> Result<i32> {
    let t = c.s.find(id)?;
    let l = &t.label;
    let below = c.s.descendants(t.id)?;
    let kids = kfk_engine::leaves(&below, &[]);
    if kids.is_empty() {
        bail!("{l} holds no task to execute: kfk task add \"...\" --parent {l} ...{}", if below.is_empty() && t.kind == "task" { format!(" (to run {l} itself: kfk run {l})") } else { String::new() });
    }
    let bad: Vec<&str> = kids.iter().filter(|k| k.task.status == "todo" && !k.task.runnable()).map(|k| k.task.label.as_str()).collect();
    if !bad.is_empty() {
        bail!("these lack a spec, a definition of done or a check: {} (kfk task set <id> spec=... dod=... check='...')", bad.join(", "));
    }
    let jobs = jobs.unwrap_or(c.s.cfgi("max_agents") as usize).max(1);
    let mut p = spawn_detached(&c.s.kh, &["_exec".into(), t.id.to_string(), jobs.to_string()], &format!("exec-{}", t.slug()))?;
    if detach {
        println!("{l} executing ({} tasks); kfk task ls --parent {l}", kids.len());
        return Ok(0);
    }
    p.wait()?;
    summary(c, &t)
}
