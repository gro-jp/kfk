//! entry points kfk starts for itself
use crate::ctx::{home, Ctx};
use anyhow::Result;
use std::io::Read;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

/// how long another file must have stood in the place of the binary before a loop goes on as it
const SETTLED: Duration = Duration::from_secs(2);
/// how long the kfk that is installed is given to say whether it takes a loop over
const ANSWER_S: u64 = 60;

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
    kfk_engine::run_task(&c.s, c.v.as_ref(), id)?;
    Ok(0)
}

/// One attempt, as the process that is the attempt (`kfk_engine::guard`): started by the task's runner.
pub fn attempt(c: &Ctx, run: i64) -> Result<i32> {
    Ok(kfk_engine::guard(&c.s, c.v.as_ref(), run))
}

/// Whether the kfk at `exe` takes a loop over, which would be started with `again` on the data home `kh`: it is
/// asked (`kfk _exec <ticket> <jobs> --fits`), and says that it does (`kfk <version> takes the loop over`) once it
/// has opened the store and read the settings, as it would have to as the loop. A kfk of before v0.0.28 does not
/// know the question; one that cannot read the settings file does not get to the answer; and a file that is no kfk
/// says something else or nothing, also where it ends well (an empty file does, run as a script). A loop goes on
/// as none of them. As the second or the third it would end there, and nothing starts a loop again that ended by
/// itself. As the first it would run on, as a kfk that never goes on as a later one. What that file said, and what
/// it says beside its answer, goes where the loop's own words go: into its log.
fn fits(exe: &Path, again: &[String], kh: &str) -> Result<(), String> {
    let asked = format!("kfk {} --fits", again.join(" "));
    let said = kfk_util::said(Command::new(exe).args(again).arg("--fits").env("KFK_HOME", kh), ANSWER_S);
    if kfk_engine::takes_over(said.as_deref()) {
        return Ok(());
    }
    eprintln!("kfk: asked whether it takes this loop over ({asked}), the kfk at {} {}", exe.display(), said.map(|said| format!("said {said:?}")).unwrap_or_else(|| format!("did not end well within {ANSWER_S} seconds")));
    Err(format!("did not say that it takes the loop over ({asked} asks it; what it did is in this loop's log)"))
}

/// The loop that runs the work under one ticket. It is put on record as that ticket's loop for as long as it runs,
/// so that a `kfk exec` on the ticket meanwhile waits for this one and starts none of its own.
pub fn exec_loop(c: &Ctx, id: i64, jobs: usize) -> Result<i32> {
    let (kh, me, version) = (c.s.kh.clone(), std::process::id() as i64, env!("CARGO_PKG_VERSION"));
    // (the file this process was started from, as whoever started it saw it: `kfk_engine::started_as`)
    let exe = std::env::current_exe().ok();
    let was = exe.as_deref().and_then(|exe| kfk_engine::started_as(std::env::var(kfk_engine::STARTED_AS).ok().as_deref(), exe));
    let born = kfk_util::started(me);
    // (a record that is this process's own before it has taken the loop: the loop ran, and goes on as this kfk)
    let went_on = born.is_some() && c.s.exec_loop(id)? == Some((me, born));
    // (another loop took the ticket in the moment this one was started: this one waits for it, and runs nothing)
    if let Some(other) = c.s.exec_loop_take(id, me, born, jobs as i64, &kfk_util::alive_as)? {
        kfk_engine::gone(other);
        return Ok(0);
    }
    if went_on {
        c.s.event(Some(id), "exec-renewed", &format!("its loop goes on as kfk {version}, the one that is installed now"));
    }
    // The loop goes on as the kfk that is installed, once that is another file than the one this process was started
    // from. It looks in every round, so that it knows for how long the file has stood there (`kfk_engine::Watch`).
    // In a quiet round, in which no runner is this process's child, a file that has stood for `SETTLED` is asked
    // whether it takes the loop over (`fits`), and is then put in the place of this process: with what this one was
    // started with, on the data home this one has open (wherever a kfk that starts now would look for one), and
    // told what file it is. The process stays the same one, by its id and by when it started: its record holds, and
    // whoever waits for the loop waits on. That kfk says so on the ticket, as it takes the loop (above). Where it
    // cannot be done this one says why, goes on as it is, and asks again only when yet another file is there.
    let again = ["_exec".to_string(), id.to_string(), jobs.to_string()];
    let mut watch = kfk_engine::Watch::of(was);
    let mut round = |quiet: bool| {
        let Some(exe) = exe.as_deref() else { return };
        let now = kfk_engine::seen(exe);
        if !watch.due(now, Instant::now(), SETTLED, quiet) {
            return;
        }
        let why = match fits(exe, &again, &kh) {
            // (yet another file was put there while that one answered: it is looked at from the next round on)
            Ok(()) if kfk_engine::seen(exe) != now => return,
            Ok(()) => {
                eprintln!("kfk: this loop goes on as the kfk that is installed now ({}); it was kfk {version}", exe.display());
                let told = now.map(|file| file.told()).unwrap_or_default();
                let why = format!("could not be started ({})", Command::new(exe).args(&again).env("KFK_HOME", &kh).env(kfk_engine::STARTED_AS, told).exec());
                // (only a start that failed comes back here: the log has just said that the loop goes on, so it says
                // that it does not)
                eprintln!("kfk: the kfk that is installed now {why}; this loop stays kfk {version}");
                why
            }
            Err(why) => why,
        };
        watch.stay();
        c.s.event(Some(id), "exec-not-renewed", &format!("its loop stays kfk {version}: the kfk that is installed now {why}"));
    };
    let ran = kfk_engine::exec_stream(&c.s, id, jobs, &mut round, &mut |t| kfk_engine::spawn_gated(&kh, &["_runner".into(), t.to_string()], &c.s.task(t)?.slug()));
    c.s.exec_loop_end(id, me)?;
    ran?;
    Ok(0)
}
