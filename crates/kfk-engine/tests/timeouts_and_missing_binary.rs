mod common;
use common::*;

#[test]
fn timeouts_and_missing_binary() {
    let _g = env_lock();
    let s = Store::temp();
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, "echo good > out.txt; sleep 30"));
    let t = task(&s, "slow agent", "x", "grep -q good out.txt", "");
    s.set_field(t.id, "timeout", "8").unwrap(); // long enough for the fake agent to start on a busy machine
    s.claim(t.id, me()).unwrap();
    run_task(&s, t.id).unwrap();
    let r = &s.runs_of(t.id).unwrap()[0];
    assert!(r.note.starts_with("killed at its 8s limit; check passed"), "{}", r.note);
    assert_eq!(s.task(t.id).unwrap().status, "done"); // the work was there; the check decides

    // a time limit of 0 in the settings is one of a second: the least kfk goes by, as the Settings page says
    s.set_cfg("timeout_s", "0").unwrap();
    let z = task(&s, "no time at all", "x", "true", "");
    s.claim(z.id, me()).unwrap();
    run_task(&s, z.id).unwrap();
    let r = &s.runs_of(z.id).unwrap()[0];
    assert!(r.note.starts_with("killed at its 1s limit; check passed"), "{}", r.note);
    s.unset_cfg("timeout_s").unwrap();
    // and so is a limit of 0 that a task was given for itself
    let o = task(&s, "no time of its own", "x", "true", "");
    s.set_field(o.id, "timeout", "0").unwrap();
    s.claim(o.id, me()).unwrap();
    run_task(&s, o.id).unwrap();
    let r = &s.runs_of(o.id).unwrap()[0];
    assert!(r.note.starts_with("killed at its 1s limit; check passed"), "{}", r.note);

    std::env::set_var("KFK_CLAUDE", fake(&s.kh, "echo '{\"type\":\"result\",\"result\":\"ok\",\"usage\":{}}'"));
    s.set_cfg("check_timeout_s", "1").unwrap();
    let c = task(&s, "slow check", "x", "sleep 30", "");
    s.set_field(c.id, "max_attempts", "1").unwrap();
    s.claim(c.id, me()).unwrap();
    run_task(&s, c.id).unwrap();
    let r = &s.runs_of(c.id).unwrap()[0];
    assert_eq!(r.check_rc, Some(124));
    assert!(fs::read_to_string(format!("{}/check.log", r.dir)).unwrap().contains("past its time limit"));
    // And so is a check's: at 0 one that does not end is stopped after a second, and no sooner. (The check alone
    // is timed, run by hand: a busy machine can only make it longer.)
    s.set_cfg("check_timeout_s", "0").unwrap();
    let q = task(&s, "a check with no time at all", "x", "sleep 30", "");
    let began = std::time::Instant::now();
    assert_eq!(check(&s, &q, &s.kh, &format!("{}/by-hand.log", s.kh)).unwrap(), 124);
    assert!(began.elapsed() >= std::time::Duration::from_secs(1), "{:?}", began.elapsed());
    s.unset_cfg("check_timeout_s").unwrap();

    std::env::set_var("KFK_CLAUDE", "/nonexistent/claude");
    let m = task(&s, "no binary", "x", "true", "");
    s.claim(m.id, me()).unwrap();
    run_task(&s, m.id).unwrap();
    let m2 = s.task(m.id).unwrap();
    assert_eq!(m2.status, "blocked");
    assert!(m2.result.contains("cannot start /nonexistent/claude"), "{}", m2.result);
    assert_eq!(s.runs_of(m.id).unwrap()[0].status, "error");
    assert_eq!(ping(None, std::time::Duration::from_secs(60)).0, 2);
    std::env::remove_var("KFK_CLAUDE");
    assert_eq!(claude_bin(), "claude");
}
