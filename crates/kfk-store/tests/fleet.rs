mod common;
use common::*;

/// a milestone and tasks under it
fn tree(s: &Store, tasks: usize) -> (Task, Vec<Task>) {
    let m = add(s, "milestone", "milestone", None);
    let v = (0..tasks).map(|i| add(s, &format!("task {i}"), "", Some(m.id))).collect();
    (m, v)
}

/// take a task for a runner and begin an attempt, as that runner, whose agent has this process id
fn at_work(s: &Store, t: &Task, runner: i64, agent: i64) -> i64 {
    assert!(s.claim(t.id, runner).unwrap());
    let Gate::Started { run, .. } = s.begin_run(t.id, runner, 1, "sonnet", "medium", &[]).unwrap() else { panic!() };
    s.admit(run, agent).unwrap();
    run
}

fn status(s: &Store, t: &Task) -> String {
    s.task(t.id).unwrap().status
}

#[test]
fn while_the_fleet_is_held_nothing_is_claimed_and_no_attempt_begins() {
    let s = temp();
    let (m, t) = tree(&s, 2);
    assert_eq!(s.fleet_hold().unwrap(), None);
    assert!(!s.held(t[0].id).unwrap());
    assert!(s.claim(t[1].id, me()).unwrap()); // claimed before the hold, its first attempt not begun
    // nothing is at work: held, whoever asks how
    let p = s.hold_fleet(How::IfIdle).unwrap();
    assert!(p.done && p.stop.is_empty());
    assert_eq!(p.at_work.iter().map(|(t, r)| (t.label.as_str(), r.is_some())).collect::<Vec<_>>(), [("T-2", false)]);
    let hold = s.fleet_hold().unwrap().unwrap();
    assert!(hold.how == "idle" && kfk_util::now() - hold.since < 5.0);
    assert!(s.held(t[0].id).unwrap() && s.held(m.id).unwrap());
    // nothing is claimed, by hand or by exec; and a task that a runner holds gets no attempt: its runner waits
    assert!(!s.claim(t[0].id, me()).unwrap() && !s.claim_queued(t[0].id, me()).unwrap());
    assert_eq!(s.begin_run(t[1].id, me(), 1, "sonnet", "medium", &[]).unwrap(), Gate::Held);
    assert_eq!((status(&s, &t[0]), status(&s, &t[1])), ("todo".to_string(), "running".to_string()));
    // held again: since when it was, and how is as it was last said
    s.hold_fleet(How::Finish).unwrap();
    // It says who holds it (this process, with when it started), and that the loops it ends are marked.
    let this = std::process::id() as i64;
    assert_eq!(s.fleet_hold().unwrap(), Some(Hold { since: hold.since, how: "finish".into(), pid: Some(this), born: kfk_util::started(this), marks: true }));
    // A hold that a kfk of before set says neither. Held again by this one, it names who holds it now, and its
    // loops are still the unmarked ones of before.
    s.c.execute("update hold set pid=null, born=null, marks=null", []).unwrap();
    assert_eq!(s.fleet_hold().unwrap(), Some(Hold { since: hold.since, how: "finish".into(), pid: None, born: None, marks: false }));
    s.hold_fleet(How::Finish).unwrap();
    assert_eq!(s.fleet_hold().unwrap().map(|h| (h.pid, h.marks)), Some((Some(this), false)));
    // a ticket's own pause is beside it: lifting the hold leaves a paused ticket held
    s.pause(t[0].id, How::Finish).unwrap();
    assert_eq!(s.lift_hold().unwrap().map(|h| h.since), Some(hold.since));
    assert_eq!((s.fleet_hold().unwrap(), s.lift_hold().unwrap()), (None, None));
    assert!(s.held(t[0].id).unwrap() && !s.held(t[1].id).unwrap());
    assert!(matches!(s.begin_run(t[1].id, me(), 1, "sonnet", "medium", &[]).unwrap(), Gate::Started { .. }));
    // both are on record
    let log: Vec<String> = s.events(None, &["hold"], 9).unwrap().into_iter().map(|e| e.3).collect();
    assert_eq!(log, ["", "", "", "lifted"]);
}

