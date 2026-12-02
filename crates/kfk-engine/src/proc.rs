//! child processes: waiting with a limit, stopping one with all it started; and being asked to stop oneself
use crate::prelude::*;
use std::sync::atomic::{AtomicBool, Ordering};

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

static ASKED: AtomicBool = AtomicBool::new(false);

extern "C" fn note_the_request(_: libc::c_int) {
    ASKED.store(true, Ordering::SeqCst);
}

/// From now on a request to stop (TERM) does not end this process at once: it is noted, and `asked` says so. What
/// this process starts afterwards is not affected: it ends on such a request as any process does.
pub fn heed() {
    let note: extern "C" fn(libc::c_int) = note_the_request;
    unsafe { libc::signal(libc::SIGTERM, note as libc::sighandler_t) };
}

/// this process has been asked to stop (see `heed`)
pub fn asked() -> bool {
    ASKED.load(Ordering::SeqCst)
}

/// how a wait for a child ended
#[derive(Debug, PartialEq)]
pub enum Waited {
    /// the child ended, with this exit status
    Ended(i32),
    /// its time ran out
    Late,
    /// this process was asked to stop (see `heed`)
    Asked,
}

/// Sleep for `secs`, or until `stop` says so: it is asked every second, and whether this process was asked to stop at
/// every tenth of one. True when it was stopped.
pub fn nap(secs: u64, stop: &dyn Fn() -> bool) -> bool {
    let end = Instant::now() + Duration::from_secs(secs);
    let mut tick = 0;
    while Instant::now() < end {
        if asked() || (tick % 10 == 0 && stop()) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(100));
        tick += 1;
    }
    false
}

/// wait for a child: until it ends, until `secs` have passed, or until this process is asked to stop
pub fn wait_heeding(p: &mut Child, secs: u64) -> Waited {
    let end = Instant::now() + Duration::from_secs(secs);
    loop {
        if let Ok(Some(st)) = p.try_wait() {
            return Waited::Ended(st.code().unwrap_or(-1));
        }
        if asked() {
            return Waited::Asked;
        }
        if Instant::now() >= end {
            return Waited::Late;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// This process was asked to stop while a child of its is at work. The request went to the child too (it is sent
/// to the whole process group). This process stays until the child has gone: while it is there, what the child
/// started can be found by who started whom, by whoever is stopping them. A child that is still there after ten
/// seconds was not asked, or does not heed it (this process alone was asked, by someone's `kill`): it is asked
/// here, with what it started, and after five more seconds made to stop.
pub fn hold(p: &mut Child) {
    if wait_timeout(p, 10).is_none() {
        kill_group(p, 5);
    }
}

/// Ask a child to stop, with its process group and everything it has started; after `grace` seconds, make what is
/// left. An agent's tools run in sessions of their own, and once the agent is gone they are nobody's: so what the
/// child has started is looked for while the child can still be asked after.
///
/// A process that is asked to stop may start something yet: a shell runs its handler, which clears up after it.
/// What is started then is not asked to stop. It has what is left of the grace to do its work, and is made to stop
/// with the rest when the grace is over.
///
/// A child that leads a process group is signalled with its group. One that is in a group which this process leads
/// (an attempt's agent and check are in the attempt's) is signalled by itself, and what has come into that group
/// since the child started is taken for the child's: so that what its starter has left behind there (a server put
/// in the background by a script that has ended) is stopped with it, as it is in a group of the child's own.
pub fn kill_group(p: &mut Child, grace: u64) {
    let (pid, me) = (p.id() as i64, std::process::id() as i64);
    // its process group, and when it started (one whose start cannot be told has nothing that came after it)
    let (group, born) = (unsafe { libc::getpgid(pid as i32) } as i64, kfk_util::started(pid).unwrap_or(i64::MAX));
    let leads = group == pid;
    let seen = std::cell::RefCell::new(std::collections::BTreeSet::new());
    // (only while the child has not been collected: until then its process id is its own)
    let look = || {
        seen.borrow_mut().extend(kfk_util::below(pid));
        if group == me {
            seen.borrow_mut().extend(kfk_util::grouped(me).into_iter().filter(|c| c.0 != pid && c.1 > born));
        }
    };
    let there = || seen.borrow().iter().filter(|c| kfk_util::started(c.0) == Some(c.1)).cloned().collect::<Vec<(i64, i64)>>();
    look();
    // each is asked once: the group as one, and what is in other groups by itself
    let signal = |sig: i32| unsafe { if leads { libc::killpg(pid as i32, sig) } else { libc::kill(pid as i32, sig) } };
    signal(libc::SIGTERM);
    there().iter().filter(|c| !(leads && unsafe { libc::getpgid(c.0 as i32) } as i64 == pid)).for_each(|c| unsafe { libc::kill(c.0 as i32, libc::SIGTERM); });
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
        signal(libc::SIGKILL);
        let _ = p.wait();
    }
    there().iter().for_each(|c| unsafe { libc::kill(c.0 as i32, libc::SIGKILL); });
}
