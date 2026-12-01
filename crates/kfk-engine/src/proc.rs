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

/// Ask a child to stop, with its process group and everything it has started; after `grace` seconds, make what is
/// left. An agent's tools run in sessions of their own, and once the agent is gone they are nobody's: so what the
/// child has started is looked for while the child can still be asked after.
///
/// A process that is asked to stop may start something yet: a shell runs its handler, which clears up after it.
/// What is started then is not asked to stop. It has what is left of the grace to do its work, and is made to stop
/// with the rest when the grace is over.
pub fn kill_group(p: &mut Child, grace: u64) {
    let pid = p.id() as i64;
    let seen = std::cell::RefCell::new(std::collections::BTreeSet::new());
    // (only while the child has not been collected: until then its process id is its own)
    let look = || seen.borrow_mut().extend(kfk_util::below(pid));
    let there = || seen.borrow().iter().filter(|c| kfk_util::started(c.0) == Some(c.1)).cloned().collect::<Vec<(i64, i64)>>();
    look();
    // each is asked once: the child's group as one, and what is in other groups by itself
    unsafe { libc::killpg(pid as i32, libc::SIGTERM) };
    there().iter().filter(|c| !matches!(kfk_util::process(c.0), kfk_util::Proc::Live(_, group) if group == pid)).for_each(|c| unsafe { libc::kill(c.0 as i32, libc::SIGTERM); });
    let (end, mut over) = (Instant::now() + Duration::from_secs(grace), false);
    while !(over && there().is_empty()) && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(100));
        over = over || matches!(p.try_wait(), Ok(Some(_)));
        if !over {
            look();
        }
    }
    if !matches!(p.try_wait(), Ok(Some(_))) {
        look();
        unsafe { libc::killpg(pid as i32, libc::SIGKILL) };
        let _ = p.wait();
    }
    there().iter().for_each(|c| unsafe { libc::kill(c.0 as i32, libc::SIGKILL); });
}
