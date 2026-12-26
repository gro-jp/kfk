//! starting kfk itself in the background (the closure below runs in the forked child, where coverage cannot see)
use crate::prelude::*;

fn detached(kh: &str, args: &[String], log: &str, stdin: Stdio) -> Result<Child> {
    fs::create_dir_all(format!("{kh}/log"))?;
    let f = fs::OpenOptions::new().create(true).append(true).open(format!("{kh}/log/{log}.log"))?;
    let exe = std::env::current_exe()?;
    let mut c = Command::new(&exe);
    // (what kfk itself starts in the background is not an attempt's, whoever asked for it; and it is told what file
    // it is started from, as that file is now: a loop that looks later whether another kfk was installed goes by it)
    c.args(args).env_remove("KFK_ATTEMPT").env(STARTED_AS, seen(&exe).map(|file| file.told()).unwrap_or_default()).stdin(stdin).stdout(f.try_clone()?).stderr(f);
    unsafe {
        c.pre_exec(|| {
            libc::setsid();
            Ok(())
        });
    }
    Ok(c.spawn()?)
}

/// start this same binary in a session of its own, so it outlives whoever asked
pub fn spawn_detached(kh: &str, args: &[String], log: &str) -> Result<Child> {
    detached(kh, args, log, Stdio::null())
}

/// The same, held at a gate: the process waits, before it does anything, until the gate is opened (`open_gate`)
/// or whoever holds it is gone. A runner is started this way, so that its process id can be written into the
/// claim of its task before it looks whether the task is its own.
pub fn spawn_gated(kh: &str, args: &[String], log: &str) -> Result<Child> {
    detached(kh, args, log, Stdio::piped())
}

/// let a process started with `spawn_gated` go on
pub fn open_gate(p: &mut Child) {
    drop(p.stdin.take());
}

/// What `launch` started: its process id and, when it was started at a gate, the gate.
pub struct Launched {
    pub pid: i64,
    gate: Option<std::process::ChildStdin>,
}

impl Launched {
    /// let it go on (see `spawn_gated`); nothing to do when it was not started at a gate
    pub fn open_gate(&mut self) {
        drop(self.gate.take());
    }
}

/// Start this same binary so that it is nobody's: in a session of its own, like `spawn_detached`, and also with
/// no parent among the processes that asked for it.
///
/// A session of its own is not enough. Claude Code, when it ends, ends every process that its commands started,
/// however far down, and it finds them by who started whom. An exec loop that an orchestrator's `kfk exec` is
/// waiting for would go that way, with its runners and their agents, whenever the orchestrator's node is
/// restarted. So a short-lived `kfk _launch` in between starts the process, says its process id and leaves at
/// once: what it started has no parent left to be found through.
///
/// The price: whoever launched it cannot collect it, and watches it instead (`gone`).
pub fn launch(args: &[String], log: &str, gated: bool) -> Result<Launched> {
    let mut mid = Command::new(std::env::current_exe()?).arg("_launch").arg(log).args(args).stdin(if gated { Stdio::piped() } else { Stdio::null() }).stdout(Stdio::piped()).spawn()?;
    let gate = mid.stdin.take();
    let mut said = String::new();
    let read = std::io::Read::read_to_string(&mut mid.stdout.take().expect("its output is a pipe"), &mut said);
    let end = mid.wait()?; // collected whatever happened, so that it does not stay on the books
    read?;
    // a process id is a number above 1: anything else (nothing said, an error in words) is not one to watch
    match said.trim().parse::<i64>() {
        Ok(pid) if pid > 1 && end.success() => Ok(Launched { pid, gate }),
        _ => Err(anyhow!("kfk could not start its own `kfk {}` in the background ({end}); see the log, and `ps` for one that did start, before trying again", args.join(" "))),
    }
}

/// What `kfk _launch` does: start the process that was asked for, with this process's own input (the gate, if
/// there is one), and say its process id. It is not waited for: when this process ends, that one is nobody's.
pub fn launch_here(kh: &str, args: &[String], log: &str) -> Result<i64> {
    Ok(detached(kh, args, log, Stdio::inherit())?.id() as i64)
}

/// Wait until a process that is not ours to collect is gone. Where the system can be asked to say when that very
/// process exits (macOS: kqueue), it is: nothing is polled, and a process id that is given out again later is not
/// taken for it. Where it cannot, or the asking fails, the process id is looked at every quarter second. Not for
/// a child of the caller that has not been collected: it would count as there for ever.
pub fn gone(pid: i64) {
    if !exited(pid) {
        while alive(pid) {
            std::thread::sleep(Duration::from_millis(250));
        }
    }
}

/// whether the system was asked about the process and said that it has exited, or that it is not there
#[cfg(target_os = "macos")]
fn exited(pid: i64) -> bool {
    unsafe {
        let q = libc::kqueue();
        if q < 0 {
            return false;
        }
        let mut watch: libc::kevent = std::mem::zeroed();
        watch.ident = pid as usize;
        watch.filter = libc::EVFILT_PROC;
        watch.flags = libc::EV_ADD | libc::EV_ONESHOT;
        watch.fflags = libc::NOTE_EXIT;
        let mut said = libc::kevent(q, &watch, 1, std::ptr::null_mut(), 0, std::ptr::null()) == 0;
        // it cannot be watched when it is not there any more: then it is gone already
        let absent = !said && std::io::Error::last_os_error().raw_os_error() == Some(libc::ESRCH);
        if said {
            let mut exit: libc::kevent = std::mem::zeroed();
            while libc::kevent(q, std::ptr::null(), 0, &mut exit, 1, std::ptr::null()) < 0 {
                if std::io::Error::last_os_error().kind() != std::io::ErrorKind::Interrupted {
                    said = false;
                    break;
                }
            }
        }
        libc::close(q);
        said || absent
    }
}

#[cfg(not(target_os = "macos"))]
fn exited(_: i64) -> bool {
    false
}
