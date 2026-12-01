mod common;
use common::*;
use kfk_store::{Gate, How, Left};
use std::os::unix::process::CommandExt;
use std::process::{Child, Command};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

fn add(s: &Store, title: &str, kind: &str, parent: Option<i64>, spec: &str, chk: &str) -> Task {
    let id = s.add_task(&Task { title: title.into(), kind: kind.into(), parent, spec: spec.into(), dod: "d".into(), chk: chk.into(), class: "impl".into(), ..Default::default() }).unwrap();
    s.task(id).unwrap()
}

/// wait (up to two minutes: the machine may be busy) until `f` holds
fn until(what: &str, f: impl Fn() -> bool) {
    let end = Instant::now() + Duration::from_secs(120);
    while !f() {
        assert!(Instant::now() < end, "never happened: {what}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// run a task in a thread as its runner would
fn runner(s: &Store, id: i64) -> std::thread::JoinHandle<()> {
    let kh = s.kh.clone();
    assert!(s.claim(id, me()).unwrap());
    std::thread::spawn(move || {
        let s = Store::open(&kh).unwrap();
        run_task(&s, id).unwrap();
    })
}

/// whether a file the fake agent or the check writes is there, in the work directory of the task's first attempt
fn wrote(s: &Store, id: i64, file: &str) -> bool {
    s.runs_of(id).unwrap().first().map(|r| !r.wd.is_empty() && std::path::Path::new(&format!("{}/{file}", r.wd)).exists()).unwrap_or(false)
}

const OK: &str = "echo '{\"type\":\"result\",\"result\":\"ok\",\"usage\":{}}'";

#[test]
fn exec_waits_for_a_paused_task_and_goes_on_when_it_is_resumed() {
    let s = Store::temp();
    let m = add(&s, "milestone", "milestone", None, "s", "true");
    let (a, b) = (add(&s, "a", "", Some(m.id), "s", "true"), add(&s, "b, paused", "", Some(m.id), "s", "true"));
    let c = add(&s, "c, after b", "", Some(m.id), "s", "true");
    s.set_field(c.id, "deps", &b.label).unwrap();
    let did = pause(&s, b.id, How::IfIdle).unwrap();
    assert_eq!((did.paused, did.says.as_str(), did.at_work.len()), (true, "T-2 paused", 0));
    let started = Arc::new(Mutex::new(vec![]));
    let (kh, seen, root) = (s.kh.clone(), started.clone(), m.id);
    let exec = std::thread::spawn(move || {
        let s = Store::open(&kh).unwrap();
        exec_stream(&s, root, 4, &mut |id| {
            seen.lock().unwrap().push(id);
            stand_in(&kh, id, "done")
        })
        .unwrap();
    });
    until("a ran", || s.task(a.id).unwrap().status == "done");
    std::thread::sleep(Duration::from_millis(1500));
    assert!(!exec.is_finished()); // it waits: b could run but for the pause, and c waits for b
    assert_eq!((started.lock().unwrap().clone(), s.task(b.id).unwrap().status), (vec![a.id], "todo".to_string()));
    assert_eq!(resume(&s, b.id).unwrap(), "T-2 resumed");
    exec.join().unwrap();
    assert_eq!(*started.lock().unwrap(), [a.id, b.id, c.id]);
    // a paused task that could not start anyway (its dependency failed) is not waited for
    let d = add(&s, "d fails", "", Some(m.id), "s", "true");
    let e = add(&s, "e, paused, after d", "", Some(m.id), "s", "true");
    s.set_field(e.id, "deps", &d.label).unwrap();
    s.pause(e.id, How::Finish).unwrap();
    exec_stream(&s, m.id, 4, &mut |id| stand_in(&s.kh, id, "failed"))
    .unwrap();
    assert_eq!([s.task(d.id).unwrap().status, s.task(e.id).unwrap().status], ["failed", "todo"]);
    // what a pause of a ticket above holds is told on resume
    s.pause(m.id, How::Finish).unwrap();
    assert_eq!(resume(&s, e.id).unwrap(), "T-5 resumed, but M-1 above it is still paused (kfk task resume M-1)");
}

#[test]
fn with_an_agent_at_work_a_pause_asks_first_and_stop_ends_it_at_once() {
    let _g = env_lock();
    let s = Store::temp();
    // its cut-off output looks like a usage limit; a stopped agent must not put its account out of use
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, "echo started > started.txt; echo 'Claude usage limit reached'; sleep 90; echo late > late.txt"));
    let t = add(&s, "slow agent", "", None, "x", "echo checked > checked.txt");
    assert_eq!(at_work(&s, t.id).unwrap(), Vec::<String>::new());
    let run = runner(&s, t.id);
    assert_eq!(at_work(&s, t.id).unwrap().len(), 1); // claimed: about to start, or already running
    until("the agent runs", || wrote(&s, t.id, "started.txt") && s.runs_of(t.id).unwrap()[0].pid.is_some());
    // asked without saying how: it says who is at work and changes nothing
    let did = pause(&s, t.id, How::IfIdle).unwrap();
    assert_eq!((did.paused, did.says.as_str(), did.at_work.len()), (false, "T-1 has 1 agent(s) at work", 1));
    assert!(did.at_work[0].starts_with("T-1 run 1 | sonnet/medium | 0m") && !s.task(t.id).unwrap().paused && s.task(t.id).unwrap().status == "running");
    let began = Instant::now();
    assert_eq!(pause(&s, t.id, How::Stop).unwrap().says, "T-1 paused; 1 agent(s) stopped, their attempts are not counted");
    run.join().unwrap(); // the runner sees its agent gone and its attempt ended, and leaves
    assert!(began.elapsed() < Duration::from_secs(60), "the agent was stopped, not waited for");
    let (now, r) = (s.task(t.id).unwrap(), s.runs_of(t.id).unwrap().remove(0));
    assert_eq!((now.status.as_str(), now.attempts, now.paused, r.status.as_str()), ("todo", 0, true, "paused"));
    assert!(!wrote(&s, t.id, "late.txt") && !wrote(&s, t.id, "checked.txt")); // it did not run on, and a stopped attempt has no check
    assert!(!s.account(LOGIN).unwrap().unwrap().wins.contains_key("blocked")); // and its account is not benched
    assert!(s.events(Some(t.id), &["late-verdict"], 9).unwrap().is_empty(), "its runner has no word of its own on an attempt that was ended from outside");
    // resumed, a fresh agent finishes it
    assert_eq!(resume(&s, t.id).unwrap(), "T-1 resumed");
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, OK));
    runner(&s, t.id).join().unwrap();
    assert_eq!(s.task(t.id).unwrap().status, "done");
    std::env::remove_var("KFK_CLAUDE");
}

