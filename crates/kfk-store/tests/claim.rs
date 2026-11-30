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
    let stop = |l: Left| stopped.borrow_mut().push(l.pid);
    let alive = |p: i64, _: Option<i64>| p == 222; // the only runner that lives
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
    let alive = |p: i64, _: Option<i64>| {
        if p == 123 && first.replace(false) {
            other.reconcile(&|p, _| p != 123, &|_| {}).unwrap();
            assert_eq!(at_work(&other, g, 222, 3333), rh + 1);
        }
        if p == 456 && second.replace(false) {
            other.run_end(rh, "pass", Some(0), "check passed").unwrap();
        }
        p == 222
    };
    assert_eq!(s.reconcile(&alive, &|l: Left| stopped.borrow_mut().push(l.pid)).unwrap(), 0);
    let x = s.task(g).unwrap();
    assert_eq!((x.status.as_str(), x.runner, x.attempts, stopped.take()), ("running", Some(222), 1, vec![]));
    assert_eq!([s.run(rg).unwrap().status, s.run(rh).unwrap().status, s.run(rh + 1).unwrap().status], ["lost", "pass", "running"]);
}

/// a process id is given out again; with when the process started it names one process for good
#[test]
fn a_runner_and_its_agent_are_known_by_their_process_id_and_their_start() {
    let s = temp();
    let (me, born) = (std::process::id() as i64, kfk_util::started(std::process::id() as i64));
    assert!(born.is_some());
    let (a, b) = (s.add_task(&t("run by a real process", None)).unwrap(), s.add_task(&t("run by a process that is not there", None)).unwrap());
    // the claim records when the runner started, where that can be told; and each attempt it begins carries it on
    assert!(s.claim(a, me).unwrap() && s.claim(b, 99_999_999).unwrap());
    assert_eq!((s.task(a).unwrap().runner_start, s.task(b).unwrap().runner_start), (born, None));
    assert_eq!(s.all_tasks().unwrap().iter().find(|x| x.id == a).unwrap().runner_start, born, "read with every ticket at once, too");
    let Gate::Started { run, .. } = s.begin_run(a, me, 1, "opus", "high", &[]).unwrap() else { panic!() };
    s.run_pid(run, me).unwrap();
    let r = s.run(run).unwrap();
    assert_eq!((r.runner, r.runner_start, r.pid, r.pid_start), (Some(me), born, Some(me), born));
    // recovery asks after the runner by both, and is told what to stop by both
    let asked = RefCell::new(vec![]);
    let left = RefCell::new(vec![]);
    let gone = |p: i64, at: Option<i64>| { asked.borrow_mut().push((p, at)); false };
    assert_eq!(s.reconcile(&gone, &|l: Left| left.borrow_mut().push(l)).unwrap(), 2);
    assert!(asked.borrow().contains(&(me, born)) && asked.borrow().contains(&(99_999_999, None)));
    // what it left is named by the attempt's mark, which every attempt has, and by the process on record
    let mark = r.mark.clone().expect("a mark");
    assert_eq!(mark.len(), 24);
    assert_eq!(left.take(), [Left { mark: Some(mark), pid: me, start: born, runner: None, runner_start: None }]);
    // a task that has no runner any more has no runner's start either: after a recovery, a verdict, a hand's change
    assert_eq!(s.task(a).unwrap().runner_start, None);
    assert!(s.claim(a, me).unwrap() && s.finish(a, me, "blocked", "x").unwrap());
    assert_eq!((s.task(a).unwrap().runner, s.task(a).unwrap().runner_start), (None, None));
    assert!(s.claim(a, me).unwrap());
    s.set_status(a, "todo", None).unwrap();
    assert_eq!(s.task(a).unwrap().runner_start, None);
    // one that a kfk before v0.0.3 claimed for nobody, taken over by its runner
    s.c.execute("update tasks set status='running' where id=?1", [a]).unwrap();
    assert!(s.take_over(a, me).unwrap());
    assert_eq!(s.task(a).unwrap().runner_start, born);
    // A kfk from before this version, still at work beside this one, writes the runner's process id alone. The
    // start that stands in the row is then another runner's: it is not taken for the new one's, which would make
    // a live runner look dead.
    s.c.execute("update tasks set runner=4242 where id=?1", [a]).unwrap();
    let x = s.task(a).unwrap();
    assert_eq!((x.runner, x.runner_start), (Some(4242), None));
    let Gate::Started { run, .. } = s.begin_run(a, 4242, 2, "opus", "high", &[]).unwrap() else { panic!() };
    assert_eq!(s.run(run).unwrap().runner_start, None);
    s.c.execute("update tasks set runner_born='not a record' where id=?1", [a]).unwrap();
    assert_eq!(s.task(a).unwrap().runner_start, None);
}

