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
    s.admit(run, agent).unwrap();
    run
}

#[test]
fn what_a_dead_runner_left_is_recovered_and_its_agent_is_stopped() {
    let s = temp();
    let add = |title: &str| s.add_task(&t(title, None)).unwrap();
    let alive = |p: i64, _: Option<i64>| p == 222; // the only runner that lives
    // both steps of a recovery, as the engine takes them: what is named is stopped (here: listed), then ended
    let recover = || {
        let named = RefCell::new(vec![]);
        let back = s.reconcile(&alive, &|l: Left| named.borrow_mut().push(l)).unwrap();
        let named = named.into_inner();
        named.iter().for_each(|l| s.run_end(l.run, "lost", None, "its runner died").unwrap());
        (back, named.iter().map(|l| l.pid).collect::<Vec<_>>())
    };
    let now = |id: i64| { let x = s.task(id).unwrap(); (x.status, x.attempts, x.runner) };
    let (a, b) = (add("dead runner, its agent lives on"), add("live runner"));
    let (ra, rb) = (at_work(&s, a, 111, 333), at_work(&s, b, 222, 444));
    assert_eq!(recover(), (1, vec![333]));
    // the task is back in the queue, the attempt is lost and not counted; the live runner's is not touched
    assert_eq!([now(a), now(b)], [("todo".into(), 0, None), ("running".into(), 1, Some(222))]);
    assert_eq!((s.run(ra).unwrap().status, s.run(ra).unwrap().note, s.run(rb).unwrap().status), ("lost".into(), "its runner died".into(), "running".to_string()));
    assert_eq!(recover(), (0, vec![]));
    // a runner that died between two attempts: back in the queue, and the attempt it had finished stays counted
    let c = add("died between attempts");
    let rc = at_work(&s, c, 555, 666);
    s.run_end(rc, "fail", Some(1), "check exit 1").unwrap();
    assert_eq!((recover(), now(c)), ((1, vec![]), ("todo".into(), 1, None)));
    // a task a kfk from before v0.0.3 claimed for nobody, and no runner took; and an attempt from then, which
    // names no runner, under a runner that died
    let (d, e) = (add("claimed for nobody"), add("an attempt that names no runner"));
    s.c.execute("update tasks set status='running' where id=?1", [d]).unwrap();
    let re = at_work(&s, e, 777, 888);
    s.c.execute("update runs set runner=null where id=?1", [re]).unwrap();
    s.c.execute("update tasks set runner_born=null where id=?1", [e]).unwrap(); // (a claim from then recorded no start)
    assert_eq!((recover(), now(d), now(e)), ((2, vec![888]), ("todo".into(), 0, None), ("todo".into(), 0, None)));
    assert_eq!(s.events(None, &["requeued"], 9).unwrap().into_iter().map(|x| x.3).collect::<Vec<_>>(), ["runner died", "runner died", "no runner took it", "runner died"]);
    // an attempt whose runner died after its task was dropped by hand: lost, its agent stopped, the task as it was set
    let f = add("dropped while its agent ran");
    let rf = at_work(&s, f, 999, 1010);
    s.set_status(f, "cancelled", None).unwrap();
    assert_eq!((recover(), now(f), s.run(rf).unwrap().status), ((0, vec![1010]), ("cancelled".into(), 1, None), "lost".to_string()));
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
            other.reconcile(&|p, _| p != 123, &|l: Left| other.run_end(l.run, "lost", None, "its runner died").unwrap()).unwrap();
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
    s.admit(run, me).unwrap();
    s.run_work(run, me).unwrap();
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
    assert_eq!(left.take(), [Left { run, pid: me, start: born, runner: None, runner_start: None, work: born.map(|at| (me, at)) }]);
    s.run_end(run, "lost", None, "its runner died").unwrap();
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
    s.admit(rc, 4040).unwrap();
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
    assert_eq!(left.take(), [Left { run, pid: 0, start: None, runner: None, runner_start: None, work: None }]);
    s.run_end(run, "lost", None, "its runner died").unwrap();
    // a runner that lives through an attempt and gives a verdict on it has not died: the count starts again
    s.c.execute("update tasks set deaths=2 where id=?1", [a]).unwrap();
    assert!(s.claim_queued(a, 400).unwrap());
    let Gate::Started { run, .. } = s.begin_run(a, 400, 1, "opus", "high", &[]).unwrap() else { panic!() };
    s.failed(run, a, 400, 1, "check exit 1").unwrap();
    let r = s.run(run).unwrap();
    assert_eq!((deaths(), r.status.as_str(), r.check_rc, s.task(a).unwrap().status.as_str()), (0, "fail", Some(1), "running"));
    // An attempt from before attempts named their runner (kfk up to v0.0.2), left on record as running. Nobody
    // will ever end it when nobody runs its task, or when a runner of this version does (whose attempts all name
    // it): it is named, to be stopped and ended. Under a task run by a runner that recorded no start (a kfk from
    // then) it may be that runner's own, and is left to it.
    assert!(s.finish(a, 400, "failed", "x").unwrap());
    let unnamed = |pid: i64| {
        s.c.execute("insert into runs(task,attempt,slot,model,effort,pid,status,started) values(?1,9,0,'opus','high',?2,'running',1)", [a, pid]).unwrap();
        s.c.last_insert_rowid()
    };
    let named = || {
        assert_eq!(s.reconcile(&|_, _| true, &|l: Left| left.borrow_mut().push(l)).unwrap(), 0);
        left.take().iter().map(|l| (l.run, l.pid)).collect::<Vec<_>>()
    };
    let old = unnamed(5151);
    assert_eq!((named(), s.run(old).unwrap().status.as_str()), (vec![(old, 5151)], "running"));
    s.run_end(old, "lost", None, "nobody runs its task any more").unwrap();
    let older = unnamed(6161);
    assert!(s.claim(a, std::process::id() as i64).unwrap() && s.task(a).unwrap().runner_start.is_some());
    assert_eq!(named(), [(older, 6161)]);
    s.c.execute("update tasks set runner_born=null where id=?1", [a]).unwrap();
    assert_eq!(named(), []);
}