#[test]
fn pause_with_stop_ends_a_check_that_is_running() {
    let _g = env_lock();
    let s = Store::temp();
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, OK));
    // the check ignores a polite request to stop, so it has to be made to
    let t = add(&s, "slow check", "", None, "x", "trap '' TERM; echo checking > checking.txt; sleep 90 & wait");
    let run = runner(&s, t.id);
    until("the check runs", || wrote(&s, t.id, "checking.txt"));
    let began = Instant::now();
    assert!(pause(&s, t.id, How::Stop).unwrap().says.contains("1 agent(s) stopped"));
    run.join().unwrap();
    assert!(began.elapsed() < Duration::from_secs(60));
    let (now, r) = (s.task(t.id).unwrap(), s.runs_of(t.id).unwrap().remove(0));
    assert_eq!((now.status.as_str(), now.attempts, r.status.as_str(), r.check_rc), ("todo", 0, "paused", None));
    assert!(s.events(Some(t.id), &["late-verdict"], 9).unwrap().is_empty());
    std::env::remove_var("KFK_CLAUDE");
}

#[test]
fn pause_without_stop_lets_the_attempt_end_and_the_runner_waits_to_be_resumed() {
    let _g = env_lock();
    let s = Store::temp();
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, "echo started > started.txt; sleep 5; echo wrong > out.txt; echo finished > finished.txt"));
    let m = add(&s, "milestone", "milestone", None, "s", "true");
    let t = add(&s, "fails once", "", Some(m.id), "x", "grep -q good out.txt");
    let run = runner(&s, t.id);
    until("the agent runs", || wrote(&s, t.id, "started.txt"));
    assert_eq!(pause(&s, m.id, How::Finish).unwrap().says, "M-1 paused; 1 agent(s) finish the attempt they are on, then nothing new starts");
    until("the attempt ends by itself", || s.runs_of(t.id).unwrap()[0].status == "fail");
    assert!(wrote(&s, t.id, "finished.txt")); // the agent ran to its end: it was not stopped
    // no second attempt begins: the runner keeps the task and waits
    std::thread::sleep(Duration::from_millis(2500));
    let now = s.task(t.id).unwrap();
    assert_eq!((now.status.as_str(), now.attempts, s.runs_of(t.id).unwrap().len(), run.is_finished()), ("running", 1, 1, false));
    // resumed, the same runner goes on with the next attempt, one rung up
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, &format!("echo good > out.txt; {OK}")));
    resume(&s, m.id).unwrap();
    run.join().unwrap();
    let runs = s.runs_of(t.id).unwrap();
    assert_eq!((s.task(t.id).unwrap().status.as_str(), runs.len(), runs[1].attempt, runs[1].model.as_str(), runs[1].status.as_str()), ("done", 2, 2, "opus", "pass"));
    std::env::remove_var("KFK_CLAUDE");
}

