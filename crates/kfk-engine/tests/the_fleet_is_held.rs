mod common;
use common::*;
use kfk_store::How;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

fn add(s: &Store, title: &str, kind: &str, parent: Option<i64>, spec: &str, chk: &str) -> Task {
    let id = s.add_task(&Task { title: title.into(), kind: kind.into(), parent, spec: spec.into(), dod: "d".into(), chk: chk.into(), class: "impl".into(), ..Default::default() }).unwrap();
    s.task(id).unwrap()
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

/// whether a file the fake agent writes is there, in the work directory of the task's first attempt
fn wrote(s: &Store, id: i64, file: &str) -> bool {
    s.runs_of(id).unwrap().first().map(|r| !r.wd.is_empty() && std::path::Path::new(&format!("{}/{file}", r.wd)).exists()).unwrap_or(false)
}

/// a process that stands in for a loop of `kfk exec`, on record as the loop of a ticket
fn a_loop(s: &Store, task: i64, jobs: i64) -> std::process::Child {
    let p = Command::new("sleep").arg("90").stdout(Stdio::null()).spawn().unwrap();
    until("the loop is there", || kfk_util::started(p.id() as i64).is_some());
    s.exec_loop_put(task, p.id() as i64, kfk_util::started(p.id() as i64), jobs).unwrap();
    p
}

const OK: &str = "echo '{\"type\":\"result\",\"result\":\"ok\",\"usage\":{}}'";

#[test]
fn exec_starts_nothing_while_the_fleet_is_held_and_goes_on_when_the_hold_is_lifted() {
    let s = Store::temp();
    let m = add(&s, "milestone", "milestone", None, "s", "true");
    let (a, b) = (add(&s, "a", "", Some(m.id), "s", "true"), add(&s, "b", "", Some(m.id), "s", "true"));
    let held = hold_fleet(&s, How::IfIdle).unwrap();
    assert!(held.held && held.at_work.is_empty() && held.stopped == 0 && held.still.is_empty());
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
    // it waits: both could run but for the hold, and neither is started
    std::thread::sleep(Duration::from_millis(1500));
    assert!(!exec.is_finished() && started.lock().unwrap().is_empty());
    assert_eq!([s.task(a.id).unwrap().status, s.task(b.id).unwrap().status], ["todo", "todo"]);
    s.lift_hold().unwrap();
    exec.join().unwrap();
    assert_eq!([s.task(a.id).unwrap().status, s.task(b.id).unwrap().status], ["done", "done"]);
    // a loop with nothing left that could run is not kept waiting by a hold
    s.hold_fleet(How::IfIdle).unwrap();
    exec_stream(&s, m.id, 4, &mut |id| stand_in(&s.kh, id, "done")).unwrap();
}

#[test]
fn held_with_stop_the_agents_are_ended_and_their_attempts_are_not_counted() {
    let _g = env_lock();
    let s = Store::temp();
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, "echo started > started.txt; sleep 90; echo late > late.txt"));
    let t = add(&s, "slow agent", "", None, "x", "echo checked > checked.txt");
    assert!(attempts_at_work(&s).unwrap().is_empty());
    let run = runner(&s, t.id);
    until("the agent runs", || wrote(&s, t.id, "started.txt") && s.runs_of(t.id).unwrap()[0].pid.is_some());
    // asked without saying how: it says who is at work and changes nothing
    let held = hold_fleet(&s, How::IfIdle).unwrap();
    assert!(!held.held && held.stopped == 0 && s.fleet_hold().unwrap().is_none());
    assert!(held.at_work.len() == 1 && held.at_work[0].starts_with("T-1 run 1 | sonnet/medium | 0m"), "{:?}", held.at_work);
    assert_eq!(attempts_at_work(&s).unwrap(), held.at_work);
    let began = Instant::now();
    let held = hold_fleet(&s, How::Stop).unwrap();
    assert!(held.held && held.stopped == 1 && held.still.is_empty(), "{:?}", held.still);
    run.join().unwrap(); // the runner sees its agent gone and its attempt ended, and leaves
    assert!(began.elapsed() < Duration::from_secs(60), "the agent was stopped, not waited for");
    let (now, r) = (s.task(t.id).unwrap(), s.runs_of(t.id).unwrap().remove(0));
    assert_eq!((now.status.as_str(), now.attempts, now.deaths, r.status.as_str()), ("todo", 0, 0, "paused"));
    assert!(!wrote(&s, t.id, "late.txt") && !wrote(&s, t.id, "checked.txt") && attempts_at_work(&s).unwrap().is_empty());
    // the hold is lifted: a fresh agent finishes it
    s.lift_hold().unwrap();
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, OK));
    runner(&s, t.id).join().unwrap();
    assert_eq!(s.task(t.id).unwrap().status, "done");
}

