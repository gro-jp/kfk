//! one file per group of commands
mod accounts;
mod ask;
mod auth;
mod config;
mod down;
mod fleet;
mod hidden;
pub mod key;
mod land;
pub mod paid;
mod logs;
mod notify;
mod report;
mod resume;
mod run;
mod seats;
mod session;
mod start_dir;
mod status;
mod task;
mod task_show;
mod tidy;
mod web;

use crate::cli::{Cmd, OrchCmd, TaskCmd};
use crate::ctx::Ctx;
use anyhow::Result;

/// Whether a command is a step on the work itself: it writes to a ticket, or starts or waits for work. What a node
/// runs before the first of these in a session (`kfk brief`, `kfk status`, `kfk task show`) is how it picks the
/// work up.
fn acts(cmd: &Cmd) -> bool {
    match cmd {
        Cmd::Task { cmd } => !matches!(cmd, None | Some(TaskCmd::Ls(_)) | Some(TaskCmd::Show { .. })),
        Cmd::Orch { cmd } => !matches!(cmd, OrchCmd::Ls),
        Cmd::Run(_) | Cmd::Exec(_) | Cmd::Wait(_) => true,
        _ => false,
    }
}

pub fn dispatch(c: &Ctx, cmd: Cmd) -> Result<i32> {
    // (the first step a node takes on its work in a session is put on record: `kfk report` says what it read first)
    if let Some(seat) = std::env::var("KFK_SEAT").ok().filter(|n| !n.is_empty() && acts(&cmd)) {
        let _ = c.s.seat_acted(&seat);
    }
    match cmd {
        Cmd::Up(a) => fleet::up(c, a.dir, a.fresh),
        Cmd::Down(a) => down::down(c, a),
        Cmd::Attach => fleet::attach(c),
        Cmd::Orch { cmd } => fleet::orch(c, cmd),
        Cmd::Diwan(a) => fleet::diwan(c, &a.action),
        Cmd::Notify(a) => notify::notify(c, &a.action),
        Cmd::Tidy(a) => tidy::tidy(c, a.yes, a.days),
        Cmd::Status(a) => status::status(c, a.json),
        Cmd::Report(a) => report::report(c, a.days),
        Cmd::Auth(a) if a.api_key => key::enter(c, a.slots, a.label),
        Cmd::Auth(a) => auth::auth(c, a.slots, a.paste, a.from_log, a.label),
        Cmd::Accounts => accounts::list(c),
        Cmd::Check(a) => accounts::check(c, a.slots, a.model),
        Cmd::Off(a) => accounts::off(c, a.slot),
        Cmd::On(a) => accounts::on(c, a.slot, a.usd),
        Cmd::Label(a) => accounts::label(c, a.slot, &a.label),
        Cmd::Rm(a) => accounts::rm(c, a.slot, a.yes),
        Cmd::Swap(a) => seats::swap(c, &a.seat, a.slot, !a.no_restart),
        Cmd::Seat { cmd } => seats::seat(c, cmd),
        Cmd::As(a) => seats::run_as(c, &a.who, &a.argv),
        Cmd::Fresh(a) => session::fresh(c, &a.seat, a.now),
        Cmd::Handoff(a) => session::handoff(c, a.text, a.seat),
        Cmd::Brief(a) => session::brief(c, a.seat),
        Cmd::Task { cmd } => task::task(c, cmd),
        Cmd::Run(a) => run::run(c, &a.id, a.detach),
        Cmd::Exec(a) => run::exec(c, &a.id, a.jobs, a.detach),
        Cmd::Wait(a) => run::wait(c, &a.id),
        Cmd::Land(a) => land::land(c, a),
        Cmd::Logs(a) => logs::logs(c, &a.action, a.path.as_deref()),
        Cmd::Web(a) => web::web(c, &a.action),
        Cmd::WebLoop => web::web(c, "run"),
        Cmd::Config(a) => config::config(c, a.key, a.value, a.unset, a.move_to),
        Cmd::Node { seat, resume } => hidden::node(seat, resume),
        Cmd::Statusline => hidden::statusline(c),
        Cmd::Hook { event } => hidden::hook(c, &event),
        Cmd::DiwanLoop => hidden::diwan_loop(c),
        Cmd::Runner { id } => hidden::runner(c, id),
        Cmd::Attempt { run } => hidden::attempt(c, run),
        // (asked whether it takes a loop over, it does by having got here: the store is open, the settings are read)
        Cmd::ExecLoop { fits: true, .. } => {
            println!("kfk {} {}", env!("CARGO_PKG_VERSION"), kfk_engine::TAKES);
            Ok(0)
        }
        Cmd::ExecLoop { id, jobs, .. } => hidden::exec_loop(c, id, jobs),
        Cmd::Launch { .. } | Cmd::Key { .. } => unreachable!("handled before the store is opened"),
    }
}
