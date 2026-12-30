mod common;
use common::*;

#[test]
fn gate_caps_agents_and_needs_headroom() {
    let s = temp();
    s.set_cfg("max_agents", "1").unwrap();
    let a = s.add_task(&t("x", None)).unwrap();
    assert!(s.claim(a, me()).unwrap());
    let Gate::Started { run, slot } = s.begin_run(a, me(), 1, "opus", "high", &[]).unwrap() else { panic!() };
    assert_eq!(slot, LOGIN);
    // one attempt at a time on a task; and with one agent allowed, no other task gets one either
    assert_eq!(s.begin_run(a, me(), 2, "opus", "high", &[]).unwrap(), Gate::Busy);
    let other = s.add_task(&t("y", None)).unwrap();
    assert!(s.claim(other, 77).unwrap());
    assert_eq!(s.begin_run(other, 77, 1, "opus", "high", &[]).unwrap(), Gate::Full);
    s.set_status(other, "cancelled", None).unwrap();
    s.run_place(run, "/d", "/w").unwrap();
    s.admit(run, 55).unwrap();
    // what it has at work is put on record with when it started; one whose start cannot be told is not
    assert_eq!(s.run(run).unwrap().work, None);
    s.run_work(run, me()).unwrap();
    assert_eq!(s.run(run).unwrap().work, Some((me(), kfk_util::started(me()).unwrap())));
    s.run_work(run, i64::MAX).unwrap();
    assert_eq!(s.run(run).unwrap().work, None);
    s.run_work(run, me()).unwrap();
    assert_eq!(s.run(run).unwrap().compactions, 0);
    s.run_usage(run, &kfk_stream::Parsed { input: 10, cw: 100, cr: 1000, out: 50, cost: 0.5, turns: 4, compactions: 2, ..Default::default() }).unwrap();
    s.run_end(run, "fail", Some(1), "check exit 1").unwrap();
    let r = s.run(run).unwrap();
    assert_eq!(r.compactions, 2); // (how often its session was compacted)
    assert_eq!((r.dir.as_str(), r.wd.as_str(), r.pid, r.weighted(), r.turns, r.check_rc, r.status.as_str()), ("/d", "/w", Some(55), 485, 4, Some(1), "fail"));
    assert!(r.ended.is_some() && r.cost == 0.5 && r.note == "check exit 1" && r.attempt == 1 && r.task == a && r.effort == "high" && r.model == "opus");
    // an attempt that has ended takes nothing more on record, and what cannot be read as a process is none
    s.run_work(run, 1).unwrap();
    assert_eq!(s.run(run).unwrap().work, r.work);
    s.c.execute("update runs set work='not a process' where id=?1", [run]).unwrap();
    assert_eq!(s.run(run).unwrap().work, None);
    assert_eq!(s.last_failed(a, run + 1).unwrap(), Some(("/d".to_string(), "/w".to_string())));
    assert_eq!(s.last_failed(a, run).unwrap(), None);
    assert_eq!(s.task(a).unwrap().attempts, 1);
    s.unattempt(a, me()).unwrap();
    s.unattempt(a, me()).unwrap();
    assert_eq!(s.task(a).unwrap().attempts, 0);
    s.put_account(0, "a@b", "").unwrap();
    s.record_windows(0, &win(99.0), "opus").unwrap();
    assert_eq!(s.begin_run(a, me(), 1, "opus", "high", &[]).unwrap(), Gate::NoAccount);
    assert_eq!(s.runs_of(a).unwrap().len(), 1);
    assert_eq!(s.runs_ended(0.0, kfk_util::now() + 1.0).unwrap().len(), 1);
    assert!(s.running().unwrap().is_empty());
    s.c.execute_batch("drop table runs").unwrap(); // a failing statement inside the gate rolls back and reports
    assert!(s.begin_run(a, me(), 1, "opus", "high", &[]).is_err());
    assert!(s.c.execute_batch("begin immediate; commit").is_ok());
}