#[test]
fn with_attempts_running_the_fleet_is_held_only_when_it_is_said_what_becomes_of_them() {
    let s = temp();
    let (_, t) = tree(&s, 3);
    let lone = add(&s, "a task of its own", "task", None);
    let (run, other) = (at_work(&s, &t[0], 111, 4242), at_work(&s, &lone, 222, 4343));
    assert!(s.claim(t[1].id, 333).unwrap()); // claimed, its first attempt not yet begun
    // asked without saying how: it says who is at work, everywhere, and changes nothing
    let p = s.hold_fleet(How::IfIdle).unwrap();
    assert!(!p.done && p.stop.is_empty() && p.since.is_none());
    assert_eq!(p.at_work.iter().map(|(t, r)| (t.label.as_str(), r.as_ref().map(|r| r.id))).collect::<Vec<_>>(), [("T-1", Some(run)), ("T-2", None), ("T-4", Some(other))]);
    assert_eq!((s.fleet_hold().unwrap(), s.run(run).unwrap().status, status(&s, &t[0])), (None, "running".to_string(), "running".to_string()));
    assert!(s.events(None, &["hold"], 9).unwrap().is_empty());
    // finish: held, and the attempts in flight go on
    let p = s.hold_fleet(How::Finish).unwrap();
    assert!(p.done && p.stop.is_empty() && p.at_work.len() == 3);
    // (it says since when the fleet is held: by that the hold is known)
    assert!(p.since.is_some() && p.since == s.fleet_hold().unwrap().map(|h| h.since));
    assert_eq!((s.run(run).unwrap().status, s.run(other).unwrap().status), ("running".to_string(), "running".to_string()));
    assert_eq!(s.events(None, &["hold"], 9).unwrap()[0].3, "2 attempt(s) in flight");
    // stop: each attempt ends as paused and is not counted, its task is queued again, and what to stop is named
    let p = s.hold_fleet(How::Stop).unwrap();
    assert!(p.done);
    assert_eq!(p.stop.iter().map(|l| (l.run, l.pid, l.runner)).collect::<Vec<_>>(), [(run, 4242, Some(111)), (other, 4343, Some(222))]);
    for (task, attempt) in [(&t[0], run), (&lone, other)] {
        let (now, r) = (s.task(task.id).unwrap(), s.run(attempt).unwrap());
        assert_eq!((now.status.as_str(), now.attempts, now.runner, now.deaths, r.status.as_str(), r.note.as_str()), ("todo", 0, None, 0, "paused", "stopped: the fleet was taken down"));
        assert_eq!(s.events(Some(task.id), &["requeued"], 9).unwrap()[0].3, "the fleet was taken down");
    }
    assert_eq!((s.fleet_hold().unwrap().unwrap().how, s.events(None, &["hold"], 9).unwrap()[1].3.clone()), ("stop".to_string(), "2 agent(s) stopped".to_string()));
    // the task that was only claimed is left to its runner by that: it is let go of by itself (below)
    assert_eq!((status(&s, &t[1]), s.task(t[1].id).unwrap().runner), ("running".to_string(), Some(333)));
}

#[test]
fn the_agents_are_ended_only_under_the_hold_that_was_set() {
    let s = temp();
    let (_, t) = tree(&s, 2);
    let run = at_work(&s, &t[0], 111, 4242);
    // held, to let the attempt finish
    let since = s.hold_fleet(How::Finish).unwrap().since.unwrap();
    // Lifted meanwhile (a kfk up in another terminal): the one who held it ends nothing now, and does not hold the
    // fleet again.
    s.lift_hold().unwrap();
    assert!(s.cut_fleet(since).unwrap().is_none());
    assert_eq!((s.fleet_hold().unwrap(), s.run(run).unwrap().status), (None, "running".to_string()));
    // Nor under a hold that was set after: that one is another's.
    std::thread::sleep(std::time::Duration::from_millis(5));
    let later = s.hold_fleet(How::Finish).unwrap().since.unwrap();
    assert!(later > since && s.cut_fleet(since).unwrap().is_none());
    assert_eq!((s.fleet_hold().unwrap().unwrap().how, s.run(run).unwrap().status), ("finish".to_string(), "running".to_string()));
    // Under its own hold each attempt ends as paused and is not counted, and what to stop is named.
    let p = s.cut_fleet(later).unwrap().unwrap();
    assert!(p.done && p.since == Some(later) && p.at_work.len() == 1);
    assert_eq!(p.stop.iter().map(|l| (l.run, l.pid, l.runner)).collect::<Vec<_>>(), [(run, 4242, Some(111))]);
    assert_eq!((s.fleet_hold().unwrap().unwrap().how, s.run(run).unwrap().status, status(&s, &t[0])), ("stop".to_string(), "paused".to_string(), "todo".to_string()));
    assert_eq!(s.events(None, &["hold"], 9).unwrap().last().unwrap().3, "1 agent(s) stopped");
    // (with nothing at work there is nothing to end)
    assert!(s.cut_fleet(later).unwrap().unwrap().stop.is_empty());
    assert_eq!(s.events(None, &["hold"], 9).unwrap().last().unwrap().3, "");
}

