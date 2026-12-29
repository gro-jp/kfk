use anyhow::{bail, Result};
use chrono::TimeZone;

mod calendar;
mod dir;
pub use calendar::*;
pub use dir::*;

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

/// An amount in US dollars, as it is said: `$20`, `$4.10`; one below a cent as `under $0.01`.
pub fn dollars(usd: f64) -> String {
    match usd {
        x if x > 0.0 && x < 0.01 => "under $0.01".to_string(),
        x if x.fract() == 0.0 => format!("${x:.0}"),
        x => format!("${x:.2}"),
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

/// The moment an RFC 3339 timestamp names (`2026-11-22T10:00:00.123Z`, as Claude's transcripts write them), in
/// seconds since the epoch; `None` when it is not one.
pub fn epoch(ts: &str) -> Option<f64> {
    chrono::DateTime::parse_from_rfc3339(ts).ok().map(|d| d.timestamp_millis() as f64 / 1000.0)
}

pub fn until(ts: Option<f64>) -> String {
    ts.map(|t| stamp(t, "%a %H:%M")).unwrap_or_else(|| "-".into())
}

/// When a limit resets, as Claude Code writes it on a screen: "1:24pm (Asia/Tokyo)", "Dec 9 at 6pm", and "Jan 3, 2027 at
/// 6:18am" when that is another year. In seconds since the epoch, by this machine's clock: the zone that it names is the
/// one it runs in, and a session of kfk's runs here. `None` when it cannot be read, or is no time in the week and a day
/// to come (no window of an account is longer than a week). A time with no date is the next one, unless that is almost a
/// day away: it has just passed then.
pub fn reset_at(said: &str, now: f64) -> Option<f64> {
    let said = said.split(['(', '.']).next()?.replace(',', " ").to_lowercase();
    let words: Vec<&str> = said.split_whitespace().filter(|w| *w != "at").collect();
    let (clock, date) = words.split_last()?;
    let (hour, half) = clock.split_at_checked(clock.len().checked_sub(2)?)?;
    let minutes = if hour.contains(':') { "" } else { ":00" };
    let time = chrono::NaiveTime::parse_from_str(&format!("{hour}{minutes} {half}"), "%I:%M %p").ok()?;
    let today = chrono::Local.timestamp_opt(now as i64, 0).single()?.date_naive();
    let day = |year: i32, date: &[&str]| chrono::NaiveDate::parse_from_str(&format!("{year} {}", date.join(" ")), "%Y %b %d").ok();
    let year = chrono::Datelike::year(&today);
    let (days, most) = match date {
        [] => (vec![Some(today), today.succ_opt()], 23.0 * 3600.0),
        [_, _] => (vec![day(year, date), day(year + 1, date)], 8.0 * 86400.0),
        [month, of, year] => (vec![day(year.parse().ok()?, &[month, of])], 8.0 * 86400.0),
        _ => return None,
    };
    let at = |d: chrono::NaiveDate| chrono::Local.from_local_datetime(&d.and_time(time)).earliest().map(|t| t.timestamp() as f64);
    days.into_iter().flatten().filter_map(at).find(|t| *t > now).filter(|t| t - now <= most)
}

/// slots are numbered from 0 to this
pub const LAST_SLOT: i64 = 99;

/// The next free slot: the lowest that holds no account (`taken` are those that do). A slot without an account
/// that holds a token all the same is not free: the token is some other data home's, or what a removed data home
/// left, and it is not this function's to write over. Those slots are passed over and returned with the answer.
/// `None` when no slot is free. (The question is taken as `&dyn`: one function whoever asks, so that its lines are
/// counted together by the coverage gate, which counts every instance of a generic function by itself.)
pub fn next_free(taken: &[i64], holds_token: &dyn Fn(i64) -> bool) -> (Option<i64>, Vec<i64>) {
    let mut passed = vec![];
    for slot in (0..=LAST_SLOT).filter(|s| !taken.contains(s)) {
        if !holds_token(slot) {
            return (Some(slot), passed);
        }
        passed.push(slot);
    }
    (None, passed)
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
        if a > b || b > LAST_SLOT {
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
    /// a live process of another user: whatever kfk recorded under this id, it is not that
    Others,
    /// There, and nothing more can be told: a sandbox that does not let one ask, or a system other than macOS
    /// (where only the process id can be asked after).
    Hidden,
}

#[cfg(target_os = "macos")]
fn told_of(pid: i64) -> Option<libc::proc_bsdinfo> {
    let mut b: libc::proc_bsdinfo = unsafe { std::mem::zeroed() };
    let size = std::mem::size_of::<libc::proc_bsdinfo>() as i32;
    let in_range = pid > 0 && pid <= i32::MAX as i64;
    (in_range && unsafe { libc::proc_pidinfo(pid as i32, libc::PROC_PIDTBSDINFO, 0, &mut b as *mut libc::proc_bsdinfo as *mut libc::c_void, size) } == size).then_some(b)
}

/// The process that started this one has ended, and the system looks after it now. False where that cannot be told
/// (see `process`).
#[cfg(target_os = "macos")]
pub fn left_over(pid: i64) -> bool {
    told_of(pid).is_some_and(|b| b.pbi_ppid == 1)
}

#[cfg(not(target_os = "macos"))]
pub fn left_over(_: i64) -> bool {
    false
}

/// Ask the system about a process id. A process id is given out again once its process has ended; a process id
/// together with its start is not, so the two name one process for good.
#[cfg(target_os = "macos")]
pub fn process(pid: i64) -> Proc {
    let in_range = pid > 0 && pid <= i32::MAX as i64;
    if let Some(b) = told_of(pid) {
        return Proc::Live(b.pbi_start_tvsec as i64 * 1_000_000 + b.pbi_start_tvusec as i64, b.pbi_pgid as i64);
    }
    // Why not, said before anything else is asked: of a process that is not there, and of one that has ended and
    // only waits to be collected, the system says there is none; of one it will not describe, that it may not.
    if !in_range || std::io::Error::last_os_error().raw_os_error() != Some(libc::EPERM) || !alive(pid) {
        return Proc::Gone;
    }
    // whose it is can still be told
    let mut short: libc::proc_bsdshortinfo = unsafe { std::mem::zeroed() };
    let size = std::mem::size_of::<libc::proc_bsdshortinfo>() as i32;
    let told = unsafe { libc::proc_pidinfo(pid as i32, libc::PROC_PIDT_SHORTBSDINFO, 0, &mut short as *mut libc::proc_bsdshortinfo as *mut libc::c_void, size) } == size;
    if told && short.pbsi_uid != unsafe { libc::getuid() } { Proc::Others } else { Proc::Hidden }
}

#[cfg(not(target_os = "macos"))]
pub fn process(pid: i64) -> Proc {
    if alive(pid) { Proc::Hidden } else { Proc::Gone }
}

/// When the machine was started, in microseconds since 1970, where the system says it (macOS). A process on record
/// that started before then did not outlive a restart of the machine.
#[cfg(target_os = "macos")]
pub fn booted() -> Option<i64> {
    let mut at: libc::timeval = unsafe { std::mem::zeroed() };
    let mut size = std::mem::size_of::<libc::timeval>();
    let rc = unsafe { libc::sysctlbyname(c"kern.boottime".as_ptr(), &mut at as *mut libc::timeval as *mut libc::c_void, &mut size, std::ptr::null_mut(), 0) };
    (rc == 0 && at.tv_sec > 0).then(|| at.tv_sec as i64 * 1_000_000 + at.tv_usec as i64)
}

#[cfg(not(target_os = "macos"))]
pub fn booted() -> Option<i64> {
    None
}

/// when the process started, where that can be told (see `process`)
pub fn started(pid: i64) -> Option<i64> {
    match process(pid) {
        Proc::Live(at, _) => Some(at),
        _ => None,
    }
}

/// A process that kfk started under this id, at `start` if that is on record, is still there. Another user's
/// process under that id is not it. Where the start is not on record (recorded by a kfk before v0.0.8), or the
/// system will not say when the process under that id started, the process id alone has to do, as it did then:
/// better a dead process taken for alive than a live one for dead.
pub fn alive_as(pid: i64, start: Option<i64>) -> bool {
    match (start, process(pid)) {
        (Some(at), Proc::Live(now, _)) => now == at,
        (None, Proc::Live(..)) | (_, Proc::Hidden) => true,
        (_, Proc::Gone) | (_, Proc::Others) => false,
    }
}

/// Everything a live process has started that is still there, however far down: each with when it started. What
/// has been handed to the system since (its starter ended) is not among them. Empty on systems other than macOS.
#[cfg(target_os = "macos")]
pub fn below(pid: i64) -> Vec<(i64, i64)> {
    let mut pids = vec![0i32; 4096];
    let n = if pid > 1 && pid <= i32::MAX as i64 { unsafe { libc::proc_listchildpids(pid as i32, pids.as_mut_ptr() as *mut libc::c_void, (pids.len() * std::mem::size_of::<i32>()) as i32) } } else { 0 };
    pids.truncate(n.max(0) as usize);
    pids.into_iter().filter(|p| *p > 1).flat_map(|p| started(p as i64).map(|at| (p as i64, at)).into_iter().chain(below(p as i64))).collect()
}

#[cfg(not(target_os = "macos"))]
pub fn below(_: i64) -> Vec<(i64, i64)> {
    vec![]
}

/// The live processes of a process group, each with when it started: also those whose starter has ended, which
/// `below` does not find. Empty on systems other than macOS.
#[cfg(target_os = "macos")]
pub fn grouped(group: i64) -> Vec<(i64, i64)> {
    let mut pids = vec![0i32; 4096];
    let n = if group > 1 && group <= i32::MAX as i64 { unsafe { libc::proc_listpgrppids(group as i32, pids.as_mut_ptr() as *mut libc::c_void, (pids.len() * std::mem::size_of::<i32>()) as i32) } } else { 0 };
    pids.truncate(n.max(0) as usize);
    pids.into_iter().filter(|p| *p > 1).filter_map(|p| started(p as i64).map(|at| (p as i64, at))).collect()
}

#[cfg(not(target_os = "macos"))]
pub fn grouped(_: i64) -> Vec<(i64, i64)> {
    vec![]
}

/// A live process of this user that has a certain variable in its environment.
#[derive(Debug, Clone, PartialEq)]
pub struct Carrier {
    pub pid: i64,
    /// when it started
    pub start: i64,
    /// the variable's value
    pub value: String,
    /// its command line, as far as the first 200 characters
    pub command: String,
}

/// Every live process of this user that has the variable `name` in its environment. A process hands its
/// environment on to what it starts, whatever session or group that ends up in and whoever its parent is by now:
/// so a value that only one process was given finds what that process started.
///
/// Not all of it. The system's own `ps` is asked, and macOS shows nobody the environment of a program that comes
/// with it: `/bin/sh`, `/bin/bash`, `/bin/zsh` and every script they run, `sleep`, `tail`, `perl`. Nor of a
/// process that wiped its environment or rewrote its title. What is found: an agent, an interpreter or a shell that
/// was installed, a server, a build tool. `None` when `ps` could not be asked (it did not start, or took more than
/// ten seconds); always `None` on systems other than macOS.
#[cfg(target_os = "macos")]
pub fn carrying(name: &str) -> Option<Vec<Carrier>> {
    let before = (now() * 1e6) as i64;
    let ps = |how: &str| listed("/bin/ps", &[how, "-o", "pid=", "-o", "command="], 10);
    let (plain, with_env) = (ps("-axww")?, ps("-axEww")?);
    // one that started after the listings were asked for was not in them: its id belonged to another process then
    Some(carried(&plain, &with_env, name).into_iter().filter_map(|(pid, value, command)| started(pid).filter(|at| *at < before).map(|start| Carrier { pid, start, value, command })).collect())
}

#[cfg(not(target_os = "macos"))]
pub fn carrying(_: &str) -> Option<Vec<Carrier>> {
    None
}

/// What a program prints, if it ends well within `secs` seconds; one that takes longer is ended, and nothing of what
/// it said is used. Nor is it waited for longer than a second after the program has ended: something it started
/// may still hold its output open.
pub fn listed(program: &str, args: &[&str], secs: u64) -> Option<String> {
    said(std::process::Command::new(program).args(args).stderr(std::process::Stdio::null()), secs)
}

/// The same of a command that is made already, with its arguments, its environment and the place its errors go
/// to: it is given no input, and what it prints is read.
pub fn said(command: &mut std::process::Command, secs: u64) -> Option<String> {
    let heard = match heard(command, std::time::Duration::from_secs(secs)).ok()? {
        Ok(heard) => heard,
        Err(mut late) => {
            let _ = late.kill();
            let _ = late.wait();
            return None;
        }
    };
    (heard.whole && heard.status.success()).then(|| String::from_utf8_lossy(&heard.out).into_owned())
}

/// How a command ended that was given a limit (`heard`), and what it printed.
pub struct Heard {
    pub status: std::process::ExitStatus,
    pub out: Vec<u8>,
    /// empty where its errors were not to be read (`Command::stderr`)
    pub err: Vec<u8>,
    /// what it printed was read to the end: nothing that it left behind holds that open
    pub whole: bool,
}

/// Run a command, with no input, for `limit` at the longest: one that has not ended by then is handed back as it is
/// (`Err`), for the caller to end or to wait for, and nothing it prints is read any more. What it printed is not
/// waited for after its end: another process can hold that open for as long as it likes. The outer error: it could not
/// be run.
pub fn heard(command: &mut std::process::Command, limit: std::time::Duration) -> std::io::Result<Result<Heard, std::process::Child>> {
    use std::process::Stdio;
    use std::time::{Duration, Instant};
    let mut it = command.stdin(Stdio::null()).stdout(Stdio::piped()).spawn()?;
    let mut pipes = [it.stdout.take().map(std::os::fd::OwnedFd::from), it.stderr.take().map(std::os::fd::OwnedFd::from)].map(|end| end.map(at_once));
    let mut read = [vec![], vec![]];
    let (mut end, mut ended) = (Instant::now() + limit, None);
    loop {
        for (pipe, text) in pipes.iter_mut().zip(&mut read) {
            if pipe.as_mut().is_some_and(|pipe| at_its_end(pipe, text)) {
                *pipe = None;
            }
        }
        let whole = pipes.iter().all(Option::is_none);
        match ended {
            Some(status) if whole || Instant::now() >= end => {
                let [out, err] = read;
                return Ok(Ok(Heard { status, out, err, whole }));
            }
            Some(_) => {}
            None => {
                ended = it.try_wait()?;
                if ended.is_some() {
                    // (what it printed last is still in the pipe)
                    end = Instant::now() + Duration::from_secs(1);
                    continue;
                }
                if Instant::now() >= end {
                    return Ok(Err(it));
                }
            }
        }
        std::thread::sleep(Duration::from_millis(3));
    }
}

/// this end of a pipe, read without waiting for what is not there yet
fn at_once(end: std::os::fd::OwnedFd) -> std::fs::File {
    use std::os::fd::AsRawFd;
    unsafe { libc::fcntl(end.as_raw_fd(), libc::F_SETFL, libc::O_NONBLOCK) };
    end.into()
}

/// Read what is there now; true at the end of it.
fn at_its_end(pipe: &mut std::fs::File, text: &mut Vec<u8>) -> bool {
    match std::io::Read::read_to_end(pipe, text) {
        Err(e) => e.kind() != std::io::ErrorKind::WouldBlock,
        Ok(_) => true,
    }
}

/// From two listings of `ps`, one of command lines alone and one with each process's environment after its command
/// line: the processes that have the variable `name` in their environment (not merely in an argument), each with
/// the value and the start of its command line.
pub fn carried(plain: &str, with_env: &str, name: &str) -> Vec<(i64, String, String)> {
    let split = |line: &str| line.trim_start().split_once(' ').and_then(|(pid, rest)| Some((pid.parse::<i64>().ok()?, rest.to_string())));
    let commands: std::collections::HashMap<i64, String> = plain.lines().filter_map(split).collect();
    let key = format!(" {name}=");
    let one = |line: &str| {
        let (pid, all) = split(line)?;
        let command = commands.get(&pid)?;
        // what follows the command line is the environment; a process that is another by now does not fit
        let value = all.strip_prefix(command.as_str())?.split_once(&key)?.1.split(' ').next().unwrap_or_default().to_string();
        Some((pid, value, command.chars().take(200).collect()))
    };
    with_env.lines().filter_map(one).collect()
}

/// input-token equivalents: cache write 1.25x, cache read 0.1x, output 5x
pub fn weighted(input: i64, cw: i64, cr: i64, out: i64) -> i64 {
    (input as f64 + 1.25 * cw as f64 + 0.1 * cr as f64 + 5.0 * out as f64) as i64
}

/// a word of a command that is shown to be run: in quotes where a shell would not take it as it is
pub fn word(s: &str) -> String {
    let plain = !s.is_empty() && s.chars().all(|c| c.is_alphanumeric() || "/._-".contains(c));
    if plain { s.to_string() } else { format!("'{}'", s.replace('\'', "'\\''")) }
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
