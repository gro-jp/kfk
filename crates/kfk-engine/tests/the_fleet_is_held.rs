mod common;
use common::*;
use kfk_store::{Gate, How};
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

/// a runner that has left: the process id of a process that has ended
fn one_that_left() -> i64 {
    let mut p = Command::new("true").spawn().unwrap();
    p.wait().unwrap();
    p.id() as i64
}

const OK: &str = "echo '{\"type\":\"result\",\"result\":\"ok\",\"usage\":{}}'";

#[test]
fn exec_starts_nothing_while_the_fleet_is_held_and_goes_on_when_the_hold_is_lifted() {
    let s = Store::temp();
    let m = add(&s, "milestone", "milestone", None, "s", "true");
    let (a, b) = (add(&s, "a", "", Some(m.id), "s", "true"), add(&s, "b", "", Some(m.id), "s", "true"));
    let held = hold_fleet(&s, How::IfIdle).unwrap();
    assert!(held.held && held.at_work.is_empty() && held.stopped == 0 && held.still.is_empty());
    // (it says since when the fleet is held: by that this hold is known from a later one)
    assert!(held.since.is_some() && held.since == s.fleet_hold().unwrap().map(|h| h.since));
    let started = Arc::new(Mutex::new(vec![]));
    let (kh, seen, root) = (s.kh.clone(), started.clone(), m.id);
    let exec = std::thread::spawn(move || {
        let s = Store::open(&kh).unwrap();
        exec_stream(&s, root, 4, &mut |_| {}, &mut |id| {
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
    exec_stream(&s, m.id, 4, &mut |_| {}, &mut |id| stand_in(&s.kh, id, "done")).unwrap();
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
    // (each is marked as one that this ended; the record that named no process is not)
    assert_eq!(s.exec_loops().unwrap().iter().map(|l| l.down).collect::<Vec<_>>(), [true, true, false]);
    // Started again: the loop of the ticket that is open, for as many runners as it was asked for. The record of a
    // ticket that was closed since is taken off, and so is one whose ticket is not there. A loop that runs is left.
    s.set_status(closed.id, "done", None).unwrap();
    let mut third = a_loop(&s, running.id, 0);
    let mut asked = vec![];
    let booted = kfk_util::booted();
    let (started, left) = start_loops(&s, booted, &mut |t, jobs| {
        asked.push((t.id, jobs));
        Ok(())
    })
    .unwrap();
    assert_eq!((started, left, asked), (vec![open.label.clone()], vec![], vec![(open.id, 3)]));
    assert_eq!(s.exec_loops().unwrap().iter().map(|l| l.task).collect::<Vec<_>>(), [open.id, running.id]);
    // a loop that cannot be started says so, and its record stays for the next time
    assert!(start_loops(&s, booted, &mut |_, _| Err(anyhow::anyhow!("no kfk to start"))).unwrap_err().to_string().contains("no kfk to start"));
    assert_eq!(s.exec_loops().unwrap().len(), 2);
    third.kill().unwrap();
    third.wait().unwrap();
}

#[test]
fn a_kfk_down_whose_hold_was_lifted_ends_no_agent_and_holds_nothing_again() {
    let s = Store::temp();
    let since = hold_fleet(&s, How::IfIdle).unwrap().since.unwrap();
    // a kfk up in another terminal lifts the hold before the agents are ended
    s.lift_hold().unwrap();
    assert!(cut_fleet(&s, since).unwrap().is_none() && s.fleet_hold().unwrap().is_none());
    // under its own hold it ends them (none is at work here), and the hold says so
    let since = hold_fleet(&s, How::IfIdle).unwrap().since.unwrap();
    let cut = cut_fleet(&s, since).unwrap().unwrap();
    assert!(cut.held && cut.since == Some(since) && cut.stopped == 0 && cut.still.is_empty() && cut.at_work.is_empty());
    assert_eq!(s.fleet_hold().unwrap().unwrap().how, "stop");
}

#[test]
fn a_loop_that_kfk_down_ends_while_kfk_up_looks_is_started_again_all_the_same() {
    let s = Store::temp();
    let first = add(&s, "its loop was ended by kfk down", "milestone", None, "s", "true");
    let second = add(&s, "its loop is ended while kfk up looks", "milestone", None, "s", "true");
    let third = add(&s, "its loop was started by another since", "milestone", None, "s", "true");
    let mut gone = a_loop(&s, first.id, 0);
    let gone_pid = gone.id() as i64;
    s.exec_loop_down(first.id, gone_pid).unwrap();
    gone.kill().unwrap();
    gone.wait().unwrap();
    let (mut live, mut other) = (a_loop(&s, second.id, 2), a_loop(&s, third.id, 0));
    let live_pid = live.id() as i64;
    // kfk up has listed the loops, and the second and third run. While it starts the first, a kfk down that had
    // taken its last look marks the second and ends it; and the third ends, and another process takes its record.
    let mut asked = vec![];
    let (started, left) = start_loops(&s, kfk_util::booted(), &mut |t, jobs| {
        if t.id == first.id {
            s.exec_loop_down(second.id, live_pid).unwrap();
            for p in [&mut live, &mut other] {
                p.kill().unwrap();
                p.wait().unwrap();
            }
            s.exec_loop_put(third.id, 999_999_997, None, 0).unwrap();
        }
        asked.push((t.id, jobs));
        Ok(())
    })
    .unwrap();
    // The second is started again by its mark, which is read once the loop is seen gone: the list that was read
    // before did not have it. The third's record is another process's by now, and is left to it.
    assert_eq!((started, left, asked), (vec![first.label.clone(), second.label.clone()], vec![], vec![(first.id, 0), (second.id, 2)]));
    assert_eq!(s.exec_loops().unwrap().iter().map(|l| (l.task, l.pid)).collect::<Vec<_>>(), [(first.id, gone_pid), (second.id, live_pid), (third.id, 999_999_997)]);
}

#[test]
fn a_loop_that_neither_kfk_down_nor_a_restart_of_the_machine_ended_is_not_started_again() {
    let s = Store::temp();
    let by_hand = add(&s, "its loop was ended by hand", "milestone", None, "s", "true");
    let by_restart = add(&s, "its loop went with the machine", "milestone", None, "s", "true");
    let unknown = add(&s, "when its loop started is not on record", "milestone", None, "s", "true");
    for t in [&by_hand, &by_restart] {
        let mut p = a_loop(&s, t.id, 2);
        p.kill().unwrap();
        p.wait().unwrap();
    }
    s.exec_loop_put(unknown.id, 0, None, 0).unwrap();
    let born = s.exec_loops().unwrap()[1].born.unwrap();
    // The machine has been up since before all three: none of them went with it, and kfk down ended none. Nobody
    // asked for them back, so none is started, and their records are taken off: left, they would be started after
    // the next restart.
    let mut asked = vec![];
    let (started, left) = start_loops(&s, kfk_util::booted(), &mut |t, _| {
        asked.push(t.id);
        Ok(())
    })
    .unwrap();
    assert_eq!((started, left, asked), (vec![], vec![by_hand.label.clone(), by_restart.label.clone(), unknown.label.clone()], vec![]));
    assert!(s.exec_loops().unwrap().is_empty());
    // Where what ended them ended the whole fleet (a logout, which is no restart of the machine; a kfk down of a
    // kfk that did not mark its loops), whoever finds that out says so of every loop that is gone: each is marked
    // as one that kfk down ended, a loop that runs is not, and by the mark they are started again. The mark stays
    // until then; one whose ticket was closed is only taken off.
    for (t, jobs) in [(&by_hand, 2), (&unknown, 0)] {
        s.exec_loop_put(t.id, 999_999_990 + jobs, None, jobs).unwrap();
    }
    let mut runs = a_loop(&s, by_restart.id, 1);
    keep_loops(&s).unwrap();
    assert_eq!(s.exec_loops().unwrap().iter().map(|l| (l.task, l.down)).collect::<Vec<_>>(), [(by_hand.id, true), (by_restart.id, false), (unknown.id, true)]);
    s.set_status(unknown.id, "done", None).unwrap();
    let mut asked = vec![];
    let (started, left) = start_loops(&s, kfk_util::booted(), &mut |t, jobs| {
        asked.push((t.id, jobs));
        Ok(())
    })
    .unwrap();
    assert_eq!((started, left, asked), (vec![by_hand.label.clone()], vec![], vec![(by_hand.id, 2)]));
    assert_eq!(s.exec_loops().unwrap().iter().map(|l| (l.task, l.down)).collect::<Vec<_>>(), [(by_hand.id, true), (by_restart.id, false)]);
    runs.kill().unwrap();
    runs.wait().unwrap();
    s.set_status(unknown.id, "todo", None).unwrap();
    for t in [&by_hand, &by_restart] {
        s.exec_loop_drop(t.id).unwrap();
    }
    // One whose process started before the machine did went with a restart of the machine: it is started again,
    // for as many runners as it was asked for. Where the system does not say when the machine started, or the
    // record does not say when the loop did, that cannot be told.
    s.exec_loop_put(by_restart.id, 999_999_999, Some(born), 2).unwrap();
    s.exec_loop_put(unknown.id, 999_999_998, None, 0).unwrap();
    let mut asked = vec![];
    let (started, left) = start_loops(&s, None, &mut |_, _| unreachable!("nothing says that it went with the machine")).unwrap();
    assert_eq!((started, left), (vec![], vec![by_restart.label.clone(), unknown.label.clone()]));
    s.exec_loop_put(by_restart.id, 999_999_999, Some(born), 2).unwrap();
    s.exec_loop_put(unknown.id, 999_999_998, None, 0).unwrap();
    let (started, left) = start_loops(&s, Some(born + 1), &mut |t, jobs| {
        asked.push((t.id, jobs));
        Ok(())
    })
    .unwrap();
    assert_eq!((started, left, asked), (vec![by_restart.label.clone()], vec![unknown.label.clone()], vec![(by_restart.id, 2)]));
}

#[test]
fn a_task_is_let_go_once_its_runner_has_given_its_last_word_on_an_attempt_that_just_ended() {
    let s = Store::temp();
    let t = add(&s, "its attempt hit a usage limit", "", None, "x", "true");
    let runner = one_that_left(); // (so that nobody is waited for to leave, once its task is let go)
    assert!(s.claim(t.id, runner).unwrap());
    let Gate::Started { run, .. } = s.begin_run(t.id, runner, 1, "sonnet", "medium", &[]).unwrap() else { panic!("no attempt") };
    hold_fleet(&s, How::Finish).unwrap();
    s.run_end(run, "limit", None, "").unwrap();
    // its runner still has its word to give: the task is not let go of, and one look does not wait for it
    let at = Instant::now();
    assert_eq!(release(&s, 0).unwrap(), 0);
    assert!(at.elapsed() < Duration::from_secs(2));
    assert_eq!(s.task(t.id).unwrap().status, "running");
    // within the time it is given, it is looked at again: let go once the moment has passed
    let (kh, id) = (s.kh.clone(), run);
    let later = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(700));
        Store::open(&kh).unwrap().c.execute("update runs set ended=ended-60 where id=?1", [id]).unwrap();
    });
    assert_eq!(release(&s, 20).unwrap(), 1);
    later.join().unwrap();
    assert!(at.elapsed() < Duration::from_secs(15));
    let now = s.task(t.id).unwrap();
    assert_eq!((now.status.as_str(), now.runner), ("todo", None));
    // and where that time runs out first, it is left as it is: its runner has it
    let u = add(&s, "another", "", None, "x", "true");
    s.lift_hold().unwrap();
    assert!(s.claim(u.id, runner).unwrap());
    let Gate::Started { run, .. } = s.begin_run(u.id, runner, 1, "sonnet", "medium", &[]).unwrap() else { panic!("no attempt") };
    hold_fleet(&s, How::Finish).unwrap();
    s.run_end(run, "error", None, "x").unwrap();
    assert_eq!(release(&s, 1).unwrap(), 0);
    assert_eq!(s.task(u.id).unwrap().status, "running");
}
