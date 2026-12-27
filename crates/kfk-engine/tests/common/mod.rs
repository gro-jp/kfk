#![allow(dead_code, unused_imports)]
pub use kfk_engine::*;
pub use kfk_store::{Store, Task};
pub use kfk_token::{FileVault, Token, Vault};
pub use kfk_usage::{Win, Wins, LOGIN};
pub use kfk_util::now;
pub use std::fs;
pub use std::os::unix::fs::PermissionsExt;
pub use std::sync::Mutex;
pub static ENV: Mutex<()> = Mutex::new(()); // KFK_CLAUDE is process-wide

/// One test at a time uses what is process-wide: the environment. While this is held there is no real Claude to be
/// started (a test that wants an agent names a fake one), an attempt is this binary, and git has neither a
/// configuration of the machine's nor a repository it was pointed at; when it is dropped, also by a test that failed,
/// the environment is what it was. A test that failed does not fail the others.
pub struct EnvLock(#[allow(dead_code)] std::sync::MutexGuard<'static, ()>, pub String, Vec<(String, String)>);
pub fn env_lock() -> EnvLock {
    let held = ENV.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let held = EnvLock(held, std::env::var("PATH").unwrap_or_default(), ours());
    held.2.iter().filter(|(name, _)| name.starts_with("GIT_")).for_each(|(name, _)| std::env::remove_var(name));
    std::env::set_var("GIT_CONFIG_GLOBAL", "/dev/null");
    std::env::set_var("GIT_CONFIG_NOSYSTEM", "1");
    std::env::set_var("KFK_CLAUDE", "/nonexistent/the-tests-have-no-claude");
    attempts_are_this_binary();
    held
}
/// what of the environment a test may change
fn ours() -> Vec<(String, String)> {
    std::env::vars().filter(|(name, _)| name.starts_with("GIT_") || name.starts_with("KFK_") || ["PATH", "CLAUDE_CODE_OAUTH_TOKEN"].contains(&name.as_str())).collect()
}
impl Drop for EnvLock {
    fn drop(&mut self) {
        ours().iter().for_each(|(name, _)| std::env::remove_var(name));
        self.2.iter().for_each(|(name, was)| std::env::set_var(name, was));
    }
}

/// sets variables of the environment, for as long as it is held (under `env_lock`)
pub struct With(Vec<&'static str>);
pub fn with(vars: &[(&'static str, &str)]) -> With {
    vars.iter().for_each(|(name, value)| std::env::set_var(name, value));
    With(vars.iter().map(|(name, _)| *name).collect())
}
impl Drop for With {
    fn drop(&mut self) {
        self.0.iter().for_each(|name| std::env::remove_var(name));
    }
}

/// the runner of a task, with the tokens of the test's own store (`vault`)
pub fn run_task(s: &Store, tid: i64) -> anyhow::Result<()> {
    kfk_engine::run_task(s, &vault(s), tid)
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

/// What one test needs as a process of its own: one that makes a task's worktree and can be killed over it, as a runner
/// can. In an ordinary run of the tests it does nothing.
#[test]
fn placer() {
    let args: Vec<String> = std::env::args().collect();
    let (Some(at), Ok(home)) = (args.iter().position(|a| a == "kfk-place"), std::env::var("KFK_PLACE_IN")) else { return };
    let s = Store::open(&home).unwrap();
    let _ = workdir(&s, &s.task(args[at + 1].parse().unwrap()).unwrap());
    std::process::exit(0);
}
pub fn placing(s: &Store, t: &Task) -> std::process::Child {
    std::process::Command::new(std::env::current_exe().unwrap()).args(["--exact", "common::placer", "--nocapture", "kfk-place", &t.id.to_string()]).env("KFK_PLACE_IN", &s.kh).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn().unwrap()
}

/// puts a `git` of the test's before the real one on the PATH: a shell script that is given the real one's PATH, what
/// it does with a `git worktree add`, and goes on to the real one
pub fn git_is(s: &Store, path: &str, on_add: &str) {
    let bin = format!("{}/bin", s.kh);
    fs::create_dir_all(&bin).unwrap();
    fs::write(format!("{bin}/git"), format!("#!/bin/sh\nPATH='{path}'\ncase \"$*\" in {on_add} esac\nexec git \"$@\"\n")).unwrap();
    fs::set_permissions(format!("{bin}/git"), fs::Permissions::from_mode(0o755)).unwrap();
    std::env::set_var("PATH", format!("{bin}:{path}"));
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

/// what a fake agent does that does its work
pub const DONE: &str = "echo good > out.txt\necho '{\"type\":\"result\",\"is_error\":false,\"result\":\"done\",\"usage\":{}}'";

pub fn top(repo: &str) -> String {
    git(repo, &["rev-parse", "--show-toplevel"]).1
}

/// the administrative files of a worktree, as its `.git` names them
pub fn admin(wt: &str) -> String {
    fs::read_to_string(format!("{wt}/.git")).unwrap().trim().strip_prefix("gitdir: ").unwrap().to_string()
}

pub fn wt(s: &Store, t: &Task) -> String {
    format!("{}/wt/{}", s.kh, t.slug())
}

/// a worktree that git has not finished: without its index, the last thing that git writes; and finished again
pub fn unfinish(at: &str) {
    fs::rename(format!("{}/index", admin(at)), format!("{}/index-away", admin(at))).unwrap();
}
pub fn finish(at: &str) {
    fs::rename(format!("{}/index-away", admin(at)), format!("{}/index", admin(at))).unwrap();
}

/// commits what is in a directory
pub fn commit(dir: &str) {
    assert!(git(dir, &["add", "-A"]).0 && git(dir, &["-c", "user.email=t@t", "-c", "user.name=t", "commit", "-q", "--allow-empty", "-m", "by a test"]).0);
}

/// A repository with a file in it whose checkout git cannot finish until the file `go` is there: git says by the
/// file `making` that it is in the middle of making a worktree. (A filter that git runs on the file as it puts it
/// in place; it gives up waiting after two minutes, so that nothing of a test that failed stays for ever.)
pub fn slow_to_check_out(s: &Store) -> (String, String, String) {
    let (r, making, go) = (repo(s), format!("{}/making", s.kh), format!("{}/go", s.kh));
    let hold = format!("sh -c 'touch {making}; i=0; while [ ! -e {go} ] && [ $i -lt 1200 ]; do sleep 0.1; i=$((i+1)); done; cat'");
    assert!(git(&r, &["config", "filter.hold.smudge", &hold]).0);
    fs::write(format!("{r}/.gitattributes"), "*.txt filter=hold\n").unwrap();
    fs::write(format!("{r}/file.txt"), "whole\n").unwrap();
    assert!(git(&r, &["add", "-A"]).0 && git(&r, &["-c", "user.email=t@t", "-c", "user.name=t", "commit", "-q", "-m", "a file"]).0);
    (r, making, go)
}

/// a git that makes the task's worktree, as a process of the test's that leads a group
pub fn adding(s: &Store, t: &Task, r: &str) -> std::process::Child {
    fs::create_dir_all(format!("{}/wt", s.kh)).unwrap();
    let mut git = std::process::Command::new("git");
    git.args(["-C", r, "worktree", "add", "-q", "-b", &format!("kfk/{}", t.slug()), &wt(s, t)]).stderr(std::process::Stdio::null());
    std::os::unix::process::CommandExt::process_group(&mut git, 0).spawn().unwrap()
}

/// The `claude` of the end-to-end test (tests/fake-claude), which runs the key helper that its settings name.
pub fn fake_claude() -> String {
    attempts_are_this_binary();
    concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fake-claude").to_string()
}

/// a token, as a session is handed one
pub fn given(secret: &str) -> Token {
    Token::of(secret).unwrap()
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
