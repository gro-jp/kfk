#![allow(dead_code, unused_imports)]
pub use kfk_engine::*;
pub use kfk_store::{Store, Task};
pub use kfk_token::{FileVault, Vault};
pub use kfk_usage::{Win, Wins, LOGIN};
pub use kfk_util::now;
pub use std::fs;
pub use std::os::unix::fs::PermissionsExt;
pub use std::sync::Mutex;
pub static ENV: Mutex<()> = Mutex::new(()); // KFK_CLAUDE is process-wide

/// One test at a time uses what is process-wide. A test that failed while it held this does not fail the others.
pub fn env_lock() -> std::sync::MutexGuard<'static, ()> {
    ENV.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// An attempt is a process of its own, which the task's runner starts: in the product, `kfk _attempt <run>`. Here it
/// is this test binary run again, as `attempt_process` below; this says so to `run_task` and `start_attempt`.
pub fn attempts_are_this_binary() {
    let me = std::env::current_exe().unwrap();
    std::env::set_var("KFK_ATTEMPT_CMD", [me.to_str().unwrap(), "--exact", "common::attempt_process", "--nocapture", "kfk-attempt-of"].join("\x1f"));
}

/// The process that is one attempt (see `attempts_are_this_binary`). In an ordinary run of the tests it does nothing.
#[test]
fn attempt_process() {
    let args: Vec<String> = std::env::args().collect();
    let (Some(at), Ok(home)) = (args.iter().position(|a| a == "kfk-attempt-of"), std::env::var("KFK_ATTEMPT_HOME")) else { return };
    let s = Store::open(&home).unwrap();
    std::process::exit(guard(&s, &vault(&s), args[at + 1].parse().unwrap()));
}

/// What one test needs as a process of its own: a stop of an attempt by a process that is itself below what it
/// stops, as an agent's tool is that runs `kfk task pause --stop` on the agent's own ticket. It takes its parent
/// for the attempt's process on record, in a session of its own (as an agent's tools are), stops it, and says in
/// the file it is given that it is still there afterwards. In an ordinary run of the tests it does nothing.
#[test]
fn stopper_below() {
    // (two keys, as `attempt_process` has: the argument, and where to say that it is still there)
    let (true, Ok(said)) = (std::env::args().any(|a| a == "kfk-stop-from-below"), std::env::var("KFK_STOP_FROM_BELOW")) else { return };
    // (what it found is written down first: should this process not be there afterwards, the test can say why)
    let (above, apart) = unsafe { (libc::getppid() as i64, libc::setsid() > 0) };
    fs::write(format!("{said}.began"), format!("stopper {} below {above}, in a session of its own: {apart}", std::process::id())).unwrap();
    if !apart || above <= 1 {
        std::process::exit(1);
    }
    let still = stop_groups(&[kfk_store::Left { run: 0, pid: above, start: kfk_util::started(above), runner: None, runner_start: None, work: None }], 5);
    // (put in place whole: the test reads it as soon as it is there)
    fs::write(format!("{said}.part"), format!("survived {still:?}")).unwrap();
    fs::rename(format!("{said}.part"), said).unwrap();
    std::process::exit(0);
}

/// wait (up to two minutes: the machine may be busy) until `f` holds
pub fn until(what: &str, f: impl Fn() -> bool) {
    let end = std::time::Instant::now() + std::time::Duration::from_secs(120);
    while !f() {
        assert!(std::time::Instant::now() < end, "never happened: {what}");
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

/// Writes the file that something a test started is waiting for, when the test is over, whatever became of it: so
/// that nothing of a test that failed waits for ever.
pub struct LetGo(pub String);
impl Drop for LetGo {
    fn drop(&mut self) {
        let _ = fs::write(&self.0, "");
    }
}

/// a fake `claude`: writes out.txt as the prompt asks, commits, prints a stream
pub fn fake(dir: &str, body: &str) -> String {
    attempts_are_this_binary();
    let p = format!("{dir}/fake-claude-{}", uuid::Uuid::new_v4());
    fs::write(&p, format!("#!/bin/bash\np=$(cat)\n{body}\n")).unwrap();
    fs::set_permissions(&p, fs::Permissions::from_mode(0o755)).unwrap();
    p
}
pub const GOOD: &str = r#"if echo "$p" | grep -q FLAKY && ! echo "$p" | grep -q 'previous attempt'; then echo wrong > out.txt; else echo good > out.txt; fi
git add -A >/dev/null 2>&1; git -c user.email=t@t -c user.name=t commit -qm agent >/dev/null 2>&1
echo '{"type":"rate_limit_event","rate_limit_info":{"status":"allowed","rateLimitType":"seven_day","utilization":0.2,"resetsAt":1999999999}}'
echo '{"type":"result","is_error":false,"num_turns":2,"total_cost_usd":0.01,"result":"did it","usage":{"input_tokens":10,"cache_creation_input_tokens":100,"cache_read_input_tokens":1000,"output_tokens":50}}'"#;
pub const LIMITED: &str = r#"if [ "$CLAUDE_CODE_OAUTH_TOKEN" = tok0 ]; then echo '{"type":"result","is_error":true,"result":"Claude usage limit reached"}'; exit 1; fi
echo good > out.txt; echo '{"type":"result","is_error":false,"result":"ok","usage":{}}'"#;

pub fn task(s: &Store, title: &str, spec: &str, chk: &str, repo: &str) -> Task {
    let id = s.add_task(&Task { title: title.into(), spec: spec.into(), dod: "d".into(), chk: chk.into(), class: "impl".into(), repo: repo.into(), ..Default::default() }).unwrap();
    s.task(id).unwrap()
}
pub fn vault(s: &Store) -> FileVault {
    FileVault(format!("{}/tok.json", s.kh))
}
pub fn repo(s: &Store) -> String {
    let r = format!("{}/repo", s.kh);
    fs::create_dir_all(&r).unwrap();
    assert!(git(&r, &["init", "-q"]).0);
    assert!(git(&r, &["-c", "user.email=t@t", "-c", "user.name=t", "commit", "-q", "--allow-empty", "-m", "init"]).0);
    r
}

/// this process, as the runner of the tasks a test takes
pub fn me() -> i64 {
    std::process::id() as i64
}

/// A runner's part of the protocol, in a shell: wait at the gate, then give `verdict` on the task if the task is
/// this process's own. What `exec_stream` is given in place of a real runner. Other endings: `""` dies without a
/// verdict; `"-"` leaves quietly without one; `"<verdict>!"` gives its verdict and then ends badly;
/// `"slow:<verdict>"` takes a moment over it.
pub fn stand_in(kh: &str, id: i64, verdict: &str) -> anyhow::Result<std::process::Child> {
    let word = |v: &str| format!("sqlite3 -cmd '.timeout 60000' '{kh}/kfk.db' \"update tasks set status='{v}', runner=null where id={id} and status='running' and runner=$$\" > /dev/null");
    let then = match verdict {
        "" => "exit 1".to_string(),
        "-" => "exit 0".to_string(),
        v if v.ends_with('!') => format!("{}; exit 1", word(v.trim_end_matches('!'))),
        v if v.starts_with("slow:") => format!("sleep 0.4; {}", word(&v[5..])),
        v => word(v),
    };
    Ok(std::process::Command::new("sh").args(["-c", &format!("cat > /dev/null; {then}")]).stdin(std::process::Stdio::piped()).spawn()?)
}