#[test]
fn an_attempt_on_a_task_that_was_dropped_meanwhile_still_ends_with_its_verdict() {
    let _g = env_lock();
    let s = Store::temp();
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, "echo started > started.txt; sleep 2; echo good > out.txt"));
    let t = add(&s, "dropped while it ran", "", None, "x", "grep -q good out.txt");
    let run = runner(&s, t.id);
    until("the agent runs", || wrote(&s, t.id, "started.txt"));
    s.set_status(t.id, "cancelled", None).unwrap(); // not a pause: nobody ended the attempt
    run.join().unwrap();
    // the attempt is closed, so it does not count as an agent at work for ever; the task stays as it was set
    let r = s.runs_of(t.id).unwrap().remove(0);
    assert_eq!((r.status.as_str(), r.check_rc, s.task(t.id).unwrap().status.as_str(), s.running().unwrap().len()), ("pass", Some(0), "cancelled", 0));
    std::env::remove_var("KFK_CLAUDE");
}

#[test]
fn an_attempt_that_was_ended_before_its_process_started_is_not_begun() {
    let _g = env_lock();
    let s = Store::temp();
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, "echo started > started.txt; sleep 90"));
    let t = add(&s, "paused while it was being set up", "", None, "x", "echo checked > checked.txt");
    assert!(s.claim(t.id, me()).unwrap());
    let Gate::Started { run, .. } = s.begin_run(t.id, me(), 1, "sonnet", "medium", &[]).unwrap() else { panic!() };
    // the pause lands now: the attempt has begun and has no process yet, so there is nothing to signal, and the
    // pause says what will have happened
    let other = add(&s, "claimed, no attempt yet", "", None, "x", "true");
    assert!(s.claim(other.id, me()).unwrap());
    assert_eq!(pause(&s, other.id, How::Stop).unwrap().says, "T-2 paused; 0 agent(s) stopped, their attempts are not counted; 1 about to start will wait");
    assert_eq!(pause(&s, t.id, How::Stop).unwrap().says, "T-1 paused; 1 agent(s) stopped, their attempts are not counted");
    // its runner has made its place meanwhile, and starts the attempt's process a moment later: that finds the
    // attempt ended, and leaves without starting anything
    place(&s, run).unwrap();
    assert!(start_attempt(&s, run).unwrap().wait().unwrap().success());
    let r = s.run(run).unwrap();
    assert!(r.status == "paused" && r.pid.is_none() && r.work.is_none() && !wrote(&s, t.id, "started.txt") && !std::path::Path::new(&format!("{}/prompt.md", r.dir)).exists(), "{r:?}");
    std::env::remove_var("KFK_CLAUDE");
}

