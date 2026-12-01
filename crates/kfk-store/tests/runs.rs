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
    s.run_usage(run, &kfk_stream::Parsed { input: 10, cw: 100, cr: 1000, out: 50, cost: 0.5, turns: 4, ..Default::default() }).unwrap();
    s.run_end(run, "fail", Some(1), "check exit 1").unwrap();
    let r = s.run(run).unwrap();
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
    assert_eq!(s.runs_since(0.0).unwrap().len(), 1);
    assert!(s.running().unwrap().is_empty());
    s.c.execute_batch("drop table runs").unwrap(); // a failing statement inside the gate rolls back and reports
    assert!(s.begin_run(a, me(), 1, "opus", "high", &[]).is_err());
    assert!(s.c.execute_batch("begin immediate; commit").is_ok());
}