#[test]
fn a_task_that_a_runner_holds_with_no_attempt_is_let_go_and_no_death_is_counted() {
    let s = temp();
    let (_, t) = tree(&s, 3);
    let run = at_work(&s, &t[0], 111, 4242);
    assert!(s.claim(t[1].id, 222).unwrap());
    s.waiting(t[1].id, 222, "waiting: no account has headroom for sonnet; earliest reset in 2h").unwrap();
    // not of a fleet that is not held: its runner is about to begin
    assert!(matches!(s.release_claimed().unwrap(), (let_go, 0) if let_go.is_empty()));
    assert_eq!((status(&s, &t[1]), s.task(t[1].id).unwrap().runner), ("running".to_string(), Some(222)));
    s.hold_fleet(How::Finish).unwrap();
    let (let_go, left) = s.release_claimed().unwrap();
    assert!(let_go.iter().map(|t| (t.label.as_str(), t.runner)).eq([("T-2", Some(222))]) && left == 0);
    // queued again, nobody's, with nothing counted against it; what it was waiting for is said no longer
    let now = s.task(t[1].id).unwrap();
    assert_eq!((now.status.as_str(), now.runner, now.attempts, now.deaths, now.result.as_str()), ("todo", None, 0, 0, ""));
    assert_eq!(s.events(Some(t[1].id), &["requeued"], 9).unwrap()[0].3, "the fleet was taken down");
    // its runner finds it gone, and leaves
    assert_eq!(s.begin_run(t[1].id, 222, 1, "sonnet", "medium", &[]).unwrap(), Gate::Lost);
    // a task with an attempt running stays its runner's, and one that is queued is not touched
    assert_eq!((status(&s, &t[0]), s.run(run).unwrap().status, status(&s, &t[2])), ("running".to_string(), "running".to_string(), "todo".to_string()));
    assert!(matches!(s.release_claimed().unwrap(), (let_go, 0) if let_go.is_empty()));
    // and once the hold is lifted nothing is let go of any more, whoever still asks for it
    s.run_end(run, "fail", Some(1), "").unwrap();
    s.lift_hold().unwrap();
    assert!(matches!(s.release_claimed().unwrap(), (let_go, 0) if let_go.is_empty()));
    assert_eq!((status(&s, &t[0]), s.task(t[0].id).unwrap().runner), ("running".to_string(), Some(111)));
}

#[test]
fn a_task_whose_attempt_has_just_ended_without_a_verdict_is_left_to_its_runner_for_its_last_word() {
    let s = temp();
    let (_, t) = tree(&s, 3);
    let (error, limit, fail) = (at_work(&s, &t[0], 111, 4242), at_work(&s, &t[1], 222, 4243), at_work(&s, &t[2], 333, 4244));
    s.hold_fleet(How::Finish).unwrap();
    // Each attempt ends, and its task is still its runner's. After an error the runner sets the task aside, and after
    // a usage limit it takes the attempt off the count: both a moment later, so neither task is taken from it yet.
    // After a check that failed the runner has no more to say: that task is let go of at once.
    s.run_end(error, "error", None, "its process ended without a verdict").unwrap();
    s.run_end(limit, "limit", None, "").unwrap();
    s.run_end(fail, "fail", Some(1), "check exit 1").unwrap();
    let (let_go, left) = s.release_claimed().unwrap();
    assert!(let_go.iter().map(|t| t.label.as_str()).eq(["T-3"]) && left == 2);
    assert_eq!([status(&s, &t[0]), status(&s, &t[1]), status(&s, &t[2])], ["running", "running", "todo"]);
    // the runners give their word: the one is set aside, the other's attempt is not counted, and it waits again
    s.finish(t[0].id, 111, "blocked", "kfk could not run it").unwrap();
    s.unattempt(t[1].id, 222).unwrap();
    assert_eq!((status(&s, &t[0]), s.task(t[1].id).unwrap().attempts), ("blocked".to_string(), 0));
    assert_eq!(s.release_claimed().unwrap().1, 1);
    // once that moment has passed, a task that is still held is let go of like any other
    s.c.execute("update runs set ended=ended-?1", [SETTLE_S + 1.0]).unwrap();
    let (let_go, left) = s.release_claimed().unwrap();
    assert!(let_go.iter().map(|t| t.label.as_str()).eq(["T-2"]) && left == 0);
    assert_eq!([status(&s, &t[0]), status(&s, &t[1])], ["blocked", "todo"]);
}

