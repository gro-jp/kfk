use anyhow::{bail, Result};
use chrono::TimeZone;

pub fn now() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0)
}

pub fn ktok(n: i64) -> String {
    if n >= 1_000_000 {
        format!("{:.1}M", n as f64 / 1e6)
    } else if n >= 1000 {
        format!("{}k", n / 1000)
    } else {
        n.to_string()
    }
}

pub fn ago(ts: Option<f64>, now: f64) -> String {
    let Some(ts) = ts else { return "-".into() };
    let s = (now - ts).max(0.0) as i64;
    for (n, u) in [(86400, "d"), (3600, "h"), (60, "m")] {
        if s >= n {
            return format!("{}{}", s / n, u);
        }
    }
    format!("{s}s")
}

pub fn stamp(ts: f64, f: &str) -> String {
    chrono::Local.timestamp_opt(ts as i64, 0).single().map(|d| d.format(f).to_string()).unwrap_or_else(|| "-".into())
}

pub fn until(ts: Option<f64>) -> String {
    ts.map(|t| stamp(t, "%a %H:%M")).unwrap_or_else(|| "-".into())
}

/// one slot, a list (3,12) or a range (10-20)
pub fn parse_slots(s: &str) -> Result<Vec<i64>> {
    let mut out = vec![];
    for part in s.split(',') {
        let part = part.trim();
        let (a, b) = match part.split_once('-') {
            Some((a, b)) => (a, b),
            None => (part, part),
        };
        let (Ok(a), Ok(b)) = (a.parse::<i64>(), b.parse::<i64>()) else { bail!("{s:?} is not a slot, a list (3,12) or a range (10-20)") };
        if a > b || b > 99 {
            bail!("slots are 0-99, a range goes upward: {s:?}");
        }
        out.extend(a..=b);
    }
    Ok(out)
}

pub fn alive(pid: i64) -> bool {
    if pid <= 0 {
        return false;
    }
    let r = unsafe { libc::kill(pid as i32, 0) };
    r == 0 || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
}

/// What the system says of a process id.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Proc {
    /// a live process of this user: when it started (microseconds since 1970) and its process group
    Live(i64, i64),
    /// no such process; or one that has ended and only waits to be collected
    Gone,
    /// There, but nothing more can be told: another user's process, a sandbox that does not let one ask, or a
    /// system other than macOS (where only the process id can be asked after).
    Hidden,
}

/// Ask the system about a process id. A process id is given out again once its process has ended; a process id
/// together with its start is not, so the two name one process for good.
#[cfg(target_os = "macos")]
pub fn process(pid: i64) -> Proc {
    let mut b: libc::proc_bsdinfo = unsafe { std::mem::zeroed() };
    let size = std::mem::size_of::<libc::proc_bsdinfo>() as i32;
    let n = if pid > 0 { unsafe { libc::proc_pidinfo(pid as i32, libc::PROC_PIDTBSDINFO, 0, &mut b as *mut libc::proc_bsdinfo as *mut libc::c_void, size) } } else { 0 };
    // why not, said before anything else is asked: of a process that has ended the system says it is not there
    let refused = n != size && std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM);
    match (n == size, refused && alive(pid)) {
        (true, _) => Proc::Live(b.pbi_start_tvsec as i64 * 1_000_000 + b.pbi_start_tvusec as i64, b.pbi_pgid as i64),
        (false, true) => Proc::Hidden,
        _ => Proc::Gone,
    }
}

#[cfg(not(target_os = "macos"))]
pub fn process(pid: i64) -> Proc {
    if alive(pid) { Proc::Hidden } else { Proc::Gone }
}

/// when the process started, where that can be told (see `process`)
pub fn started(pid: i64) -> Option<i64> {
    match process(pid) {
        Proc::Live(at, _) => Some(at),
        _ => None,
    }
}

/// The process with this id that started at `start` is still there. Where its start is not on record (it was
/// recorded by a kfk before v0.0.8), or the system will not say when the process under that id started, the
/// process id alone has to do, as it did then: better a dead process taken for alive than a live one for dead.
pub fn alive_as(pid: i64, start: Option<i64>) -> bool {
    match (start, process(pid)) {
        (Some(at), Proc::Live(now, _)) => now == at,
        (None, Proc::Live(..)) | (_, Proc::Hidden) => alive(pid),
        (_, Proc::Gone) => false,
    }
}

