mod common;
use common::*;
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

fn add(s: &Store, title: &str, kind: &str, parent: Option<i64>, spec: &str, chk: &str) -> Task {
    let id = s.add_task(&Task { title: title.into(), kind: kind.into(), parent, spec: spec.into(), dod: "d".into(), chk: chk.into(), class: "impl".into(), ..Default::default() }).unwrap();
    s.task(id).unwrap()
}

/// wait (up to a minute: the machine may be busy) until `f` holds
fn until(what: &str, f: impl Fn() -> bool) {
    let end = Instant::now() + Duration::from_secs(60);
    while !f() {
        assert!(Instant::now() < end, "never happened: {what}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// run a task in a thread as its runner would
fn runner(s: &Store, id: i64) -> std::thread::JoinHandle<()> {
    let kh = s.kh.clone();
    assert!(s.claim(id).unwrap());
    std::thread::spawn(move || {
        let s = Store::open(&kh).unwrap();
        run_task(&s, &vault(&s), id).unwrap();
    })
}

#[test]
fn exec_waits_for_a_paused_task_and_goes_on_when_it_is_resumed() {
    let s = Store::temp();
    let m = add(&s, "milestone", "milestone", None, "s", "true");
    let (a, b) = (add(&s, "a", "", Some(m.id), "s", "true"), add(&s, "b, paused", "", Some(m.id), "s", "true"));
    let c = add(&s, "c, after b", "", Some(m.id), "s", "true");
    s.set_field(c.id, "deps", &b.label).unwrap();
    assert_eq!(pause(&s, b.id, false).unwrap(), "T-2 paused");
    let started = Arc::new(Mutex::new(vec![]));
    let (kh, seen, root) = (s.kh.clone(), started.clone(), m.id);
    let exec = std::thread::spawn(move || {
        let (s, other) = (Store::open(&kh).unwrap(), Store::open(&kh).unwrap());
        exec_stream(&s, root, 4, &mut |id| {
            seen.lock().unwrap().push(id);
            other.finish(id, "done", "").unwrap();
            Ok(Command::new("true").spawn()?)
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
    s.pause(e.id, false).unwrap();
    let other = Store::open(&s.kh).unwrap();
    exec_stream(&s, m.id, 4, &mut |id| {
        other.finish(id, "failed", "").unwrap();
        Ok(Command::new("true").spawn()?)
    })
    .unwrap();
    assert_eq!([s.task(d.id).unwrap().status, s.task(e.id).unwrap().status], ["failed", "todo"]);
    // what a pause of a ticket above holds is told on resume
    s.pause(m.id, false).unwrap();
    assert_eq!(resume(&s, e.id).unwrap(), "T-5 resumed, but M-1 above it is still paused (kfk task resume M-1)");
}

#[test]
fn pause_with_stop_ends_the_agent_at_once_and_the_attempt_is_not_counted() {
    let _g = ENV.lock().unwrap();
    let s = Store::temp();
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, "echo started > started.txt; sleep 60"));
    let t = add(&s, "slow agent", "", None, "x", "echo checked > checked.txt");
    assert_eq!(at_work(&s, t.id).unwrap(), Vec::<String>::new());
    let run = runner(&s, t.id);
    assert_eq!(at_work(&s, t.id).unwrap().len(), 1); // claimed: "about to start" or already running
    until("the agent runs", || s.runs_of(t.id).unwrap().first().map(|r| r.pid.is_some() && std::path::Path::new(&format!("{}/started.txt", r.wd)).exists()).unwrap_or(false));
    assert!(at_work(&s, t.id).unwrap()[0].starts_with("T-1 run 1 | sonnet/medium | 0m"));
    let began = Instant::now();
    assert_eq!(pause(&s, t.id, true).unwrap(), "T-1 paused; 1 agent(s) stopped, their attempts are not counted");
    run.join().unwrap(); // the runner sees its agent gone and its task taken, and leaves
    assert!(began.elapsed() < Duration::from_secs(40), "the agent was stopped, not waited for");
    let (now, r) = (s.task(t.id).unwrap(), s.runs_of(t.id).unwrap().remove(0));
    assert_eq!((now.status.as_str(), now.attempts, now.paused, r.status.as_str()), ("todo", 0, true, "paused"));
    assert!(!std::path::Path::new(&format!("{}/checked.txt", r.wd)).exists()); // the check of a stopped attempt is not run
    // resumed, a fresh agent finishes it
    assert_eq!(resume(&s, t.id).unwrap(), "T-1 resumed");
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, "echo '{\"type\":\"result\",\"result\":\"ok\",\"usage\":{}}'"));
    runner(&s, t.id).join().unwrap();
    assert_eq!(s.task(t.id).unwrap().status, "done");
    std::env::remove_var("KFK_CLAUDE");
}

#[test]
fn pause_with_stop_ends_a_check_that_is_running() {
    let _g = ENV.lock().unwrap();
    let s = Store::temp();
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, "echo '{\"type\":\"result\",\"result\":\"ok\",\"usage\":{}}'"));
    // the check ignores a polite request to stop, so it has to be made to
    let t = add(&s, "slow check", "", None, "x", "trap '' TERM; echo checking > checking.txt; sleep 60 & wait");
    let run = runner(&s, t.id);
    until("the check runs", || s.runs_of(t.id).unwrap().first().map(|r| std::path::Path::new(&format!("{}/checking.txt", r.wd)).exists()).unwrap_or(false));
    let began = Instant::now();
    assert!(pause(&s, t.id, true).unwrap().contains("1 agent(s) stopped"));
    run.join().unwrap();
    assert!(began.elapsed() < Duration::from_secs(40));
    let (now, r) = (s.task(t.id).unwrap(), s.runs_of(t.id).unwrap().remove(0));
    assert_eq!((now.status.as_str(), now.attempts, r.status.as_str(), r.check_rc), ("todo", 0, "paused", None));
    std::env::remove_var("KFK_CLAUDE");
}

#[test]
fn pause_without_stop_lets_the_attempt_end_and_then_gives_the_task_back() {
    let _g = ENV.lock().unwrap();
    let s = Store::temp();
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, "echo started > started.txt; sleep 2; echo wrong > out.txt"));
    let m = add(&s, "milestone", "milestone", None, "s", "true");
    let t = add(&s, "fails once", "", Some(m.id), "x", "grep -q good out.txt");
    let run = runner(&s, t.id);
    until("the agent runs", || s.runs_of(t.id).unwrap().first().map(|r| std::path::Path::new(&format!("{}/started.txt", r.wd)).exists()).unwrap_or(false));
    assert_eq!(pause(&s, m.id, false).unwrap(), "M-1 paused; 1 agent(s) finish the attempt they are on, then nothing new starts");
    run.join().unwrap(); // the attempt ends, its check fails, and no second attempt begins
    let (now, runs) = (s.task(t.id).unwrap(), s.runs_of(t.id).unwrap());
    assert_eq!((now.status.as_str(), now.attempts, now.runner, runs.len(), runs[0].status.as_str()), ("todo", 1, None, 1, "fail"));
    std::env::remove_var("KFK_CLAUDE");
}

#[test]
fn an_attempt_on_a_task_that_was_dropped_meanwhile_still_ends_with_its_verdict() {
    let _g = ENV.lock().unwrap();
    let s = Store::temp();
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, "echo started > started.txt; sleep 2; echo good > out.txt"));
    let t = add(&s, "dropped while it ran", "", None, "x", "grep -q good out.txt");
    let run = runner(&s, t.id);
    until("the agent runs", || s.runs_of(t.id).unwrap().first().map(|r| std::path::Path::new(&format!("{}/started.txt", r.wd)).exists()).unwrap_or(false));
    s.set_status(t.id, "cancelled", None).unwrap(); // not a pause: nobody ended the attempt
    run.join().unwrap();
    // the attempt is closed, so it does not count as an agent at work for ever; the task stays as it was set
    let r = s.runs_of(t.id).unwrap().remove(0);
    assert_eq!((r.status.as_str(), r.check_rc, s.task(t.id).unwrap().status.as_str(), s.running().unwrap().len()), ("pass", Some(0), "cancelled", 0));
    std::env::remove_var("KFK_CLAUDE");
}
