mod common;
use common::*;
use std::cell::{Cell, RefCell};

#[test]
fn a_claim_is_exclusive_names_the_runner_and_needs_a_check() {
    let s = temp();
    let a = s.add_task(&t("x", None)).unwrap();
    let other = Store::open(&s.kh).unwrap();
    assert!(s.claim(a, 77).unwrap());
    assert!(!other.claim(a, 78).unwrap());
    // the task is running under the winner from the same moment
    let x = s.task(a).unwrap();
    assert_eq!((x.status.as_str(), x.runner, s.mine(a, 77).unwrap(), s.mine(a, 78).unwrap()), ("running", Some(77), true, false));
    let b = s.add_task(&Task { chk: " ".into(), ..t("no check", None) }).unwrap();
    assert!(s.claim(b, 77).is_err() && s.claim(99, 77).is_err() && s.claim_queued(b, 77).is_err());
    // only that runner's words count: what another one says about the task changes nothing, and is put on record
    s.waiting(a, 78, "waiting: not mine to say").unwrap();
    s.c.execute("update tasks set attempts=2 where id=?1", [a]).unwrap();
    s.unattempt(a, 78).unwrap();
    assert_eq!(s.begin_run(a, 78, 1, "opus", "high", &[]).unwrap(), Gate::Lost);
    assert!(!s.finish(a, 78, "done", "I did it").unwrap());
    let x = s.task(a).unwrap();
    assert_eq!((x.status.as_str(), x.result.as_str(), x.attempts, x.runner, s.runs_of(a).unwrap().len()), ("running", "", 2, Some(77), 0));
    s.waiting(a, 77, "waiting: no account").unwrap();
    s.unattempt(a, 77).unwrap();
    assert_eq!((s.task(a).unwrap().result.as_str(), s.task(a).unwrap().attempts), ("waiting: no account", 1));
    assert!(s.finish(a, 77, "failed", "nope").unwrap());
    // a failed task can be run again, from attempt 0
    s.c.execute("update tasks set attempts=3 where id=?1", [a]).unwrap();
    assert!(s.claim(a, 79).unwrap());
    assert_eq!(s.task(a).unwrap().attempts, 0);
    assert!(s.finish(a, 79, "done", "ok").unwrap());
    assert!(!s.finish(a, 79, "failed", "late").unwrap()); // no longer running
    assert_eq!((s.task(a).unwrap().status.as_str(), s.task(a).unwrap().runner), ("done", None));
    assert!(!s.claim(a, 80).unwrap());
    let late: Vec<String> = s.events(Some(a), &["late-verdict"], 9).unwrap().into_iter().map(|e| e.3).collect();
    assert_eq!(late, ["done from runner 78, whose task this no longer is: I did it", "failed from runner 79, whose task this no longer is: late"]);
    assert_eq!(s.events(Some(a), &["failed", "done"], 9).unwrap().len(), 2);
    // exec takes what is queued and nothing else; a task that was blocked or failed is run again by hand only
    let q = s.add_task(&t("blocked meanwhile", None)).unwrap();
    s.set_status(q, "blocked", Some("needs owner: which region?")).unwrap();
    assert!(!s.claim_queued(q, 81).unwrap() && s.task(q).unwrap().status == "blocked");
    assert!(s.claim(q, 81).unwrap());
    let r = s.add_task(&t("queued", None)).unwrap();
    assert!(s.claim_queued(r, 82).unwrap() && s.mine(r, 82).unwrap());
    // giving up on a task that waits to start is one step, and only while it still waits
    let w = s.add_task(&t("its runner cannot live", None)).unwrap();
    assert!(s.block_queued(w, "kfk: its runner died 3 times").unwrap() && !s.block_queued(w, "again").unwrap());
    assert_eq!((s.task(w).unwrap().status.as_str(), s.task(w).unwrap().result.as_str(), s.events(Some(w), &["blocked"], 9).unwrap().len()), ("blocked", "kfk: its runner died 3 times", 1));
    assert!(!s.block_queued(r, "not while someone has it").unwrap() && s.mine(r, 82).unwrap() && s.task(r).unwrap().result.is_empty());
    // a kfk up to v0.0.2 claims for nobody; the runner it starts takes the task, once
    let old = s.add_task(&t("claimed by an older kfk", None)).unwrap();
    assert!(!s.take_over(old, 90).unwrap()); // not while it is only queued
    s.c.execute("update tasks set status='running' where id=?1", [old]).unwrap();
    assert!(s.take_over(old, 90).unwrap() && !s.take_over(old, 91).unwrap());
    assert_eq!(s.task(old).unwrap().runner, Some(90));
}

/// take a task for a runner and begin an attempt, as that runner, whose agent has this process id
fn at_work(s: &Store, id: i64, runner: i64, agent: i64) -> i64 {
    assert!(s.claim(id, runner).unwrap());
    let Gate::Started { run, .. } = s.begin_run(id, runner, 1, "opus", "high", &[]).unwrap() else { panic!() };
    s.run_pid(run, agent).unwrap();
    run
}