#[test]
fn a_runner_leaves_a_task_that_is_no_longer_its_own() {
    let _g = env_lock();
    let s = Store::temp();
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, &format!("echo good > out.txt; {OK}")));
    // a runner started for a task that was not claimed for it leaves at once
    let never = add(&s, "not claimed for this runner", "", None, "x", "true");
    run_task(&s, never.id).unwrap();
    assert_eq!((s.task(never.id).unwrap().status.as_str(), s.runs_of(never.id).unwrap().len()), ("todo", 0));
    // one started by a kfk from before v0.0.3, which claims for nobody, takes the task and runs it under its name
    let old = add(&s, "claimed by an older kfk", "", None, "x", "grep -q good out.txt");
    s.c.execute("update tasks set status='running' where id=?1", [old.id]).unwrap();
    run_task(&s, old.id).unwrap();
    assert_eq!((s.task(old.id).unwrap().status.as_str(), s.runs_of(old.id).unwrap()[0].runner), ("done", Some(me())));
    // no account has room: every runner waits, and says so
    let used = |util: f64| -> Wins { [("seven_day".to_string(), Win { util: Some(util), reset: Some(now() + 600.0), status: None })].into_iter().collect() };
    vault(&s).put(0, "tok0", "a@b").unwrap();
    s.put_account(0, "a@b", "").unwrap();
    s.record_windows(0, &used(99.0), "sonnet").unwrap();
    s.set_cfg("capacity_wait_s", "600").unwrap();
    let (a, b, c) = (add(&s, "given to another runner", "", None, "x", "true"), add(&s, "dropped", "", None, "x", "true"), add(&s, "paused, then resumed", "", None, "x", "grep -q good out.txt"));
    let (ra, rb, rc) = (runner(&s, a.id), runner(&s, b.id), runner(&s, c.id));
    until("the runners wait for an account", || [a.id, b.id, c.id].iter().all(|id| s.task(*id).unwrap().result.starts_with("waiting: ")));
    s.c.execute("update tasks set runner=1 where id=?1", [a.id]).unwrap(); // someone else's now
    s.set_status(b.id, "cancelled", None).unwrap();
    ra.join().unwrap();
    rb.join().unwrap();
    assert_eq!((s.task(a.id).unwrap().status.as_str(), s.runs_of(a.id).unwrap().len(), s.runs_of(b.id).unwrap().len()), ("running", 0, 0));
    // a task paused while its runner waits stays with that runner, which begins once there is room and it is resumed
    assert!(s.pause(c.id, How::Finish).unwrap().done);
    s.record_windows(0, &used(10.0), "sonnet").unwrap();
    std::thread::sleep(Duration::from_millis(2500));
    assert_eq!((s.runs_of(c.id).unwrap().len(), rc.is_finished(), s.task(c.id).unwrap().status.as_str()), (0, false, "running"));
    resume(&s, c.id).unwrap();
    rc.join().unwrap();
    assert_eq!(s.task(c.id).unwrap().status, "done");
    std::env::remove_var("KFK_CLAUDE");
}

#[test]
fn processes_are_asked_together_and_only_made_to_stop_when_their_runner_vouches_for_them() {
    let stubborn = || Command::new("bash").args(["-c", "trap '' TERM; sleep 90 & wait"]).process_group(0).spawn().unwrap();
    let polite = || Command::new("sleep").arg("90").process_group(0).spawn().unwrap();
    let (mut a, mut b, mut c) = (polite(), stubborn(), stubborn());
    std::thread::sleep(Duration::from_millis(500)); // let the traps be set
    let me = std::process::id() as i64;
    let began = Instant::now();
    // a's runner is unknown, b's is alive, c's is gone
    // (none of them has a mark or a start on record, as an attempt begun by a kfk before v0.0.8)
    let left = |p: &Child, runner| Left { run: 0, pid: p.id() as i64, start: None, runner, runner_start: None, work: None };
    let still = stop_groups(&[left(&a, None), left(&b, Some(me)), left(&c, Some(0))], 2);
    assert!(still.contains(&(c.id() as i64)) && !still.contains(&(a.id() as i64)) && !still.contains(&(b.id() as i64)), "what still runs is said: {still:?}");
    assert!(began.elapsed() < Duration::from_secs(30));
    assert!(!a.wait().unwrap().success() && !b.wait().unwrap().success()); // asked and gone; ignored it and was made to
    assert!(c.try_wait().unwrap().is_none()); // ignored it, and nobody vouches for that process id any more: left alone
    unsafe { libc::killpg(c.id() as i32, libc::SIGKILL) };
    c.wait().unwrap();
}

