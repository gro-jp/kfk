//! one file per group of commands
mod accounts;
mod auth;
mod config;
mod down;
mod fleet;
mod hidden;
mod logs;
mod report;
mod run;
mod seats;
mod session;
mod start_dir;
mod status;
mod task;
mod task_show;
mod web;

use crate::cli::Cmd;
use crate::ctx::Ctx;
use anyhow::Result;

pub fn dispatch(c: &Ctx, cmd: Cmd) -> Result<i32> {
    match cmd {
        Cmd::Up(a) => fleet::up(c, a.dir, a.fresh),
        Cmd::Down(a) => down::down(c, a),
        Cmd::Attach => fleet::attach(c),
        Cmd::Orch { cmd } => fleet::orch(c, cmd),
        Cmd::Diwan(a) => fleet::diwan(c, &a.action),
        Cmd::Status(a) => status::status(c, a.json),
        Cmd::Report(a) => report::report(c, a.days),
        Cmd::Auth(a) => auth::auth(c, a.slots, a.paste, a.from_log, a.label),
        Cmd::Accounts => accounts::list(c),
        Cmd::Check(a) => accounts::check(c, a.slots, a.model),
        Cmd::Off(a) => accounts::onoff(c, a.slot, true),
        Cmd::On(a) => accounts::onoff(c, a.slot, false),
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
        Cmd::Logs(a) => logs::logs(c, &a.action, a.path.as_deref()),
        Cmd::Web(a) => web::web(c, &a.action),
        Cmd::WebLoop => web::web(c, "run"),
        Cmd::Config(a) => config::config(c, a.key, a.value, a.unset),
        Cmd::Node { seat, resume } => hidden::node(seat, resume),
        Cmd::Statusline => hidden::statusline(c),
        Cmd::Hook { event } => hidden::hook(c, &event),
        Cmd::DiwanLoop => hidden::diwan_loop(c),
        Cmd::Runner { id } => hidden::runner(c, id),
        Cmd::Attempt { run } => hidden::attempt(c, run),
        Cmd::ExecLoop { id, jobs } => hidden::exec_loop(c, id, jobs),
        Cmd::Launch { .. } => unreachable!("handled before the store is opened"),
    }
}
