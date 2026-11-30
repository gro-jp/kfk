//! child processes: waiting with a limit, stopping a group
use crate::prelude::*;

pub fn wait_timeout(p: &mut Child, secs: u64) -> Option<i32> {
    let end = Instant::now() + Duration::from_secs(secs);
    loop {
        if let Ok(Some(st)) = p.try_wait() {
            return Some(st.code().unwrap_or(-1));
        }
        if Instant::now() >= end {
            return None;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Ask a child to stop, with its process group and everything it has started; after `grace` seconds, make them.
/// What it has started is looked up first, while the child can still be asked after: an agent's tools run in
/// sessions of their own, and once the agent is gone they are nobody's.
pub fn kill_group(p: &mut Child, grace: u64) {
    let below = kfk_util::below(p.id() as i64);
    let each = |sig: i32| below.iter().filter(|c| kfk_util::started(c.0) == Some(c.1)).for_each(|c| unsafe { libc::kill(c.0 as i32, sig); });
    unsafe { libc::killpg(p.id() as i32, libc::SIGTERM) };
    each(libc::SIGTERM);
    if wait_timeout(p, grace).is_none() {
        unsafe { libc::killpg(p.id() as i32, libc::SIGKILL) };
        let _ = p.wait();
    }
    each(libc::SIGKILL);
}