/// "the check passed" and "the task is done" are one write: a runner that dies in between leaves both or neither
#[test]
fn a_passed_attempt_and_its_done_task_are_written_together() {
    let s = temp();
    let (a, b, c) = (s.add_task(&t("passes", None)).unwrap(), s.add_task(&t("passes after it was taken away", None)).unwrap(), s.add_task(&t("passes after it was paused and stopped", None)).unwrap());
    let ra = at_work(&s, a, 111, 1001);
    assert!(s.pass(ra, a, 111, "check passed", "branch kfk/T1, check passed on attempt 1").unwrap());
    let (x, r) = (s.task(a).unwrap(), s.run(ra).unwrap());
    assert_eq!((x.status.as_str(), x.runner, x.result.as_str(), r.status.as_str(), r.check_rc, r.note.as_str()), ("done", None, "branch kfk/T1, check passed on attempt 1", "pass", Some(0), "check passed"));
    // the task was dropped by hand while the check ran: the attempt did pass, the task stays as it was set, and
    // the verdict that came late is on record
    let rb = at_work(&s, b, 222, 1002);
    s.set_status(b, "cancelled", None).unwrap();
    assert!(!s.pass(rb, b, 222, "check passed", "x").unwrap());
    assert_eq!((s.task(b).unwrap().status, s.run(rb).unwrap().status), ("cancelled".to_string(), "pass".to_string()));
    assert_eq!(s.events(Some(b), &["late-verdict"], 3).unwrap().len(), 1);
    // paused and stopped while the check ran: the attempt keeps the end the pause gave it
    let rc = at_work(&s, c, 333, 1003);
    assert!(s.pause(c, How::Stop).unwrap().done);
    assert!(!s.pass(rc, c, 333, "check passed", "x").unwrap());
    assert_eq!((s.task(c).unwrap().status, s.run(rc).unwrap().status), ("todo".to_string(), "paused".to_string()));
    // an attempt that has ended takes no new process: what a runner says after its task was taken away is not
    // what gets stopped later
    s.run_pid(rc, 4040).unwrap();
    assert_eq!(s.run(rc).unwrap().pid, Some(1003));
}

/// the two writes really are one: if the task cannot be closed, the attempt is not marked passed either
#[test]
fn a_pass_that_cannot_close_its_task_does_not_end_the_attempt() {
    let s = temp();
    let a = s.add_task(&t("cannot be closed", None)).unwrap();
    let ra = at_work(&s, a, 111, 1001);
    s.c.execute_batch("create trigger no_done before update of status on tasks when new.status='done' begin select raise(abort, 'not today'); end;").unwrap();
    assert!(s.pass(ra, a, 111, "check passed", "x").is_err());
    assert_eq!((s.run(ra).unwrap().status, s.task(a).unwrap().status), ("running".to_string(), "running".to_string()), "neither, not one of the two");
}

/// one attempt at a time in a task's worktree, whatever was done to the task by hand meanwhile
#[test]
fn a_task_put_back_by_hand_while_its_agent_works_waits_for_that_attempt() {
    let s = temp();
    let a = s.add_task(&t("reopened while its agent works", None)).unwrap();
    let old = at_work(&s, a, 111, 1001);
    s.set_status(a, "todo", None).unwrap(); // kfk task reopen: the task is nobody's, its attempt runs on
    assert!(s.claim(a, 222).unwrap());
    assert_eq!(s.begin_run(a, 222, 1, "opus", "high", &[]).unwrap(), Gate::Busy);
    // the first attempt ends with its verdict, which comes late and changes nothing; then the second begins
    assert!(!s.pass(old, a, 111, "check passed", "x").unwrap());
    let Gate::Started { run, .. } = s.begin_run(a, 222, 1, "opus", "high", &[]).unwrap() else { panic!() };
    assert_ne!(s.run(run).unwrap().mark, s.run(old).unwrap().mark, "each attempt has a mark of its own");
    // what is noted on an attempt after its verdict is added to what is there
    s.run_noted(old, "left running: postgres (77)").unwrap();
    s.run_noted(run, "left running: adb (78)").unwrap();
    assert_eq!((s.run(old).unwrap().note, s.run(run).unwrap().note), ("check passed; left running: postgres (77)".to_string(), "left running: adb (78)".to_string()));
}

