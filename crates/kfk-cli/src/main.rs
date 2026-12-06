//! kfk (kun fayakoon): one chief of staff, orchestrators on demand, short-lived agents, one local state store.
mod cli;
mod cmd;
mod ctx;

use clap::Parser;

/// kfk is stopped (Ctrl-C, `kfk diwan stop`): the accounts it is asking are stopped first, as they would go on
/// without it; then it ends as it would have
extern "C" fn stopped(sig: libc::c_int) {
    kfk_engine::stop_questions();
    unsafe {
        libc::signal(sig, libc::SIG_DFL);
        libc::raise(sig);
    }
}

fn main() {
    // pipe-able: a closed pipe (| head) ends kfk quietly instead of panicking
    unsafe { libc::signal(libc::SIGPIPE, libc::SIG_DFL) };
    // (a signal that was ignored when kfk started stays ignored)
    let handler: extern "C" fn(libc::c_int) = stopped;
    for sig in [libc::SIGINT, libc::SIGTERM] {
        unsafe {
            if libc::signal(sig, handler as libc::sighandler_t) == libc::SIG_IGN {
                libc::signal(sig, libc::SIG_IGN);
            }
        }
    }
    let a = cli::Cli::parse();
    // the step between a command and the process it starts in the background needs no store: only to know where
    // the logs are
    if let cli::Cmd::Launch { log, argv } = &a.cmd {
        match kfk_engine::launch_here(&ctx::home(), argv, log) {
            Ok(pid) => println!("{pid}"),
            Err(e) => {
                eprintln!("kfk: {e}");
                std::process::exit(1);
            }
        }
        return;
    }
    match ctx::Ctx::open().and_then(|c| cmd::dispatch(&c, a.cmd)) {
        Ok(code) => std::process::exit(code),
        Err(e) => {
            eprintln!("kfk: {e}");
            std::process::exit(1);
        }
    }
}