#[test]
fn what_a_dead_runner_left_is_recovered_and_its_agent_is_stopped() {
    let s = temp();
    let add = |title: &str| s.add_task(&t(title, None)).unwrap();
    let stopped = RefCell::new(vec![]);
    let stop = |p: i64| stopped.borrow_mut().push(p);
    let alive = |p: i64| p == 222; // the only runner that lives
    let now = |id: i64| { let x = s.task(id).unwrap(); (x.status, x.attempts, x.runner) };
    let (a, b) = (add("dead runner, its agent lives on"), add("live runner"));
    let (ra, rb) = (at_work(&s, a, 111, 333), at_work(&s, b, 222, 444));
    assert_eq!((s.reconcile(&alive, &stop).unwrap(), stopped.take()), (1, vec![333]));
    // the task is back in the queue, the attempt is lost and not counted; the live runner's is not touched
    assert_eq!([now(a), now(b)], [("todo".into(), 0, None), ("running".into(), 1, Some(222))]);
    assert_eq!((s.run(ra).unwrap().status, s.run(ra).unwrap().note, s.run(rb).unwrap().status), ("lost".into(), "its runner died".into(), "running".to_string()));
    assert_eq!((s.reconcile(&alive, &stop).unwrap(), stopped.take()), (0, vec![]));
    // a runner that died between two attempts: back in the queue, and the attempt it had finished stays counted
    let c = add("died between attempts");
    let rc = at_work(&s, c, 555, 666);
    s.run_end(rc, "fail", Some(1), "check exit 1").unwrap();
    assert_eq!((s.reconcile(&alive, &stop).unwrap(), stopped.take(), now(c)), (1, vec![], ("todo".into(), 1, None)));
    // a task a kfk from before v0.0.3 claimed for nobody, and no runner took; and an attempt from then, which
    // names no runner, under a runner that died
    let (d, e) = (add("claimed for nobody"), add("an attempt that names no runner"));
    s.c.execute("update tasks set status='running' where id=?1", [d]).unwrap();
    let re = at_work(&s, e, 777, 888);
    s.c.execute("update runs set runner=null where id=?1", [re]).unwrap();
    assert_eq!((s.reconcile(&alive, &stop).unwrap(), stopped.take(), now(d), now(e)), (2, vec![888], ("todo".into(), 0, None), ("todo".into(), 0, None)));
    assert_eq!(s.events(None, &["requeued"], 9).unwrap().into_iter().map(|x| x.3).collect::<Vec<_>>(), ["runner died", "runner died", "no runner took it", "runner died"]);
    // an attempt whose runner died after its task was dropped by hand: lost, its agent stopped, the task as it was set
    let f = add("dropped while its agent ran");
    let rf = at_work(&s, f, 999, 1010);
    s.set_status(f, "cancelled", None).unwrap();
    assert_eq!((s.reconcile(&alive, &stop).unwrap(), stopped.take(), now(f), s.run(rf).unwrap().status), (0, vec![1010], ("cancelled".into(), 1, None), "lost".to_string()));
    assert!(s.running().unwrap().iter().all(|r| r.id == rb)); // nothing but the live attempt counts against max_agents
}

#[test]
fn a_recovery_that_was_overtaken_changes_nothing_and_stops_nobody() {
    let s = temp();
    let other = Store::open(&s.kh).unwrap();
    let (g, h) = (s.add_task(&t("requeued and taken again meanwhile", None)).unwrap(), s.add_task(&t("its attempt ended meanwhile", None)).unwrap());
    let rg = at_work(&s, g, 123, 1111);
    let rh = at_work(&s, h, 456, 2222);
    s.set_status(h, "cancelled", None).unwrap();
    let stopped = RefCell::new(vec![]);
    let (first, second) = (Cell::new(true), Cell::new(true));
    // Between the look and the act, someone else gets there first. When this recovery asks after runner 123,
    // another process has just recovered the task and a new, living runner (222) has begun an attempt on it. When
    // it asks after runner 456, that runner's attempt has just been ended by its own agent's last word.
    let alive = |p: i64| {
        if p == 123 && first.replace(false) {
            other.reconcile(&|p| p != 123, &|_| {}).unwrap();
            assert_eq!(at_work(&other, g, 222, 3333), rh + 1);
        }
        if p == 456 && second.replace(false) {
            other.run_end(rh, "pass", Some(0), "check passed").unwrap();
        }
        p == 222
    };
    assert_eq!(s.reconcile(&alive, &|p| stopped.borrow_mut().push(p)).unwrap(), 0);
    let x = s.task(g).unwrap();
    assert_eq!((x.status.as_str(), x.runner, x.attempts, stopped.take()), ("running", Some(222), 1, vec![]));
    assert_eq!([s.run(rg).unwrap().status, s.run(rh).unwrap().status, s.run(rh + 1).unwrap().status], ["lost", "pass", "running"]);
}
