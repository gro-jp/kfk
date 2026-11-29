mod common;
use common::*;

/// a goal, a milestone under it, and tasks under that
fn tree(s: &Store, tasks: usize) -> (Task, Task, Vec<Task>) {
    let g = add(s, "goal", "goal", None);
    let m = add(s, "milestone", "", Some(g.id));
    let v = (0..tasks).map(|i| add(s, &format!("task {i}"), "", Some(m.id))).collect();
    (g, m, v)
}

/// claim a task as a runner would and begin an attempt whose agent has this process id
fn at_work(s: &Store, t: &Task, runner: i64, agent: i64) -> i64 {
    assert!(s.claim(t.id).unwrap());
    s.set_runner(t.id, runner).unwrap();
    let Gate::Started { run, .. } = s.begin_run(t.id, 1, "sonnet", "medium", &[]).unwrap() else { panic!() };
    s.run_pid(run, agent).unwrap();
    run
}

#[test]
fn a_paused_ticket_holds_itself_and_everything_beneath_it() {
    let s = temp();
    let (g, m, t) = tree(&s, 1);
    let part = add(&s, "a part", "", Some(t[0].id));
    let held = |id: i64| s.held_by(id).unwrap().map(|h| h.label);
    assert_eq!([held(g.id), held(m.id), held(part.id)], [None, None, None]);
    assert!(s.pause(m.id, false).unwrap().is_empty());
    assert_eq!([held(g.id), held(m.id), held(t[0].id), held(part.id)], [None, Some("M-1".into()), Some("M-1".into()), Some("M-1".into())]);
    // nothing held is claimed, and no attempt begins
    assert!(!s.claim(part.id).unwrap());
    assert_eq!(s.begin_run(part.id, 1, "sonnet", "medium", &[]).unwrap(), Gate::Held);
    assert_eq!(s.task(part.id).unwrap().status, "todo");
    // the nearest paused ticket is the one that is named
    s.pause(part.id, false).unwrap();
    assert_eq!(held(part.id), Some("T-1.1".into()));
    s.resume(part.id).unwrap();
    s.resume(m.id).unwrap();
    assert_eq!(held(part.id), None);
    assert!(s.claim(part.id).unwrap());
    assert!(matches!(s.begin_run(part.id, 1, "sonnet", "medium", &[]).unwrap(), Gate::Started { .. }));
    // a pause is on record, with how it was made
    let log: Vec<(String, String)> = s.events(Some(m.id), &["paused", "resumed"], 9).unwrap().into_iter().map(|e| (e.2, e.3)).collect();
    assert_eq!(log, [("paused".to_string(), "attempts in flight finish".to_string()), ("resumed".to_string(), String::new())]);
    // an attempt for a ticket that is gone is still let through, as before
    assert!(matches!(s.begin_run(9999, 1, "sonnet", "medium", &[]).unwrap(), Gate::Started { .. }));
}

#[test]
fn pausing_with_stop_gives_up_what_agents_are_doing() {
    let s = temp();
    let (_, m, t) = tree(&s, 4);
    let run = at_work(&s, &t[0], 111, 4242); // an agent at work
    assert!(s.claim(t[1].id).unwrap()); // claimed, its first attempt not yet begun
    s.set_status(t[3].id, "done", None).unwrap();
    let busy: Vec<(String, Option<i64>)> = s.at_work(m.id).unwrap().into_iter().map(|(t, r)| (t.label, r.map(|r| r.id))).collect();
    assert_eq!(busy, [("T-1".to_string(), Some(run)), ("T-2".to_string(), None)]);
    assert_eq!(s.pause(m.id, true).unwrap(), vec![4242]);
    let now = |i: usize| { let x = s.task(t[i].id).unwrap(); (x.status, x.attempts, x.runner) };
    assert_eq!([now(0), now(1), now(2), now(3)], [("todo".into(), 0, None), ("todo".into(), 0, None), ("todo".into(), 0, None), ("done".into(), 0, None)]);
    let r = s.run(run).unwrap();
    assert_eq!((r.status.as_str(), r.note.as_str(), r.ended.is_some()), ("paused", "stopped: its ticket was paused", true));
    assert!(s.at_work(m.id).unwrap().is_empty());
    // a runner that learns of it late changes nothing: the attempt stays paused and the task is not its own
    s.run_end(run, "pass", Some(0), "check passed").unwrap();
    s.finish(t[0].id, "done", "late").unwrap();
    assert_eq!((s.run(run).unwrap().status, s.task(t[0].id).unwrap().status), ("paused".to_string(), "todo".to_string()));
    assert_eq!(s.events(None, &["requeued"], 9).unwrap().len(), 2);
    assert_eq!(s.events(Some(m.id), &["paused"], 9).unwrap()[0].3, "agents stopped");
    // pausing the task itself stops its own agent
    s.resume(m.id).unwrap();
    at_work(&s, &t[2], 222, 5151);
    assert_eq!(s.pause(t[2].id, true).unwrap(), vec![5151]);
}

#[test]
fn pausing_without_stop_lets_an_attempt_end_and_then_holds_the_task() {
    let s = temp();
    let (_, m, t) = tree(&s, 2);
    let (pass, fail) = (at_work(&s, &t[0], 111, 4242), at_work(&s, &t[1], 222, 4343));
    assert!(s.pause(m.id, false).unwrap().is_empty());
    assert_eq!(s.at_work(m.id).unwrap().len(), 2);
    // the attempt whose check passes finishes its task, paused or not
    s.run_end(pass, "pass", Some(0), "check passed").unwrap();
    s.finish(t[0].id, "done", "check passed").unwrap();
    assert_eq!(s.task(t[0].id).unwrap().status, "done");
    // the one that fails wants another attempt, is refused, and gives its task back with the attempt counted
    s.run_end(fail, "fail", Some(1), "check exit 1").unwrap();
    assert_eq!(s.begin_run(t[1].id, 2, "opus", "high", &[]).unwrap(), Gate::Held);
    s.release(t[1].id).unwrap();
    let x = s.task(t[1].id).unwrap();
    assert_eq!((x.status.as_str(), x.attempts, x.runner), ("todo", 1, None));
    s.release(t[0].id).unwrap(); // only a running task is given back
    assert_eq!(s.task(t[0].id).unwrap().status, "done");
}
