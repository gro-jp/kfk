mod common;
use common::*;

/// a goal, a milestone under it, and tasks under that
fn tree(s: &Store, tasks: usize) -> (Task, Task, Vec<Task>) {
    let g = add(s, "goal", "goal", None);
    let m = add(s, "milestone", "", Some(g.id));
    let v = (0..tasks).map(|i| add(s, &format!("task {i}"), "", Some(m.id))).collect();
    (g, m, v)
}

/// take a task for a runner and begin an attempt, as that runner, whose agent has this process id
fn at_work(s: &Store, t: &Task, runner: i64, agent: i64) -> i64 {
    assert!(s.claim(t.id, runner).unwrap());
    let Gate::Started { run, .. } = s.begin_run(t.id, runner, 1, "sonnet", "medium", &[]).unwrap() else { panic!() };
    s.admit(run, agent).unwrap();
    run
}

#[test]
fn a_paused_ticket_holds_itself_and_everything_beneath_it() {
    let s = temp();
    let (g, m, t) = tree(&s, 1);
    let part = add(&s, "a part", "", Some(t[0].id));
    let held = |id: i64| s.held_by(id).unwrap().map(|h| h.label);
    assert_eq!([held(g.id), held(m.id), held(part.id)], [None, None, None]);
    let p = s.pause(m.id, How::IfIdle).unwrap();
    assert!(p.done && p.at_work.is_empty() && p.stop.is_empty());
    assert_eq!([held(g.id), held(m.id), held(t[0].id), held(part.id)], [None, Some("M-1".into()), Some("M-1".into()), Some("M-1".into())]);
    // nothing held is claimed, by hand or by exec, and so no attempt begins
    assert!(!s.claim(part.id, me()).unwrap() && !s.claim_queued(part.id, me()).unwrap());
    assert_eq!(s.begin_run(part.id, me(), 1, "sonnet", "medium", &[]).unwrap(), Gate::Lost);
    assert_eq!(s.task(part.id).unwrap().status, "todo");
    // the nearest paused ticket is the one that is named
    s.pause(part.id, How::Finish).unwrap();
    assert_eq!(held(part.id), Some("T-1.1".into()));
    s.resume(part.id).unwrap();
    s.resume(m.id).unwrap();
    assert_eq!(held(part.id), None);
    assert!(s.claim(part.id, me()).unwrap());
    assert!(matches!(s.begin_run(part.id, me(), 1, "sonnet", "medium", &[]).unwrap(), Gate::Started { .. }));
    // a pause is on record
    let log: Vec<(String, String)> = s.events(Some(m.id), &["paused", "resumed"], 9).unwrap().into_iter().map(|e| (e.2, e.3)).collect();
    assert_eq!(log, [("paused".to_string(), String::new()), ("resumed".to_string(), String::new())]);
    // no attempt for a ticket that is gone: it is nobody's
    assert_eq!(s.begin_run(9999, me(), 1, "sonnet", "medium", &[]).unwrap(), Gate::Lost);
}

#[test]
fn with_agents_at_work_nothing_changes_until_someone_says_how() {
    let s = temp();
    let (_, m, t) = tree(&s, 3);
    let run = at_work(&s, &t[0], 111, 4242); // an agent at work
    assert!(s.claim(t[1].id, me()).unwrap()); // claimed, its first attempt not yet begun
    let p = s.pause(m.id, How::IfIdle).unwrap();
    assert!(!p.done && p.stop.is_empty());
    assert_eq!(p.at_work.iter().map(|(t, r)| (t.label.as_str(), r.as_ref().map(|r| r.id))).collect::<Vec<_>>(), [("T-1", Some(run)), ("T-2", None)]);
    // nothing was touched: not the flag, not the task, not the attempt, and nothing is on record
    assert_eq!((s.task(m.id).unwrap().paused, s.task(t[0].id).unwrap().status, s.run(run).unwrap().status), (false, "running".to_string(), "running".to_string()));
    assert!(s.events(Some(m.id), &["paused"], 9).unwrap().is_empty());
    // the same question asked of one task, and of a ticket with nothing at work
    assert!(!s.pause(t[0].id, How::IfIdle).unwrap().done && s.pause(t[2].id, How::IfIdle).unwrap().done);
}

