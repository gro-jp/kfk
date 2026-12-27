//! a program on a pseudo-terminal: the far end of a web terminal
use anyhow::{bail, Result};
use std::fs::File;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::sync::{Mutex, MutexGuard, TryLockError};
use std::time::{Duration, Instant};

pub struct Pty {
    master: File,
    child: Child,
}

/// Terminals are opened one at a time. Where several are opened at once, macOS can refuse one with an error that has
/// no name, or leave the process that asks hanging in the kernel (both seen on macOS 26.7, between processes), and
/// pages that are opened together, as when a browser brings its tabs back, ask for theirs in one moment.
static ONE: Mutex<()> = Mutex::new(());

/// A turn that does not come within five seconds is not waited for: whoever has it hangs, and the others go on.
fn turn() -> Option<MutexGuard<'static, ()>> {
    let by = Instant::now() + Duration::from_secs(5);
    loop {
        match ONE.try_lock() {
            Err(TryLockError::WouldBlock) if Instant::now() < by => std::thread::sleep(Duration::from_millis(2)),
            Err(TryLockError::WouldBlock) => {
                eprintln!("kfk web: a terminal has been opening for over five seconds and may hang; the next one is opened without waiting for it. If terminals stay slow to open: kfk web stop, then kfk web start");
                return None;
            }
            Err(TryLockError::Poisoned(e)) => return Some(e.into_inner()),
            Ok(g) => return Some(g),
        }
    }
}

fn winsize(cols: u16, rows: u16) -> libc::winsize {
    libc::winsize { ws_row: rows, ws_col: cols, ws_xpixel: 0, ws_ypixel: 0 }
}

impl Pty {
    /// start `program args` with a new terminal of the given size as its controlling terminal (it can wait for its
    /// turn: not for a thread that has other work)
    pub fn spawn(program: &str, args: &[String], cols: u16, rows: u16) -> Result<Pty> {
        let _one = turn();
        let (mut m, mut s) = (0, 0);
        let mut ws = winsize(cols, rows);
        if unsafe { libc::openpty(&mut m, &mut s, std::ptr::null_mut(), std::ptr::null_mut(), &mut ws) } != 0 {
            bail!("cannot open a terminal: {}", std::io::Error::last_os_error());
        }
        let (master, slave) = unsafe { (File::from_raw_fd(m), OwnedFd::from_raw_fd(s)) };
        unsafe { libc::fcntl(m, libc::F_SETFD, libc::FD_CLOEXEC) };
        let mut c = Command::new(program);
        c.args(args).env("TERM", "xterm-256color").env("COLORTERM", "truecolor").env_remove("TMUX");
        c.stdin(Stdio::from(slave.try_clone()?)).stdout(Stdio::from(slave.try_clone()?)).stderr(Stdio::from(slave));
        unsafe {
            c.pre_exec(|| {
                if libc::setsid() < 0 || libc::ioctl(0, libc::TIOCSCTTY as _, 0) < 0 {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            });
        }
        let child = c.spawn().map_err(|e| anyhow::anyhow!("cannot run {program}: {e}"))?;
        Ok(Pty { master, child })
    }

    /// what the program prints; reading ends when the program does
    pub fn reader(&self) -> Result<File> {
        Ok(self.master.try_clone()?)
    }

    /// what is typed at the program
    pub fn writer(&self) -> Result<File> {
        Ok(self.master.try_clone()?)
    }

    pub fn resize(&self, cols: u16, rows: u16) {
        unsafe { libc::ioctl(self.master.as_raw_fd(), libc::TIOCSWINSZ as _, &winsize(cols, rows)) };
    }
}

impl Drop for Pty {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