/// a runner that dies is a death counted against its task, whoever notices; a verdict or a hand's decision clears it
#[test]
fn runner_deaths_are_counted_against_the_task_until_someone_decides_on_it() {
    let s = temp();
    let a = s.add_task(&t("its runners keep dying", None)).unwrap();
    let dead = |_: i64, _: Option<i64>| false;
    let deaths = || s.task(a).unwrap().deaths;
    for n in 1..=3 {
        assert!(s.claim_queued(a, 100 + n).unwrap());
        assert_eq!((s.reconcile(&dead, &|_| {}).unwrap(), deaths()), (1, n));
    }
    assert_eq!(s.all_tasks().unwrap().iter().find(|x| x.id == a).unwrap().deaths, 3, "read with every ticket at once, too");
    // a runner's verdict clears the count; so does a decision by hand, and taking up a task that was set aside
    assert!(s.claim_queued(a, 200).unwrap() && s.finish(a, 200, "blocked", "x").unwrap());
    assert_eq!(deaths(), 0);
    s.c.execute("update tasks set deaths=3, status='blocked' where id=?1", [a]).unwrap();
    assert!(s.claim(a, 201).unwrap());
    assert_eq!(deaths(), 0);
    s.c.execute("update tasks set deaths=2 where id=?1", [a]).unwrap();
    s.set_status(a, "todo", None).unwrap();
    assert_eq!(deaths(), 0);
    // a task that a kfk before v0.0.3 claimed for nobody and that no runner took is put back, and is no death
    s.c.execute("update tasks set status='running' where id=?1", [a]).unwrap();
    assert_eq!((s.reconcile(&dead, &|_| {}).unwrap(), deaths()), (1, 0));
    // an attempt that never got as far as a process is still named by its mark, for what it may have started
    assert!(s.claim(a, 300).unwrap());
    let Gate::Started { run, .. } = s.begin_run(a, 300, 1, "opus", "high", &[]).unwrap() else { panic!() };
    let left = RefCell::new(vec![]);
    assert_eq!(s.reconcile(&dead, &|l: Left| left.borrow_mut().push(l)).unwrap(), 1);
    assert_eq!(left.take(), [Left { mark: s.run(run).unwrap().mark, pid: 0, start: None, runner: None, runner_start: None }]);
    // a runner that lives through an attempt and gives a verdict on it has not died: the count starts again
    s.c.execute("update tasks set deaths=2 where id=?1", [a]).unwrap();
    assert!(s.claim_queued(a, 400).unwrap());
    let Gate::Started { run, .. } = s.begin_run(a, 400, 1, "opus", "high", &[]).unwrap() else { panic!() };
    s.failed(run, a, 400, 1, "check exit 1").unwrap();
    let r = s.run(run).unwrap();
    assert_eq!((deaths(), r.status.as_str(), r.check_rc, s.task(a).unwrap().status.as_str()), (0, "fail", Some(1), "running"));
    // an attempt from before attempts named their runner, left as running under a task that nobody runs: it is
    // ended, so that the task can be run again; one under a task that is being run is left to that task's recovery
    assert!(s.finish(a, 400, "failed", "x").unwrap());
    s.c.execute("insert into runs(task,attempt,slot,model,effort,pid,status,started) values(?1,9,0,'opus','high',5151,'running',1)", [a]).unwrap();
    let old = s.c.last_insert_rowid();
    assert_eq!((s.reconcile(&|_, _| true, &|l: Left| left.borrow_mut().push(l)).unwrap(), s.run(old).unwrap().status.as_str(), left.take().iter().map(|l| l.pid).collect::<Vec<_>>()), (0, "lost", vec![5151]));
}

/// a data home whose database cannot be brought up to this version says so at once, and names what is missing
#[test]
fn a_database_that_could_not_be_brought_up_to_date_is_refused() {
    let dir = std::env::temp_dir().join(format!("kfk-old-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let c = rusqlite::Connection::open(dir.join("kfk.db")).unwrap();
    // something called `seats` that takes no new column: a view
    c.execute_batch("create table s0(seat text primary key, role text, slot integer, sid text, pid integer, since real, ctx integer, model text, effort text, state text, restarts text, idle_since real); create view seats as select * from s0;").unwrap();
    drop(c);
    let e = Store::open(dir.to_str().unwrap()).err().expect("refused").to_string();
    assert!(e.contains("seats.note") && e.contains("cannot be brought up to this version"), "{e}");
    std::fs::remove_dir_all(&dir).unwrap();
}