#[test]
fn pausing_with_stop_gives_up_the_attempts_that_are_running() {
    let s = temp();
    let (_, m, t) = tree(&s, 5);
    let run = at_work(&s, &t[0], 111, 4242); // an agent at work
    assert!(s.claim(t[1].id, me()).unwrap()); // claimed, its first attempt not yet begun
    s.set_status(t[3].id, "done", None).unwrap();
    let dropped = at_work(&s, &t[4], 333, 5151); // its agent runs on, though the task was dropped by hand meanwhile
    s.set_status(t[4].id, "cancelled", None).unwrap();
    s.run_work(run, me()).unwrap(); // what the first attempt has at work
    assert_eq!(s.at_work(m.id).unwrap().iter().map(|(t, r)| (t.label.as_str(), t.status.as_str(), r.is_some())).collect::<Vec<_>>(), [("T-1", "running", true), ("T-2", "running", false), ("T-5", "cancelled", true)]);
    let p = s.pause(m.id, How::Stop).unwrap();
    // the process of every attempt that was ended, with the runner that began it
    assert!(p.done && p.at_work.len() == 3);
    assert_eq!(p.stop.iter().map(|l| (l.pid, l.runner)).collect::<Vec<_>>(), [(4242, Some(111)), (5151, Some(333))]);
    assert_eq!(p.stop.iter().map(|l| l.work).collect::<Vec<_>>(), [Some((me(), kfk_util::started(me()).unwrap())), None], "and what each had at work");
    let now = |i: usize| { let x = s.task(t[i].id).unwrap(); (x.status, x.attempts, x.runner) };
    // the stopped attempt is not counted and its task is back in the queue; a task that was only claimed is left
    // to its runner; one that was dropped stays dropped
    assert_eq!([now(0), now(1), now(2), now(3), now(4)], [("todo".into(), 0, None), ("running".into(), 0, Some(me())), ("todo".into(), 0, None), ("done".into(), 0, None), ("cancelled".into(), 1, None)]);
    for r in [run, dropped] {
        let r = s.run(r).unwrap();
        assert_eq!((r.status.as_str(), r.note.as_str(), r.ended.is_some()), ("paused", "stopped: its ticket was paused", true));
    }
    assert_eq!(s.at_work(m.id).unwrap().iter().map(|x| x.0.label.clone()).collect::<Vec<_>>(), ["T-2"]);
    // a runner that learns of it late changes nothing: the attempt stays paused and the task is not its own
    s.run_end(run, "pass", Some(0), "check passed").unwrap();
    assert!(!s.finish(t[0].id, 111, "done", "late").unwrap());
    assert_eq!((s.run(run).unwrap().status, s.task(t[0].id).unwrap().status), ("paused".to_string(), "todo".to_string()));
    assert_eq!((s.events(None, &["requeued"], 9).unwrap().len(), s.events(Some(m.id), &["paused"], 9).unwrap()[0].3.as_str()), (1, "agents stopped"));
    // an attempt whose process was not on record yet names nothing to stop; its runner ends it when it looks
    s.resume(m.id).unwrap();
    assert!(s.claim(t[2].id, me()).unwrap());
    let Gate::Started { run: early, .. } = s.begin_run(t[2].id, me(), 1, "sonnet", "medium", &[]).unwrap() else { panic!() };
    let p = s.pause(t[2].id, How::Stop).unwrap();
    // (the attempt is named, with no process on record for it yet: there is nothing of it to signal)
    assert!(p.stop.len() == 1 && p.stop[0].run == early && p.stop[0].pid == 0 && p.stop[0].start.is_none());
    assert!(s.run(early).unwrap().status == "paused" && s.task(t[2].id).unwrap().status == "todo");
    // An attempt that outlived its claim: the task was put back by hand while its agent ran, and another runner has
    // it now. The stop ends that attempt and names its own runner; the new runner's claim is not touched.
    s.resume(m.id).unwrap();
    s.resume(t[2].id).unwrap();
    let old = at_work(&s, &t[2], 444, 6161);
    s.set_status(t[2].id, "todo", None).unwrap();
    assert!(s.claim(t[2].id, 555).unwrap());
    let p = s.pause(t[2].id, How::Stop).unwrap();
    let x = s.task(t[2].id).unwrap();
    assert_eq!((p.stop.iter().map(|l| (l.pid, l.runner)).collect::<Vec<_>>(), s.run(old).unwrap().status, x.status.as_str(), x.runner), (vec![(6161, Some(444))], "paused".to_string(), "running", Some(555)));
}

#[test]
fn pausing_without_stop_lets_an_attempt_end_and_then_holds_the_task() {
    let s = temp();
    let (_, m, t) = tree(&s, 2);
    let (pass, fail) = (at_work(&s, &t[0], 111, 4242), at_work(&s, &t[1], 222, 4343));
    let p = s.pause(m.id, How::Finish).unwrap();
    assert!(p.done && p.stop.is_empty() && p.at_work.len() == 2);
    assert_eq!((s.at_work(m.id).unwrap().len(), s.events(Some(m.id), &["paused"], 9).unwrap()[0].3.as_str()), (2, "attempts in flight finish"));
    // the attempt whose check passes finishes its task, paused or not
    s.run_end(pass, "pass", Some(0), "check passed").unwrap();
    assert!(s.finish(t[0].id, 111, "done", "check passed").unwrap());
    assert_eq!(s.task(t[0].id).unwrap().status, "done");
    // the one that fails wants another attempt and is held: its runner keeps the task and waits
    s.run_end(fail, "fail", Some(1), "check exit 1").unwrap();
    assert_eq!(s.begin_run(t[1].id, 222, 2, "opus", "high", &[]).unwrap(), Gate::Held);
    let x = s.task(t[1].id).unwrap();
    assert_eq!((x.status.as_str(), x.attempts, x.runner), ("running", 1, Some(222)));
    // resumed, the next attempt begins where the ladder had got to
    s.resume(m.id).unwrap();
    assert!(matches!(s.begin_run(t[1].id, 222, 2, "opus", "high", &[]).unwrap(), Gate::Started { .. }));
    assert_eq!(s.task(t[1].id).unwrap().attempts, 2);
}