#[test]
fn what_a_dead_runner_left_at_work_is_stopped_by_whoever_notices() {
    let s = Store::temp();
    // an agent whose runner is dead: a process group of its own that nobody collects any more, still at work
    let orphan = |script: &str| {
        let mut shell = Command::new("sh").args(["-c", &format!("{script} &")]).process_group(0).spawn().unwrap();
        shell.wait().unwrap();
        shell.id() as i64
    };
    let there = |group: i64| unsafe { libc::killpg(group as i32, 0) == 0 };
    let at_work = |title: &str, group: i64| {
        let mut dead = Command::new("true").spawn().unwrap();
        dead.wait().unwrap();
        let (t, runner) = (add(&s, title, "", None, "x", "true"), dead.id() as i64);
        assert!(s.claim(t.id, runner).unwrap());
        let Gate::Started { run, .. } = s.begin_run(t.id, runner, 1, "sonnet", "medium", &[]).unwrap() else { panic!() };
        s.admit(run, group).unwrap();
        (t.id, run)
    };
    let polite = orphan("sleep 90");
    let (t, run) = at_work("its runner dies", polite);
    assert!(there(polite));
    assert_eq!(recover(&s).unwrap(), 1);
    assert!(!there(polite)); // asked to stop, and gone by the time the recovery returns: the task can be started again
    let x = s.task(t).unwrap();
    assert_eq!((x.status.as_str(), x.attempts, x.runner, s.run(run).unwrap().status, s.run(run).unwrap().note), ("todo", 0, None, "lost".to_string(), "its runner died".to_string()));
    assert_eq!(recover(&s).unwrap(), 0);
    // one that ignores the request is waited for as long as the grace, and then left: its runner is dead, so nobody
    // vouches any more that this process id is the agent's
    let stubborn = orphan("trap '' TERM; sleep 90");
    let (u, run) = at_work("its runner dies, and what it left ignores the request", stubborn);
    let began = Instant::now();
    assert_eq!(recover_within(&s, 1).unwrap(), 1);
    assert!(began.elapsed() >= Duration::from_secs(1) && there(stubborn));
    // (its leader had ended before it was put on record, so no start is known for it: it is known by its group's
    // id alone. The attempt is ended, and says what is still there)
    assert_eq!((s.task(u).unwrap().status, s.run(run).unwrap().status), ("todo".to_string(), "lost".to_string()));
    assert_eq!(s.run(run).unwrap().note, format!("its runner died; process group {stubborn} was asked to stop and is still there"));
    // the same when its ticket is paused with stop: what could only be asked, and stayed, is said
    let (v, _) = at_work("its runner is dead, and its ticket is paused with stop", stubborn);
    let did = pause(&s, v, How::Stop).unwrap();
    assert!(did.paused && did.says.ends_with(&format!("; still there after being asked to stop: process {stubborn}")) && there(stubborn), "{}", did.says);
    unsafe { libc::killpg(stubborn as i32, libc::SIGKILL) };
}

#[test]
fn a_stop_returns_only_when_the_stopped_process_has_been_collected() {
    // The agent ends as soon as it is asked, but its runner is slow to collect it. Until then the process id still
    // answers (`kill -0` in a script, `alive` in kfk) although nothing of its group can be signalled any more.
    let mut agent = Command::new("sleep").arg("90").process_group(0).spawn().unwrap();
    let pid = agent.id() as i64;
    let began = Instant::now();
    let runner = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(1500));
        agent.wait().unwrap()
    });
    // (with its start on record, as attempts have it now: it is asked and waited for all the same)
    assert!(stop_groups(&[Left { run: 0, pid, start: kfk_util::started(pid), runner: Some(std::process::id() as i64), runner_start: None, work: None }], 60).is_empty());
    assert!(!kfk_util::alive(pid), "the stop returned while the process was still there");
    assert!(began.elapsed() >= Duration::from_secs(1) && began.elapsed() < Duration::from_secs(50));
    assert!(!runner.join().unwrap().success());
}

/// Make git wait in the middle of `worktree add` in this repository: it says so by the file `making`, and goes on
/// when the file `go` is there (or after two minutes, so that nothing of a test that failed stays for ever).
fn held_by_a_hook(repo: &str, making: &str, go: &str) {
    let hook = format!("{repo}/.git/hooks/post-checkout");
    fs::write(&hook, format!("#!/bin/sh\ntouch {making}\ni=0\nwhile [ ! -e {go} ] && [ $i -lt 1200 ]; do sleep 0.1; i=$((i+1)); done\n")).unwrap();
    fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
}

