//! starting kfk itself in the background (the closure below runs in the forked child, where coverage cannot see)
use crate::prelude::*;

fn detached(kh: &str, args: &[String], log: &str, stdin: Stdio) -> Result<Child> {
    fs::create_dir_all(format!("{kh}/log"))?;
    let f = fs::OpenOptions::new().create(true).append(true).open(format!("{kh}/log/{log}.log"))?;
    let mut c = Command::new(std::env::current_exe()?);
    c.args(args).stdin(stdin).stdout(f.try_clone()?).stderr(f);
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
