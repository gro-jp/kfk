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
    // A key or a token that was given as a word of a command would be repeated by clap or by kfk. It is taken by none.
    let words: Vec<String> = std::env::args_os().skip(1).map(|w| w.to_string_lossy().into_owned()).collect();
    if words.first().is_some_and(|w| ["auth", "check", "label", "on", "off", "rm", "_key"].contains(&w.as_str())) && words.iter().any(|w| kfk_token::holds_secret(w)) {
        eprintln!("kfk: a key or a token is no word of a command: nothing was done with it. It may be in the history of your shell now, so revoke it (an API key: in the Claude Console) and make another. kfk auth --api-key asks for a key and does not show it, kfk auth --paste for a token");
        std::process::exit(1);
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
    // Claude Code asks for a key while its session runs, whatever the store or the settings are at that moment.
    if let cli::Cmd::Key { slot, asked } = &a.cmd {
        std::process::exit(cmd::key::helper(*slot, asked.as_deref()));
    }
    let done = ctx::Ctx::open().and_then(|c| cmd::dispatch(&c, a.cmd));
    kfk_diwan::hang_up();
    match done {
        Ok(code) => std::process::exit(code),
        Err(e) => {
            eprintln!("kfk: {e}");
            std::process::exit(1);
        }
    }
}
