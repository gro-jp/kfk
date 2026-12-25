//! entry points kfk starts for itself
use crate::ctx::{home, Ctx};
use anyhow::Result;
use std::io::Read;

pub fn node(seat: String, resume: Option<String>) -> Result<i32> {
    let c = Ctx::open()?;
    kfk_diwan::node_main(c.s, c.v.as_ref(), &seat, resume.as_deref())?;
    Ok(0)
}

/// a node's status line: feeds its account's usage windows and its context size into the store, at no token cost
pub fn statusline(c: &Ctx) -> Result<i32> {
    let mut j = String::new();
    std::io::stdin().read_to_string(&mut j)?;
    let seat = std::env::var("KFK_SEAT").unwrap_or_default();
    let (wins, used, window, model, line) = kfk_diwan::statusline(&j, &seat);
    let slot = std::env::var("KFK_SLOT").ok().and_then(|x| x.parse::<i64>().ok());
    if let Some(slot) = slot {
        let _ = c.s.record_windows(slot, &wins, &model);
    }
    if !seat.is_empty() {
        // (what this node's Claude Code was started to compact at: its own environment says it, whatever the setting
        // is by now)
        let cap = std::env::var("CLAUDE_CODE_AUTO_COMPACT_WINDOW").ok().and_then(|x| x.parse::<i64>().ok()).unwrap_or(0);
        let _ = c.s.seat_ctx(&seat, used, window, cap);
        // (and what its model takes on its account, for a node that is started there with a session to take up; a
        // node from before v0.0.22 does not say which model it was started with, and the seat's is taken)
        let ran = std::env::var("KFK_MODEL").ok().filter(|m| !m.is_empty()).or_else(|| c.s.seat(&seat).ok().flatten().map(|x| x.model));
        if let (Some(slot), Some(ran)) = (slot, ran) {
            let _ = c.s.window_seen(&ran, slot, window);
        }
    }
    println!("{line}");
    Ok(0)
}

/// What a node's Claude Code tells kfk through the hooks in its settings: the end of a turn, a turn that begins, a
/// compaction (`kfk_diwan::hook`). What kfk answers is for Claude Code, on standard output.
pub fn hook(c: &Ctx, event: &str) -> Result<i32> {
    let mut j = String::new();
    std::io::stdin().read_to_string(&mut j)?;
    if let Some(out) = kfk_diwan::hook(&c.s, &std::env::var("KFK_SEAT").unwrap_or_default(), event, &j)? {
        println!("{out}");
    }
    Ok(0)
}

pub fn diwan_loop(c: &Ctx) -> Result<i32> {
    kfk_diwan::diwan_loop(&home(), c.v.as_ref())
}

/// The runner of one task. It is started at a gate (`spawn_gated`) and waits here until whoever started it has
/// claimed the task in its name and opened the gate, or is gone; then it runs the task if the task is its own.
pub fn runner(c: &Ctx, id: i64) -> Result<i32> {
    let _ = std::io::stdin().read_to_end(&mut vec![]);
    kfk_engine::run_task(&c.s, id)?;
    Ok(0)
}

/// One attempt, as the process that is the attempt (`kfk_engine::guard`): started by the task's runner.
pub fn attempt(c: &Ctx, run: i64) -> Result<i32> {
    Ok(kfk_engine::guard(&c.s, c.v.as_ref(), run))
}

/// The loop that runs the work under one ticket. It is put on record as that ticket's loop for as long as it runs,
/// so that a `kfk exec` on the ticket meanwhile waits for this one and starts none of its own.
pub fn exec_loop(c: &Ctx, id: i64, jobs: usize) -> Result<i32> {
    let (kh, me) = (c.s.kh.clone(), std::process::id() as i64);
    // (another loop took the ticket in the moment this one was started: this one waits for it, and runs nothing)
    if let Some(other) = c.s.exec_loop_take(id, me, kfk_util::started(me), jobs as i64, &kfk_util::alive_as)? {
        kfk_engine::gone(other);
        return Ok(0);
    }
    let ran = kfk_engine::exec_stream(&c.s, id, jobs, &mut |t| kfk_engine::spawn_gated(&kh, &["_runner".into(), t.to_string()], &c.s.task(t)?.slug()));
    c.s.exec_loop_end(id, me)?;
    ran?;
    Ok(0)
}
