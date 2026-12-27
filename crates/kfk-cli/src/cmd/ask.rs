//! a line from whoever types the command: shown as it is typed, or not
use anyhow::Result;
use std::io::{BufRead, IsTerminal, Write};
use std::sync::atomic::{AtomicPtr, Ordering};

/// one line of standard input, after the question
pub fn ask(q: &str) -> Result<String> {
    print!("{q}");
    std::io::stdout().flush()?;
    let mut a = String::new();
    std::io::stdin().lock().read_line(&mut a)?;
    Ok(a.trim().to_string())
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
pub fn secret(prompt: &str) -> Result<String> {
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