/// lets git go on when the test is over, whatever became of it
struct LetGo(String);
impl Drop for LetGo {
    fn drop(&mut self) {
        let _ = fs::write(&self.0, "");
    }
}

/// The worktree is made by the runner, before the attempt's process is there to be stopped: a `git worktree add`
/// that is stopped half-way leaves half a worktree, which the next attempt would take for a whole one. A pause with
/// stop that lands while the worktree is being made finds no process to stop; the worktree is finished whole, and
/// no agent starts in it.
#[test]
fn a_stop_while_the_worktree_is_being_made_leaves_it_whole() {
    let _g = env_lock();
    let s = Store::temp();
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, "echo started > started.txt"));
    let r = repo(&s);
    fs::write(format!("{r}/file.txt"), "whole\n").unwrap();
    assert!(git(&r, &["add", "-A"]).0 && git(&r, &["-c", "user.email=t@t", "-c", "user.name=t", "commit", "-q", "-m", "a file"]).0);
    // git says when it is in the middle of making a worktree (the files are there, the rest is not), and waits
    let (making, go) = (format!("{}/making", s.kh), format!("{}/go", s.kh));
    held_by_a_hook(&r, &making, &go);
    let _let_go = LetGo(go.clone());
    let t = task(&s, "a worktree that takes its time", "x", "true", &r);
    let run = runner(&s, t.id);
    until("git is making the worktree", || std::path::Path::new(&making).exists());
    let at = s.runs_of(t.id).unwrap().remove(0);
    assert_eq!((at.status.as_str(), at.pid), ("running", None), "the attempt has begun, and has no process yet");
    assert_eq!(pause(&s, t.id, How::Stop).unwrap().says, "T-1 paused; 1 agent(s) stopped, their attempts are not counted");
    fs::write(&go, "").unwrap();
    run.join().unwrap();
    let wt = format!("{}/wt/{}", s.kh, t.slug());
    assert_eq!((fs::read_to_string(format!("{wt}/file.txt")).unwrap().as_str(), git(&wt, &["status", "--porcelain"])), ("whole\n", (true, String::new())), "the worktree is whole");
    let at = s.run(at.id).unwrap();
    assert!(at.status == "paused" && at.pid.is_none() && !std::path::Path::new(&format!("{wt}/started.txt")).exists(), "and no agent started in it");
    assert!(!std::path::Path::new(&format!("{}/result.md", at.dir)).exists(), "nor is anything put on record as said by an agent that never ran");
    std::env::remove_var("KFK_CLAUDE");
}

/// An agent that does not go when it is asked is made to stop, and the attempt's own process with it, which was
/// waiting for the agent. What the agent had spent by then is on record all the same, and what it said is kept:
/// the runner sees to it.
#[test]
fn what_a_stopped_agent_had_spent_is_on_record_also_when_it_had_to_be_made_to_stop() {
    let _g = env_lock();
    let s = Store::temp();
    let spent = r#"echo '{"type":"assistant","message":{"id":"m1","usage":{"input_tokens":1000,"cache_creation_input_tokens":0,"cache_read_input_tokens":0,"output_tokens":500}}}'"#;
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, &format!("trap '' TERM\n{spent}\necho started > started.txt\nwhile :; do sleep 0.2; done")));
    let t = add(&s, "an agent that stays", "", None, "x", "true");
    let run = runner(&s, t.id);
    until("the agent runs", || wrote(&s, t.id, "started.txt") && s.runs_of(t.id).unwrap()[0].work.is_some());
    assert!(pause(&s, t.id, How::Stop).unwrap().says.contains("1 agent(s) stopped"));
    run.join().unwrap();
    let r = s.runs_of(t.id).unwrap().remove(0);
    assert_eq!((r.status.as_str(), r.in_tok, r.out_tok, std::path::Path::new(&format!("{}/result.md", r.dir)).exists()), ("paused", 1000, 500, true));
    std::env::remove_var("KFK_CLAUDE");
}