/// Every live process of this user that has the variable `name` in its environment: its process id, when it
/// started, and the value. A process hands its environment on to what it starts, whatever session or group that
/// ends up in and whoever its parent is by now: so a value that only one process was given finds everything that
/// process started, as long as none of it wiped its environment.
///
/// The system's own `ps` is asked. One limit is the system's: of a program that comes with macOS (`/bin/sh`,
/// `sleep`, `tail`) the environment is shown to nobody, so such a process is not found this way (see `below` for
/// what is found by who started whom). Everything else is: an agent, an interpreter, a server, a build tool. Empty
/// where `ps` cannot be run, and on systems other than macOS.
#[cfg(target_os = "macos")]
pub fn carrying(name: &str) -> Vec<(i64, i64, String)> {
    let listing = std::process::Command::new("/bin/ps").args(["-axEww", "-o", "pid=", "-o", "command="]).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    // its start is asked for after it was listed: an id that changed hands since is another process, with another start
    carried(&listing, name).into_iter().filter_map(|(pid, value)| started(pid).map(|at| (pid, at, value))).collect()
}

#[cfg(not(target_os = "macos"))]
pub fn carrying(_: &str) -> Vec<(i64, i64, String)> {
    vec![]
}

/// Everything a live process has started that is still there, however far down: each with when it started. What
/// has been handed to the system since (its starter ended) is not among them; that is what `carrying` is for.
/// Empty on systems other than macOS.
#[cfg(target_os = "macos")]
pub fn below(pid: i64) -> Vec<(i64, i64)> {
    let mut pids = vec![0i32; 4096];
    let n = unsafe { libc::proc_listchildpids(pid as i32, pids.as_mut_ptr() as *mut libc::c_void, (pids.len() * std::mem::size_of::<i32>()) as i32) };
    pids.truncate(n.max(0) as usize);
    pids.into_iter().filter(|p| *p > 1).flat_map(|p| started(p as i64).map(|at| (p as i64, at)).into_iter().chain(below(p as i64))).collect()
}

#[cfg(not(target_os = "macos"))]
pub fn below(_: i64) -> Vec<(i64, i64)> {
    vec![]
}

/// From what `ps` lists (one process a line: its id, its command line, then its environment): the processes that
/// have the variable `name`, each with the value.
pub fn carried(listing: &str, name: &str) -> Vec<(i64, String)> {
    let key = format!(" {name}=");
    let one = |line: &str| {
        let (pid, rest) = line.trim_start().split_once(' ')?;
        let value = rest.split_once(&key)?.1.split(' ').next().unwrap_or_default();
        Some((pid.parse().ok()?, value.to_string()))
    };
    listing.lines().filter_map(one).collect()
}

/// input-token equivalents: cache write 1.25x, cache read 0.1x, output 5x
pub fn weighted(input: i64, cw: i64, cr: i64, out: i64) -> i64 {
    (input as f64 + 1.25 * cw as f64 + 0.1 * cr as f64 + 5.0 * out as f64) as i64
}

pub fn table(head: &[&str], rows: &[Vec<String>]) -> String {
    let mut w: Vec<usize> = head.iter().map(|h| h.chars().count()).collect();
    for r in rows {
        for (i, x) in r.iter().enumerate() {
            w[i] = w[i].max(x.chars().count());
        }
    }
    let line = |r: Vec<&str>| {
        let s: Vec<String> = r.iter().enumerate().map(|(i, x)| format!("{:<1$}", x, w[i])).collect();
        s.join("  ").trim_end().to_string()
    };
    let mut out = vec![line(head.to_vec())];
    out.extend(rows.iter().map(|r| line(r.iter().map(|s| s.as_str()).collect())));
    out.join("\n")
}

pub fn tail_lines(s: &str, n: usize, max: usize) -> String {
    let l: Vec<&str> = s.lines().collect();
    let t = l[l.len().saturating_sub(n)..].join("\n");
    let cut = t.len().saturating_sub(max);
    let cut = (cut..=t.len()).find(|i| t.is_char_boundary(*i)).unwrap_or(t.len());
    t[cut..].to_string()
}

/// Where kfk keeps its data: `$KFK_HOME`, else the directory named in the pointer file the installer wrote
/// (`<config dir>/kfk/home`), else `~/.kfk`. Empty values count as absent.
pub fn resolve_home(env: Option<&str>, pointer: Option<&str>, user_home: &str) -> String {
    let pick = |x: Option<&str>| x.map(str::trim).filter(|v| !v.is_empty()).map(String::from);
    pick(env).or_else(|| pick(pointer)).unwrap_or_else(|| format!("{user_home}/.kfk"))
}

/// the pointer file: `$XDG_CONFIG_HOME/kfk/home`, else `~/.config/kfk/home`
pub fn home_pointer(xdg: Option<&str>, user_home: &str) -> String {
    match xdg.map(str::trim).filter(|v| !v.is_empty()) {
        Some(x) => format!("{x}/kfk/home"),
        None => format!("{user_home}/.config/kfk/home"),
    }
}