#[test]
fn held_with_finish_an_attempt_runs_to_its_end_and_its_runner_leaves_when_the_task_is_let_go() {
    let _g = env_lock();
    let s = Store::temp();
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, "echo started > started.txt; sleep 3; echo wrong > out.txt; echo finished > finished.txt"));
    let t = add(&s, "fails once", "", None, "x", "grep -q good out.txt");
    let run = runner(&s, t.id);
    until("the agent runs", || wrote(&s, t.id, "started.txt"));
    let held = hold_fleet(&s, How::Finish).unwrap();
    assert!(held.held && held.stopped == 0 && held.at_work.len() == 1);
    // nothing is let go of while the attempt runs
    assert_eq!(release(&s, 0).unwrap(), 0);
    until("the attempt ends by itself", || s.runs_of(t.id).unwrap()[0].status == "fail");
    assert!(wrote(&s, t.id, "finished.txt")); // the agent ran to its end: it was not stopped
    // no second attempt begins: the runner keeps the task and waits, with nothing given up on it
    std::thread::sleep(Duration::from_millis(2500));
    let now = s.task(t.id).unwrap();
    assert_eq!((now.status.as_str(), now.attempts, s.runs_of(t.id).unwrap().len(), run.is_finished()), ("running", 1, 1, false));
    // let go: the task is queued with its attempt counted and no death, and the runner finds it gone and leaves
    // (its runner is a thread of this test, whose process stays: the wait for it to be gone is kept short)
    assert_eq!(release(&s, 1).unwrap(), 1);
    run.join().unwrap();
    let now = s.task(t.id).unwrap();
    assert_eq!((now.status.as_str(), now.attempts, now.deaths, now.runner), ("todo", 1, 0, None));
    // the hold is lifted: the next runner goes on with the next attempt, one rung up
    s.lift_hold().unwrap();
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, &format!("echo good > out.txt; {OK}")));
    runner(&s, t.id).join().unwrap();
    let runs = s.runs_of(t.id).unwrap();
    assert_eq!((s.task(t.id).unwrap().status.as_str(), runs.len(), runs[1].attempt, runs[1].model.as_str(), runs[1].status.as_str()), ("done", 2, 2, "opus", "pass"));
}

#[test]
fn the_loops_that_run_are_ended_with_their_records_left_and_started_again_from_those() {
    let s = Store::temp();
    let open = add(&s, "open", "milestone", None, "s", "true");
    let closed = add(&s, "closed meanwhile", "milestone", None, "s", "true");
    let running = add(&s, "its loop still runs", "milestone", None, "s", "true");
    assert_eq!(end_loops(&s, 5).unwrap(), (vec![], vec![])); // none is on record
    let (mut first, mut second) = (a_loop(&s, open.id, 3), a_loop(&s, closed.id, 0));
    s.exec_loop_put(9999, 0, None, 0).unwrap(); // (a record that names no process, and a ticket that is not there)
    // both are asked to stop and are gone; their records stay
    let (ended, still) = end_loops(&s, 20).unwrap();
    assert_eq!((ended, still), (vec![open.id, closed.id], vec![]));
    assert!(first.wait().is_ok() && second.wait().is_ok());
    assert_eq!(s.exec_loops().unwrap().iter().map(|l| l.task).collect::<Vec<_>>(), [open.id, closed.id, 9999]);
    assert_eq!(end_loops(&s, 5).unwrap(), (vec![], vec![])); // (what is gone is not asked again)
    // Started again: the loop of the ticket that is open, for as many runners as it was asked for. The record of a
    // ticket that was closed since is taken off, and so is one whose ticket is not there. A loop that runs is left.
    s.set_status(closed.id, "done", None).unwrap();
    let mut third = a_loop(&s, running.id, 0);
    let mut asked = vec![];
    let started = start_loops(&s, &mut |t, jobs| {
        asked.push((t.id, jobs));
        Ok(())
    })
    .unwrap();
    assert_eq!((started, asked), (vec![open.label.clone()], vec![(open.id, 3)]));
    assert_eq!(s.exec_loops().unwrap().iter().map(|l| l.task).collect::<Vec<_>>(), [open.id, running.id]);
    // a loop that cannot be started says so, and its record stays for the next time
    assert!(start_loops(&s, &mut |_, _| Err(anyhow::anyhow!("no kfk to start"))).unwrap_err().to_string().contains("no kfk to start"));
    assert_eq!(s.exec_loops().unwrap().len(), 2);
    third.kill().unwrap();
    third.wait().unwrap();
}