/// An attempt whose check only waits holds no place among the agents, nor load on its account; set aside, its task is
/// blocked and its attempt uncounted in one write; and the next attempt is not told of it as of a failure.
#[test]
fn an_attempt_that_waits_holds_no_place() {
    let s = temp();
    s.set_cfg("max_agents", "1").unwrap();
    s.put_account(0, "a@b", "").unwrap();
    s.put_account(1, "c@d", "").unwrap();
    s.record_windows(0, &win(10.0), "opus").unwrap();
    s.record_windows(1, &win(12.0), "opus").unwrap();
    let (a, b) = (s.add_task(&t("waits", None)).unwrap(), s.add_task(&t("meanwhile", None)).unwrap());
    assert!(s.claim(a, me()).unwrap() && s.claim(b, me()).unwrap());
    let Gate::Started { run, slot } = s.begin_run(a, me(), 1, "opus", "high", &[]).unwrap() else { panic!() };
    assert_eq!((slot, s.begin_run(b, me(), 1, "opus", "high", &[]).unwrap()), (0, Gate::Full));
    s.run_pending(run).unwrap();
    let since = s.run(run).unwrap().pending_since;
    s.run_pending(run).unwrap();
    assert!(since.is_some() && s.run(run).unwrap().pending_since == since, "once, at the first");
    assert_eq!(s.pending_tasks().unwrap(), [a]);
    assert_eq!(s.begin_run(b, me(), 1, "opus", "high", &[]).unwrap(), Gate::Started { run: run + 1, slot: 0 }, "the place and the account are free");
    assert_eq!(s.begin_run(a, me(), 2, "opus", "high", &[]).unwrap(), Gate::Busy, "its worktree is not");
    assert!(s.set_aside(run, a, me(), 75, "set aside", "kfk could not finish it").unwrap());
    let (x, r) = (s.task(a).unwrap(), s.run(run).unwrap());
    assert_eq!((x.status.as_str(), x.attempts, x.result.as_str(), r.status.as_str(), r.check_rc), ("blocked", 0, "kfk could not finish it", "fail", Some(75)));
    assert!(!s.set_aside(run, a, me(), 75, "again", "x").unwrap(), "no longer its runner's");
    // what the next attempt is told of: a failed check, not one that said not yet or that something is not there
    s.run_place(run + 1, "/d", "/w").unwrap();
    s.run_end(run + 1, "fail", Some(69), "x").unwrap();
    assert_eq!(s.last_failed(b, run + 9).unwrap(), None);
    s.c.execute("update runs set check_rc=1 where id=?1", [run + 1]).unwrap();
    assert_eq!(s.last_failed(b, run + 9).unwrap(), Some(("/d".to_string(), "/w".to_string())));
    // a later attempt that waited out: what the earlier one failed over is not the state of the work any more
    s.c.execute("insert into runs(task,attempt,slot,model,effort,status,started,check_rc) values(?1,2,0,'m','e','fail',0,75)", [b]).unwrap();
    assert_eq!(s.last_failed(b, run + 9).unwrap(), None);
    assert!(s.pending_tasks().unwrap().is_empty());
}

/// Of what kind the account of an attempt was is put on record as its process is, and stays; and where its session
/// said it had its key from, once what it spent is counted.
#[test]
fn an_attempt_keeps_the_kind_of_account_it_began_on_and_where_its_key_came_from() {
    let s = temp();
    s.put_account(1, "a@b", "").unwrap();
    let of = |run: i64| s.run(run).map(|r| (r.kind, r.src)).unwrap();
    let begin = |title: &str| {
        let id = s.add_task(&t(title, None)).unwrap();
        assert!(s.claim(id, me()).unwrap());
        let Gate::Started { run, slot } = s.begin_run(id, me(), 1, "opus", "high", &[]).unwrap() else { panic!() };
        assert_eq!(slot, 1);
        run
    };
    let run = begin("x");
    assert_eq!(of(run), (None, None));
    assert!(s.admit(run, 55).unwrap());
    assert_eq!(of(run), (Some("sub".into()), None));
    s.c.execute("update accounts set kind='key' where slot=1", []).unwrap();
    assert!(!s.admit(run, 56).unwrap());
    for (says, kept) in [("none", Some("none")), ("apiKeyHelper", Some("apiKeyHelper")), ("", None)] {
        s.run_usage(run, &kfk_stream::Parsed { key_source: says.into(), ..Default::default() }).unwrap();
        assert_eq!(of(run), (Some("sub".into()), kept.map(String::from)));
    }
    // an account of the other kind (on which nothing begins by itself: it is made one afterwards); and one that was
    // removed before the process came: it runs all the same
    let kind = |k: &str| s.c.execute("update accounts set kind=?1 where slot=1", [k]).unwrap();
    kind("sub");
    let run = begin("y");
    kind("key");
    assert!(!s.run(run).unwrap().on_key());
    assert!(s.admit(run, 55).unwrap());
    assert_eq!(of(run), (Some("key".into()), None));
    kind("sub");
    assert!(s.run(run).unwrap().on_key(), "whatever its slot holds now");
    let run = begin("z");
    s.del_account(1).unwrap();
    assert!(s.admit(run, 55).unwrap());
    assert_eq!(of(run), (None, None));
}