#[test]
fn the_loop_of_a_ticket_is_on_record_with_how_many_runners_it_was_asked_for() {
    let s = temp();
    assert!(s.exec_loops().unwrap().is_empty());
    let alive = |_: i64, _: Option<i64>| true;
    assert_eq!(s.exec_loop_take(7, 300, Some(1), 0, &alive).unwrap(), None);
    s.exec_loop_put(9, 400, None, 3).unwrap();
    assert_eq!(s.exec_loops().unwrap(), [Loop { task: 7, pid: 300, born: Some(1), jobs: 0, down: false }, Loop { task: 9, pid: 400, born: None, jobs: 3, down: false }]);
    // A loop that kfk down ends is marked, by its process: a loop that took the ticket since is another one. The
    // mark goes when a loop takes the record.
    s.exec_loop_down(7, 301).unwrap();
    assert!(!s.exec_loops().unwrap()[0].down);
    s.exec_loop_down(7, 300).unwrap();
    assert_eq!(s.exec_loops().unwrap().iter().map(|l| l.down).collect::<Vec<_>>(), [true, false]);
    // The same process that takes its loop again (it goes on as the kfk that was installed since) leaves its record
    // as it is, with the mark: kfk down ends it next, and kfk up is to start it again.
    assert_eq!(s.exec_loop_take(7, 300, Some(1), 4, &alive).unwrap(), None);
    assert_eq!(s.exec_loops().unwrap()[0], Loop { task: 7, pid: 300, born: Some(1), jobs: 0, down: true });
    // Not a process that only has the id of the one on record, which is gone: it started at another time, and where
    // the system does not say when a process started nothing tells the two apart. It takes the record.
    let gone = |_: i64, _: Option<i64>| false;
    assert_eq!(s.exec_loop_take(7, 300, Some(5), 0, &gone).unwrap(), None);
    assert_eq!(s.exec_loops().unwrap()[0], Loop { task: 7, pid: 300, born: Some(5), jobs: 0, down: false });
    s.exec_loop_down(9, 400).unwrap();
    assert_eq!(s.exec_loop_take(9, 400, None, 3, &gone).unwrap(), None);
    assert_eq!(s.exec_loops().unwrap()[1], Loop { task: 9, pid: 400, born: None, jobs: 3, down: false });
    s.exec_loop_down(7, 300).unwrap();
    s.exec_loop_put(7, 500, Some(2), 0).unwrap();
    assert_eq!(s.exec_loops().unwrap()[0], Loop { task: 7, pid: 500, born: Some(2), jobs: 0, down: false });
    // a record from before the number was kept reads as "as many as max_agents allows"
    s.c.execute("update loops set jobs=null where task=9", []).unwrap();
    assert_eq!(s.exec_loops().unwrap()[1].jobs, 0);
    // taken off whoever's it is, when its ticket has nothing left to run
    s.exec_loop_drop(7).unwrap();
    s.exec_loop_drop(8).unwrap();
    assert_eq!(s.exec_loops().unwrap().iter().map(|l| l.task).collect::<Vec<_>>(), [9]);
}

#[test]
fn a_seat_says_whether_its_node_is_in_a_turn_and_which_hold_it_was_told_of() {
    let s = temp();
    s.put_seat("o1", "orch", "opus", "high").unwrap();
    s.seat_started("o1", "A", 1).unwrap();
    let o = |s: &Store| s.seat("o1").unwrap().unwrap();
    assert_eq!((o(&s).turn, o(&s).wound), (None, None));
    s.seat_in_turn("o1", true).unwrap();
    let since = o(&s).turn.unwrap();
    assert!(kfk_util::now() - since < 5.0);
    // open since when it was first seen so
    s.c.execute("update seats set turn=turn-30 where seat='o1'", []).unwrap();
    s.seat_in_turn("o1", true).unwrap();
    assert_eq!(o(&s).turn, Some(since - 30.0));
    s.seat_in_turn("o1", false).unwrap();
    assert_eq!(o(&s).turn, None);
    s.seat_wound("o1", 1234.5).unwrap();
    assert_eq!(o(&s).wound, Some(1234.5));
    // a node that starts is in no turn: the one it was in was cut short
    s.seat_in_turn("o1", true).unwrap();
    s.seat_started("o1", "A", 2).unwrap();
    assert_eq!((o(&s).turn, o(&s).wound), (None, Some(1234.5)));
}