/// a data home whose database cannot be brought up to this version says so at once, and names what is missing
#[test]
fn a_database_that_could_not_be_brought_up_to_date_is_refused() {
    let dir = std::env::temp_dir().join(format!("kfk-old-{}", uuid::Uuid::new_v4().simple()));
    std::fs::create_dir_all(&dir).unwrap();
    let c = rusqlite::Connection::open(dir.join("kfk.db")).unwrap();
    // something called `seats` that takes no new column: a view
    c.execute_batch("create table s0(seat text primary key, role text, slot integer, sid text, pid integer, since real, ctx integer, model text, effort text, state text, restarts text, idle_since real); create view seats as select * from s0;").unwrap();
    drop(c);
    let e = Store::open(dir.to_str().unwrap()).err().expect("refused").to_string();
    assert!(e.contains("seats.note") && e.contains("cannot be brought up to this version"), "{e}");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A lost attempt stays on record as running until what it had at work has been stopped: that is the caller's to
/// do, between the two steps of a recovery. Until then nothing else begins on its task, and it counts as the
/// agent that is still there.
#[test]
fn a_dead_runners_attempt_is_ended_only_after_it_was_stopped() {
    let s = temp();
    let a = s.add_task(&t("its runner dies", None)).unwrap();
    let run = at_work(&s, a, 111, 333);
    let named = RefCell::new(vec![]);
    let dead = |_: i64, _: Option<i64>| false;
    // the first step: the task is back in the queue, its attempt is not counted, and the attempt is named
    assert_eq!(s.reconcile(&dead, &|l: Left| named.borrow_mut().push(l)).unwrap(), 1);
    let x = s.task(a).unwrap();
    assert_eq!((x.status.as_str(), x.attempts, x.runner, named.take().iter().map(|l| (l.run, l.pid, l.runner)).collect::<Vec<_>>()), ("todo", 0, None, vec![(run, 333, None)]));
    assert_eq!((s.run(run).unwrap().status, s.running().unwrap().len()), ("running".to_string(), 1));
    // someone takes the task at once: no attempt begins beside the one that is being stopped
    assert!(s.claim(a, 222).unwrap());
    assert_eq!(s.begin_run(a, 222, 1, "opus", "high", &[]).unwrap(), Gate::Busy);
    // a recovery that died between the steps changes nothing: the next one names the attempt again
    assert_eq!(s.reconcile(&|p, _| p == 222, &|l: Left| named.borrow_mut().push(l)).unwrap(), 0);
    assert_eq!(named.take().iter().map(|l| l.run).collect::<Vec<_>>(), [run]);
    // the second step; and then the next attempt begins
    s.run_end(run, "lost", None, "its runner died").unwrap();
    assert!(matches!(s.begin_run(a, 222, 1, "opus", "high", &[]).unwrap(), Gate::Started { .. }));
    assert_eq!(s.reconcile(&|p, _| p == 222, &|l: Left| named.borrow_mut().push(l)).unwrap(), 0);
    assert!(named.take().is_empty());
}

/// A task that cannot be put back does not hold up the others, and the error is not lost.
#[test]
fn a_recovery_that_fails_on_one_task_still_recovers_the_others() {
    let s = temp();
    // (the one that cannot be put back is the first the recovery comes to)
    let (a, b) = (s.add_task(&t("cannot be put back", None)).unwrap(), s.add_task(&t("is put back", None)).unwrap());
    let (ra, rb) = (at_work(&s, a, 111, 1001), at_work(&s, b, 112, 1002));
    s.c.execute_batch(&format!("create trigger stays before update of status on tasks when new.id={a} and new.status='todo' begin select raise(abort, 'not today'); end;")).unwrap();
    let named = RefCell::new(vec![]);
    let dead = |_: i64, _: Option<i64>| false;
    let e = s.reconcile(&dead, &|l: Left| named.borrow_mut().push(l.run)).expect_err("the error").to_string();
    assert!(e.contains("not today"), "{e}");
    // the one that could be put back was, and its attempt is named; the other and its attempt are as they were
    assert_eq!((s.task(a).unwrap().status, s.task(b).unwrap().status, named.take()), ("running".to_string(), "todo".to_string(), vec![rb]));
    s.c.execute_batch("drop trigger stays").unwrap();
    assert_eq!((s.reconcile(&dead, &|l: Left| named.borrow_mut().push(l.run)).unwrap(), named.take()), (1, vec![ra, rb]));
    assert_eq!(s.task(a).unwrap().attempts, 0, "its attempt is not counted");
}

/// "The attempt of the runner that runs its task" means that very runner: the same process id and the same start.
/// A task taken again by a runner that was given the dead runner's process id does not hide the dead one's attempt.
#[test]
fn a_new_runner_with_a_dead_runners_process_id_does_not_hide_its_attempt() {
    let s = temp();
    let (me, a) = (std::process::id() as i64, s.add_task(&t("taken again under the same process id", None)).unwrap());
    let born = kfk_util::started(me).expect("this process");
    assert!(s.claim(a, me).unwrap());
    let Gate::Started { run, .. } = s.begin_run(a, me, 1, "opus", "high", &[]).unwrap() else { panic!() };
    // the attempt is that of an earlier process with this id; the task's runner is the one that lives now
    s.c.execute("update runs set runner_start=?1 where id=?2", [born - 7, run]).unwrap();
    let named = RefCell::new(vec![]);
    assert_eq!(s.reconcile(&|_, at| at == Some(born), &|l: Left| named.borrow_mut().push(l.run)).unwrap(), 0);
    assert_eq!((named.take(), s.task(a).unwrap().status), (vec![run], "running".to_string()));
}

/// An attempt that names no runner (kfk up to v0.0.2) is uncounted once, when the runner of its time is found dead;
/// not again each time a later runner of its task dies while that attempt is still waiting to be ended.
#[test]
fn an_attempt_that_names_no_runner_is_uncounted_once() {
    let s = temp();
    let a = s.add_task(&t("attempted by a kfk from before", None)).unwrap();
    let dead = |_: i64, _: Option<i64>| false;
    assert!(s.claim(a, 500).unwrap());
    let Gate::Started { run, .. } = s.begin_run(a, 500, 3, "opus", "high", &[]).unwrap() else { panic!() };
    s.c.execute("update tasks set runner_born=null where id=?1", [a]).unwrap();
    s.c.execute("update runs set runner=null where id=?1", [run]).unwrap();
    assert_eq!((s.reconcile(&dead, &|_| {}).unwrap(), s.task(a).unwrap().attempts), (1, 2));
    // a runner of this version takes the task, waits for that attempt to be ended, and dies
    assert!(s.claim(a, std::process::id() as i64).unwrap() && s.task(a).unwrap().runner_start.is_some());
    assert_eq!((s.reconcile(&dead, &|_| {}).unwrap(), s.task(a).unwrap().attempts, s.task(a).unwrap().deaths), (1, 2, 2));
}

/// When an attempt of a task begins, what kfk had said kept it from running is taken off it: what it was waiting for,
/// and why kfk could not run it, whatever the words. What anyone else wrote stays, also when it reads like that; and
/// only the task's own runner takes anything off.
#[test]
fn what_kept_a_task_from_running_is_taken_off_it_when_it_runs() {
    let s = temp();
    let me = std::process::id() as i64;
    let said = |id: i64| s.task(id).unwrap().result;
    let new = |title: &str| {
        let id = s.add_task(&t(title, None)).unwrap();
        assert!(s.claim(id, me).unwrap());
        id
    };
    let a = new("waits");
    s.waiting(a, me, "waiting: git has not finished making the worktree").unwrap();
    s.runs_again(a, me + 1).unwrap();
    assert_eq!(said(a), "waiting: git has not finished making the worktree", "not by another runner");
    s.runs_again(a, me).unwrap();
    assert_eq!(said(a), "");
    for (status, why, left) in [("blocked", "no account has headroom for sonnet; earliest reset 5h", ""), ("blocked", "kfk could not run it: x", ""), ("failed", "check still failing after 3 attempts", "check still failing after 3 attempts")] {
        let id = new(why);
        assert!(s.finish(id, me, status, why).unwrap());
        s.set_status(id, "todo", None).unwrap();
        assert_eq!(said(id), why, "it stays until the task runs");
        assert!(s.claim(id, me).unwrap());
        s.runs_again(id, me).unwrap();
        assert_eq!(said(id), left);
    }
    let id = s.add_task(&t("its runners died", None)).unwrap();
    assert!(s.block_queued(id, "kfk: its runner died 3 times").unwrap());
    s.set_status(id, "todo", None).unwrap();
    assert!(s.claim(id, me).unwrap());
    s.runs_again(id, me).unwrap();
    assert_eq!(said(id), "");
    // what an older kfk said, which did not mark its words, and says this one too
    let id = s.add_task(&t("said by an older kfk", None)).unwrap();
    assert!(s.claim(id, me).unwrap());
    s.c.execute("update tasks set result='waiting: for a place' where id=?1", [id]).unwrap();
    s.waiting(id, me, "waiting: for a place").unwrap();
    s.runs_again(id, me).unwrap();
    assert_eq!(said(id), "");
    // and what v0.0.10 had left on it, which did not mark its words; not what reads otherwise
    for (words, left) in [("kfk could not run it: move it away and run git worktree prune", ""), ("waiting: no account has headroom for opus", ""), ("waiting: an earlier attempt of this task is still running", ""), ("waiting: git has not finished making the worktree", ""), ("waiting: /h/wt/T1 is not a whole worktree: of its administrative files", ""), ("waiting: /h/wt/T1 is not a worktree that git has made: there is no", ""), ("waiting: for the owner", "waiting: for the owner"), ("branch kfk/T1, check passed", "branch kfk/T1, check passed")] {
        let id = new(words);
        s.c.execute("update tasks set result=?1, said=null where id=?2", (words, id)).unwrap();
        s.runs_again(id, me).unwrap();
        assert_eq!(said(id), left);
    }
    // a person's or an orchestrator's words, over what kfk had said
    for words in ["waiting: for the owner to choose A or B", "kfk could not run it: ask me"] {
        let id = new(words);
        s.waiting(id, me, "waiting: for a place").unwrap();
        s.set_status(id, "blocked", Some(words)).unwrap();
        s.set_status(id, "todo", None).unwrap();
        assert!(s.claim(id, me).unwrap());
        s.runs_again(id, me).unwrap();
        assert_eq!(said(id), words);
    }
}

/// What a runner was waiting for is not left on a task that nobody runs any more: one that was dropped or put back
/// meanwhile, or whose runner died. Why kfk could not run it is, and so is what anyone else wrote.
#[test]
fn what_a_runner_waited_for_does_not_stay_on_a_task_that_nobody_runs() {
    let s = temp();
    let me = std::process::id() as i64;
    for (status, said, left) in [("cancelled", "waiting: for a place", ""), ("todo", "waiting: for a place", ""), ("todo", "kfk could not run it: x", "kfk could not run it: x")] {
        let id = s.add_task(&t(said, None)).unwrap();
        assert!(s.claim(id, me).unwrap());
        s.waiting(id, me, said).unwrap();
        s.set_status(id, status, None).unwrap();
        assert_eq!(s.task(id).unwrap().result, left);
    }
    let id = s.add_task(&t("said by someone", None)).unwrap();
    s.set_status(id, "blocked", Some("waiting: for me")).unwrap();
    s.set_status(id, "todo", None).unwrap();
    assert_eq!(s.task(id).unwrap().result, "waiting: for me");
    let id = s.add_task(&t("its runner dies", None)).unwrap();
    assert!(s.claim(id, 99_999_999).unwrap());
    s.waiting(id, 99_999_999, "waiting: for a place").unwrap();
    s.reconcile(&|p, _| p != 99_999_999, &|_| ()).unwrap();
    let x = s.task(id).unwrap();
    assert_eq!((x.status.as_str(), x.result.as_str()), ("todo", ""));
    assert!(s.set_status(99_999, "todo", None).is_err(), "a ticket that is not there");
}

/// The task's next attempt works in another worktree: not while an attempt of it is running, and once for each time
/// that it was asked for. An attempt that never had a process ends as an error and is not counted; what is decided for
/// one that was ended meanwhile is not put on record.
#[test]
fn a_task_is_given_another_worktree_between_two_attempts() {
    let s = temp();
    let me = std::process::id() as i64;
    let a = s.add_task(&t("x", None)).unwrap();
    let next = |from: i64, to: i64| s.next_tree(&Task { tree: from, ..s.task(a).unwrap() }, to, &[], "n").unwrap();
    assert_eq!(s.task(a).unwrap().tree, 0);
    assert_eq!((next(0, 1), next(0, 1), next(1, 4)), (true, false, true));
    assert!(s.claim(a, me).unwrap());
    let Gate::Started { run, .. } = s.begin_run(a, me, 1, "sonnet", "medium", &[]).unwrap() else { panic!() };
    assert!(!next(4, 5) && s.task(a).unwrap().attempts == 1);
    s.never_ran(run, a, me, "no place for it").unwrap();
    let (x, r) = (s.task(a).unwrap(), s.run(run).unwrap());
    assert_eq!((x.tree, x.attempts, r.status.as_str(), r.note.as_str()), (4, 0, "error", "no place for it"));
    s.run_place(run, "/d", "/w").unwrap();
    assert_eq!((s.run(run).unwrap().dir.as_str(), s.run(run).unwrap().wd.as_str()), ("", ""));
    // another task's attempt that is running does not matter
    let b = s.add_task(&t("another", None)).unwrap();
    assert!(s.claim(b, me).unwrap() && matches!(s.begin_run(b, me, 1, "sonnet", "medium", &[]).unwrap(), Gate::Started { .. }));
    assert_eq!((next(4, 5), s.task(a).unwrap().tree), (true, 5));
    // what is based on it is moved with it, and not without it
    let c = s.add_task(&Task { base: "kfk/T1".into(), ..t("based on it", None) }).unwrap();
    let based = s.based_on(&["kfk/T1".into()]).unwrap();
    assert_eq!((based.iter().map(|t| t.id).collect::<Vec<_>>(), s.based_on(&["kfk/T".into()]).unwrap().len()), (vec![c], 0));
    let x = s.task(a).unwrap();
    assert!(!s.next_tree(&Task { tree: 9, ..x.clone() }, 10, &based, "kfk/T1-2").unwrap() && s.task(c).unwrap().base == "kfk/T1");
    assert!(s.next_tree(&x, 6, &based, "kfk/T1-2").unwrap() && s.task(c).unwrap().base == "kfk/T1-2");
}
