//! kfk notify: where diwan says that the fleet is in trouble
use crate::ctx::Ctx;
use anyhow::{anyhow, bail, Result};
use kfk_diwan as dw;
use std::io::{BufRead, IsTerminal, Write};
use std::sync::atomic::{AtomicPtr, Ordering};

pub fn notify(c: &Ctx, action: &str) -> Result<i32> {
    match action {
        "status" => {
            let on = c.s.cfg("notify") == "on";
            println!("notices: {}", if on { "on, to the Slack webhook that kfk keeps with its tokens" } else { "off (kfk notify slack turns them on)" });
            for (ts, _, _, data) in c.s.events(None, &["notice"], 5)? {
                println!("  {} {}", kfk_util::stamp(ts, "%m-%d %H:%M"), data.replace('\n', " | "));
            }
            Ok(0)
        }
        "slack" => {
            let url = secret("the Slack webhook (https://hooks.slack.com/services/...; it is not shown): ")?;
            if !dw::webhook_ok(&url) {
                bail!("that is not a Slack webhook: one begins with https://hooks.slack.com/services/ (Slack makes one under Incoming Webhooks)");
            }
            c.v.put(dw::WEBHOOK, &url, dw::WEBHOOK_LABEL)?;
            c.s.set_cfg("notify", "on")?;
            println!("notices are on: the webhook is kept with kfk's tokens, and in no file of kfk");
            let first = "notices are on. diwan says here when the fleet is down, when no account has room for a node, and when a node cannot start.";
            test(c, first).map_err(|e| anyhow!("{e}\nnotices stay on with the webhook as you gave it: kfk notify test tries it again, kfk notify slack takes another one, kfk notify off forgets it"))
        }
        "test" => test(c, "this is a test of the notices."),
        "off" => {
            c.v.del(dw::WEBHOOK);
            c.s.set_cfg("notify", "off")?;
            println!("notices are off, and the webhook is forgotten");
            Ok(0)
        }
        _ => bail!("notify: status | slack | test | off"),
    }
}

/// one line to the webhook now, so that its owner sees that it arrives
fn test(c: &Ctx, text: &str) -> Result<i32> {
    let Some(url) = c.v.get(dw::WEBHOOK) else { bail!("no webhook is kept: kfk notify slack") };
    dw::send(&dw::curl_bin(), &url, &format!("kfk: {text}")).map_err(|e| anyhow!("the test line was not sent: {e}"))?;
    println!("a test line was sent");
    Ok(0)
}

/// the terminal as it was before a line was asked for without echo: what `given_back` gives back
static WAS: AtomicPtr<libc::termios> = AtomicPtr::new(std::ptr::null_mut());

/// kfk is stopped while the terminal does not echo (Ctrl-C at the question): the terminal is given back as it was,
/// and kfk ends as the signal would have ended it. Only calls that a signal handler may make.
extern "C" fn given_back(sig: libc::c_int) {
    let was = WAS.load(Ordering::SeqCst);
    unsafe {
        if !was.is_null() {
            libc::tcsetattr(0, libc::TCSANOW, was);
        }
        libc::signal(sig, libc::SIG_DFL);
        libc::raise(sig);
    }
}

/// One line of standard input that is not to be seen: asked for without echo on a terminal, and read as it comes
/// from a pipe. It is in no argument list and in no history of a shell.
fn secret(prompt: &str) -> Result<String> {
    let mut hidden = None;
    if std::io::stdin().is_terminal() {
        eprint!("{prompt}");
        let _ = std::io::stderr().flush();
        // SAFETY: the calls are given a termios of this process and the descriptor of its standard input; the
        // handler is one that only gives the terminal back and ends kfk, and what was there before is put back
        // below
        unsafe {
            let mut now: libc::termios = std::mem::zeroed();
            if libc::tcgetattr(0, &mut now) == 0 {
                WAS.store(Box::into_raw(Box::new(now)), Ordering::SeqCst);
                let handler: extern "C" fn(libc::c_int) = given_back;
                hidden = Some([libc::SIGINT, libc::SIGTERM].map(|sig| (sig, libc::signal(sig, handler as libc::sighandler_t))));
                now.c_lflag &= !libc::ECHO;
                libc::tcsetattr(0, libc::TCSANOW, &now);
            }
        }
    }
    let mut line = String::new();
    let read = std::io::stdin().lock().read_line(&mut line);
    if let Some(before) = hidden {
        // SAFETY: as above; the terminal is given back as it was, and the signals to what they did before
        unsafe {
            let was = WAS.swap(std::ptr::null_mut(), Ordering::SeqCst);
            libc::tcsetattr(0, libc::TCSANOW, was);
            before.iter().for_each(|(sig, old)| {
                libc::signal(*sig, *old);
            });
            drop(Box::from_raw(was));
        }
        eprintln!();
    }
    read?;
    Ok(line.trim().to_string())
}