/// The agent and the check get the environment they always got. What a runner tells the attempt's own process
/// (where the data home is; in these tests, what to run as the attempt) is not handed on to them.
#[test]
fn what_the_attempts_process_is_told_is_not_handed_on_to_the_agent_or_the_check() {
    let _g = env_lock();
    let s = Store::temp();
    let said = |to: &str| format!("echo \"${{KFK_ATTEMPT_HOME-unset}} ${{KFK_ATTEMPT_CMD-unset}} ${{KFK_HOME-unset}}\" > {to}-env.txt");
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, &format!("{}\n{OK}", said("agent"))));
    let t = add(&s, "what they are given", "", None, "x", &said("check"));
    runner(&s, t.id).join().unwrap();
    let r = s.runs_of(t.id).unwrap().remove(0);
    let ours = format!("unset unset {}\n", std::env::var("KFK_HOME").unwrap_or("unset".to_string()));
    assert_eq!((r.status.as_str(), fs::read_to_string(format!("{}/agent-env.txt", r.wd)).unwrap(), fs::read_to_string(format!("{}/check-env.txt", r.wd)).unwrap()), ("pass", ours.clone(), ours));
    std::env::remove_var("KFK_CLAUDE");
}

/// Where an attempt works is decided when it begins, from the task as it is then: a task that got its repository
/// while its runner waited to be resumed has its worktree made by the runner all the same, not by the attempt.
#[test]
fn the_place_of_an_attempt_is_decided_from_the_task_as_it_is_when_the_attempt_begins() {
    let _g = env_lock();
    let s = Store::temp();
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, &format!("echo started > started.txt\n{OK}")));
    let r = repo(&s);
    let (making, go) = (format!("{}/making", s.kh), format!("{}/go", s.kh));
    held_by_a_hook(&r, &making, &go);
    let _let_go = LetGo(go.clone());
    let t = add(&s, "no repository yet", "", None, "x", "true");
    // taken by its runner, and paused before the runner has begun an attempt: the runner waits to be resumed
    assert!(s.claim(t.id, me()).unwrap() && pause(&s, t.id, How::Finish).unwrap().paused);
    let home = s.kh.clone();
    let run = std::thread::spawn(move || run_task(&Store::open(&home).unwrap(), t.id).unwrap());
    std::thread::sleep(Duration::from_millis(1000)); // the runner has read its task, and waits at the gate
    s.set_field(t.id, "repo", &r).unwrap();
    resume(&s, t.id).unwrap();
    until("git is making the worktree", || std::path::Path::new(&making).exists());
    assert_eq!(s.runs_of(t.id).unwrap()[0].pid, None, "made by the runner: the attempt has no process yet");
    fs::write(&go, "").unwrap();
    run.join().unwrap();
    let (at, wt) = (s.runs_of(t.id).unwrap().remove(0), format!("{}/wt/{}", s.kh, t.slug()));
    assert_eq!((at.status.as_str(), at.wd.as_str(), std::path::Path::new(&format!("{wt}/started.txt")).exists()), ("pass", wt.as_str(), true));
    std::env::remove_var("KFK_CLAUDE");
}

/// A place that cannot be made (the base the task names does not exist): the attempt is ended with git's reason
/// before it has a process, nothing of it is begun, and the task is set aside with that reason.
#[test]
fn a_place_that_cannot_be_made_sets_the_task_aside_with_the_reason() {
    let _g = env_lock();
    let s = Store::temp();
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, "echo started > started.txt"));
    let t = task(&s, "no such base", "x", "true", &repo(&s));
    s.set_field(t.id, "base", "no-such-branch").unwrap();
    assert!(s.claim(t.id, me()).unwrap());
    run_task(&s, t.id).unwrap();
    let (x, r) = (s.task(t.id).unwrap(), s.runs_of(t.id).unwrap().remove(0));
    assert_eq!((x.status.as_str(), r.status.as_str(), r.pid, r.wd.as_str()), ("blocked", "error", None, ""));
    assert!(x.result.starts_with("kfk could not run it: git worktree add failed: ") && r.note.starts_with("git worktree add failed: "), "{} | {}", x.result, r.note);
    assert!(!std::path::Path::new(&format!("{}/runs/{}", s.kh, r.id)).exists() && s.events(Some(t.id), &["blocked"], 9).unwrap().len() == 1, "nothing of the attempt was begun");
    std::env::remove_var("KFK_CLAUDE");
}
