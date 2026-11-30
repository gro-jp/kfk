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

/// ask the child's process group to stop; after `grace` seconds, make it; and leave nothing of the group behind
pub fn kill_group(p: &mut Child, grace: u64) {
    unsafe { libc::killpg(p.id() as i32, libc::SIGTERM) };
    if wait_timeout(p, grace).is_none() {
        unsafe { libc::killpg(p.id() as i32, libc::SIGKILL) };
        let _ = p.wait();
    }
    sweep(p.id() as i64, 2);
}

/// Stop what is left of a child's process group after the child itself has ended and been collected: what it
/// started in the background and did not wait for. It is asked, and after `grace` seconds made. The caller started
/// the child a moment ago, so the group is the child's and nobody else's. True when something was there.
pub fn sweep(group: i64, grace: u64) -> bool {
    let there = || !kfk_util::group(group).is_empty();
    let gone_within = |secs: u64| {
        let end = Instant::now() + Duration::from_secs(secs);
        while there() && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(50));
        }
        !there()
    };
    if !there() {
        return false;
    }
    unsafe { libc::killpg(group as i32, libc::SIGTERM) };
    if !gone_within(grace) {
        unsafe { libc::killpg(group as i32, libc::SIGKILL) };
        gone_within(2);
    }
    true
}
