mod common;
use common::*;

#[test]
fn a_limited_account_is_left_for_another() {
    let _g = env_lock();
    let s = Store::temp();
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, LIMITED));
    let v = vault(&s);
    for (slot, tok) in [(0, "tok0"), (1, "tok1")] {
        v.put(slot, tok, "a@b").unwrap();
        s.put_account(slot, "a@b", "").unwrap();
    }
    let w: Wins = [("seven_day".to_string(), Win { util: Some(50.0), ..Default::default() })].into_iter().collect();
    s.record_windows(1, &w, "sonnet").unwrap(); // slot 0 looks emptier, so it is tried first
    let t = task(&s, "x", "x", "grep -q good out.txt", "");
    s.claim(t.id, me()).unwrap();
    run_task(&s, t.id).unwrap();
    let runs = s.runs_of(t.id).unwrap();
    assert_eq!(runs.iter().map(|r| (r.slot, r.status.as_str())).collect::<Vec<_>>(), [(0, "limit"), (1, "pass")]);
    let done = s.task(t.id).unwrap();
    assert_eq!((done.status.as_str(), done.attempts), ("done", 1)); // the limited try did not count
    assert_eq!(s.account(0).unwrap().unwrap().wins["blocked@sonnet"].status.as_deref(), Some("rejected"));
    // with every account full the task is blocked, not failed
    s.record_windows(1, &[("seven_day".to_string(), Win { util: Some(99.0), reset: Some(now() + 500.0), status: None })].into_iter().collect(), "sonnet").unwrap();
    let b = task(&s, "y", "x", "true", "");
    s.claim(b.id, me()).unwrap();
    run_task(&s, b.id).unwrap();
    let b = s.task(b.id).unwrap();
    assert_eq!(b.status, "blocked");
    assert!(b.result.starts_with("no account has headroom for sonnet; earliest reset "), "{}", b.result);
}

/// what an agent prints that worked, and then met a limit with no window named
const WORKED: &str = "echo '{\"type\":\"result\",\"is_error\":true,\"result\":\"Claude usage limit reached\",\"usage\":{\"input_tokens\":10,\"output_tokens\":5}}'; exit 1";

/// what an agent prints whose account is at a usage limit, with no window named
const LIMIT: &str = "echo '{\"type\":\"result\",\"is_error\":true,\"result\":\"Claude usage limit reached\"}'; exit 1";

/// An agent that is refused so at its first `times` starts, and does its work from then on. (So a kfk that starts it
/// again and again comes to an end, and is seen by how often it did.)
fn limited(s: &Store, times: usize) -> String {
    fake(&s.kh, &format!("n=$(cat {0}/starts.txt 2>/dev/null | wc -l); echo started >> {0}/starts.txt\nif [ \"$n\" -lt {times} ]; then {LIMIT}; fi\n{DONE}", s.kh))
}

fn starts(s: &Store) -> usize {
    fs::read_to_string(format!("{}/starts.txt", s.kh)).unwrap_or_default().lines().count()
}

fn runs(s: &Store, id: i64) -> Vec<(i64, String)> {
    s.runs_of(id).unwrap().iter().map(|r| (r.slot, r.status.clone())).collect()
}

/// The time that would pass until a refusal that named no window is over, at once: its mark is gone from every
/// account, and the attempts that were refused are more than a quarter of an hour ago. (They are still the
/// runner's own attempts: it goes by the order of the runs, and not by when they ended.)
fn pass_time(s: &Store) {
    s.c.execute("update accounts set windows='{}'", []).unwrap();
    s.c.execute(&format!("update runs set ended=ended-{KEPT_OUT_S}-1 where status='limit'"), []).unwrap();
}

/// what an agent prints before its result when the server refuses it and names the window: one that ends in so
/// many seconds
fn names_a_window(ends_in: i64) -> String {
    format!(r#"echo '{{"type":"rate_limit_event","rate_limit_info":{{"status":"rejected","resetsAt":'$(($(date +%s)+{ends_in}))',"rateLimitType":"five_hour"}}}}'"#)
}

/// With no pool, the login that Claude Code has saved is the one account. An attempt that is refused there for a
/// limit is not repeated at once, over and over, until the limit is gone: its runner leaves the login alone for a
/// while, and the task is set aside and says so. No other task is kept from the login by that, and a runner that is
/// started by hand tries at once.
#[test]
fn with_no_pool_a_limit_on_the_saved_login_is_not_tried_again_at_once() {
    let _g = env_lock();
    let s = Store::temp();
    std::env::set_var("KFK_CLAUDE", limited(&s, 3));
    let t = task(&s, "x", "x", "grep -q good out.txt", "");
    s.claim(t.id, me()).unwrap();
    run_task(&s, t.id).unwrap();
    assert_eq!((runs(&s, t.id), starts(&s)), (vec![(LOGIN, "limit".to_string())], 1));
    let b = s.task(t.id).unwrap();
    assert_eq!((b.status.as_str(), b.attempts), ("blocked", 0)); // the refused try did not count
    assert!(b.result.starts_with("the saved login refused its last attempt for a limit; run it again from ") && !b.result.ends_with(" -"), "{}", b.result);
    // Another task is given the login all the same. What is on record for it, the mark of that refusal, keeps no
    // work from it: the task finds out by an agent of its own.
    assert_eq!(s.account(LOGIN).unwrap().unwrap().wins["blocked@sonnet"].status.as_deref(), Some("rejected"));
    let n = task(&s, "y", "x", "true", "");
    s.claim(n.id, me()).unwrap();
    run_task(&s, n.id).unwrap();
    assert_eq!((runs(&s, n.id), starts(&s), s.task(n.id).unwrap().status.as_str()), (vec![(LOGIN, "limit".to_string())], 2, "blocked"));
    // Run again by hand, the first task is tried at once, and once: the login refuses its third start too, and
    // serves from the fourth.
    for (status, started) in [("blocked", 3), ("done", 4)] {
        s.claim(t.id, me()).unwrap();
        run_task(&s, t.id).unwrap();
        assert_eq!((s.task(t.id).unwrap().status.as_str(), starts(&s)), (status, started));
    }
    assert_eq!(s.task(t.id).unwrap().attempts, 1);
}

/// A runner that waits for an account (`capacity_wait_s`) goes back to the one that refused its attempt, once that
/// is a while ago and no window stands refused there: it is not kept from it for as long as it lives.
#[test]
fn a_runner_that_waits_goes_back_to_the_account_that_refused_it() {
    let _g = env_lock();
    let s = Store::temp();
    std::env::set_var("KFK_CLAUDE", limited(&s, 1));
    s.set_cfg("capacity_wait_s", "60").unwrap();
    let t = task(&s, "waits for the login", "x", "grep -q good out.txt", "");
    s.claim(t.id, me()).unwrap();
    let (kh, id) = (s.kh.clone(), t.id);
    let later = std::thread::spawn(move || {
        let s = Store::open(&kh).unwrap();
        until("the task waits for the login", || s.task(id).unwrap().result.starts_with("waiting: the saved login refused its last attempt for a limit; earliest retry "));
        let waiting = runs(&s, id);
        pass_time(&s);
        waiting
    });
    run_task(&s, t.id).unwrap();
    assert_eq!(later.join().unwrap(), [(LOGIN, "limit".to_string())]);
    assert_eq!(runs(&s, t.id), [(LOGIN, "limit".to_string()), (LOGIN, "pass".to_string())]);
    let done = s.task(t.id).unwrap();
    assert_eq!((done.status.as_str(), done.attempts), ("done", 1));
}

/// What a task that waits says. While the one account stands at its limit by what is on record: that no account has
/// headroom. Once the account has room again (it answered a question, say) and only the refusal of the task's own
/// attempt keeps its runner away: which account that is, and when it is tried again.
#[test]
fn a_task_that_waits_says_which_account_its_runner_leaves_alone() {
    let _g = env_lock();
    let s = Store::temp();
    std::env::set_var("KFK_CLAUDE", limited(&s, 1));
    vault(&s).put(0, "tok0", "a@b").unwrap();
    s.put_account(0, "a@b", "").unwrap();
    s.set_cfg("capacity_wait_s", "60").unwrap();
    let t = task(&s, "waits for slot 0", "x", "grep -q good out.txt", "");
    s.claim(t.id, me()).unwrap();
    let (kh, id) = (s.kh.clone(), t.id);
    let later = std::thread::spawn(move || {
        let s = Store::open(&kh).unwrap();
        let says = |words: &str| until(words, || s.task(id).unwrap().result.starts_with(words));
        // the mark of the refusal stands on the account: it is full, as far as anyone can tell
        says("waiting: no account has headroom for sonnet; earliest reset ");
        // the account has room again; the runner still leaves it alone, and the task says so
        s.c.execute("update accounts set windows='{}' where slot=0", []).unwrap();
        says("waiting: slot 0 refused its last attempt for a limit; earliest retry ");
        let waiting = runs(&s, id);
        pass_time(&s);
        waiting
    });
    run_task(&s, t.id).unwrap();
    assert_eq!(later.join().unwrap(), [(0, "limit".to_string())]);
    assert_eq!(runs(&s, t.id), [(0, "limit".to_string()), (0, "pass".to_string())]);
}

/// Of several accounts that its runner leaves alone and that have room again, a task that waits names the one that
/// is tried again first: the one whose refusal is over first.
#[test]
fn a_task_that_waits_names_the_account_that_is_tried_again_first() {
    let _g = env_lock();
    let s = Store::temp();
    std::env::set_var("KFK_CLAUDE", limited(&s, 2));
    let v = vault(&s);
    for (slot, tok) in [(0, "tok0"), (1, "tok1")] {
        v.put(slot, tok, "a@b").unwrap();
        s.put_account(slot, "a@b", "").unwrap();
    }
    let w: Wins = [("seven_day".to_string(), Win { util: Some(50.0), ..Default::default() })].into_iter().collect();
    s.record_windows(0, &w, "sonnet").unwrap(); // slot 1 looks emptier, so it is tried first, and refuses first
    s.set_cfg("capacity_wait_s", "60").unwrap();
    let t = task(&s, "waits for two slots", "x", "grep -q good out.txt", "");
    s.claim(t.id, me()).unwrap();
    let (kh, id) = (s.kh.clone(), t.id);
    let later = std::thread::spawn(move || {
        let s = Store::open(&kh).unwrap();
        let says = |words: &str| until(words, || s.task(id).unwrap().result.starts_with(words));
        says("waiting: no account has headroom for sonnet; earliest reset ");
        // both have room again, and the runner leaves both alone: slot 1 for the shorter time
        s.c.execute("update accounts set windows='{}'", []).unwrap();
        says("waiting: slot 1 refused its last attempt for a limit; earliest retry ");
        let waiting = runs(&s, id);
        pass_time(&s);
        waiting
    });
    run_task(&s, t.id).unwrap();
    assert_eq!(later.join().unwrap(), [(1, "limit".to_string()), (0, "limit".to_string())]);
    assert_eq!(runs(&s, t.id), [(1, "limit".to_string()), (0, "limit".to_string()), (0, "pass".to_string())]);
}

/// `capacity_wait_s` is how long a task waits for an account in all. An attempt that is refused for a limit does not
/// end the wait: a task whose one account goes on refusing it is set aside when that time is over, and is not tried
/// again every quarter of an hour for as long as the refusals last.
#[test]
fn the_wait_for_an_account_goes_on_over_an_attempt_that_is_refused() {
    let _g = env_lock();
    let s = Store::temp();
    // (refused eight times over: more often than this test lets it be started, and not for ever, so that a kfk
    // which started it again without a pause would come to an end here as well, with a task that is done)
    std::env::set_var("KFK_CLAUDE", limited(&s, 8));
    s.set_cfg("capacity_wait_s", "3").unwrap();
    let t = task(&s, "refused every time", "x", "true", "");
    s.claim(t.id, me()).unwrap();
    let (kh, id) = (s.kh.clone(), t.id);
    // (Time passes as fast as the runner looks: whenever the task says that it waits, every refusal is over. Six
    // attempts long, so that a runner which began the wait anew with each of them comes to an end too.)
    let time = std::thread::spawn(move || {
        let s = Store::open(&kh).unwrap();
        while s.task(id).unwrap().status == "running" && s.runs_of(id).unwrap().len() < 6 {
            if s.task(id).unwrap().result.starts_with("waiting: ") {
                pass_time(&s);
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    });
    run_task(&s, t.id).unwrap();
    time.join().unwrap();
    let b = s.task(t.id).unwrap();
    assert_eq!((b.status.as_str(), b.attempts), ("blocked", 0));
    assert!(b.result.starts_with("the saved login refused its last attempt for a limit; run it again from "), "{}", b.result);
    // The wait began when the task first had no account. Its runner looks every two seconds, so the three seconds
    // are over at its third look at the latest: after three attempts at most, and not after all six.
    assert!(s.runs_of(t.id).unwrap().len() <= 3, "{:?}", runs(&s, t.id));
}

/// An attempt that worked for a while and then met a limit that the server named has ended the task's wait for an
/// account: the next wait has the whole of `capacity_wait_s` again. A run of days is what that setting is for, and
/// hours of work between two limits are no time spent waiting.
#[test]
fn an_attempt_that_worked_before_its_limit_ends_the_wait() {
    let _g = env_lock();
    let s = Store::temp();
    // refused at its first start; at its second it works for four seconds, spends tokens and meets a limit, whose
    // window the server names; then it is served
    let worked = format!("sleep 4; {}; {WORKED}", names_a_window(3000));
    let body = format!("n=$(cat {0}/starts.txt 2>/dev/null | wc -l); echo started >> {0}/starts.txt\nif [ \"$n\" -eq 0 ]; then {LIMIT}; fi\nif [ \"$n\" -eq 1 ]; then {worked}; fi\n{DONE}", s.kh);
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, &body));
    s.set_cfg("capacity_wait_s", "5").unwrap();
    let t = task(&s, "limited twice", "x", "grep -q good out.txt", "");
    s.claim(t.id, me()).unwrap();
    let (kh, id) = (s.kh.clone(), t.id);
    let time = std::thread::spawn(move || {
        let s = Store::open(&kh).unwrap();
        while s.task(id).unwrap().status == "running" {
            if s.task(id).unwrap().result.starts_with("waiting: ") {
                pass_time(&s);
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    });
    run_task(&s, t.id).unwrap();
    time.join().unwrap();
    // (Had the first wait gone on over the attempt that worked, its five seconds would have been over when that
    // attempt ended, and the task set aside after two attempts.)
    assert_eq!(runs(&s, t.id), [(LOGIN, "limit".to_string()), (LOGIN, "limit".to_string()), (LOGIN, "pass".to_string())]);
    assert!(s.runs_of(t.id).unwrap()[1].weighted() > 0 && s.task(t.id).unwrap().status == "done");
}

/// A runner that has not been without an account goes round the accounts once. Where the second account refuses
/// only after a while, the quarter of an hour of the first is over by then, and that time is kfk's own guess: the
/// runner does not go back for a second round, and a third, attempt after attempt with none of them counted. The
/// task is set aside and says what it always said then. (One that may wait goes back: the tests above.)
#[test]
fn a_runner_that_does_not_wait_tries_each_account_once() {
    let _g = env_lock();
    let s = Store::temp();
    // refused at every start: at the first at once, from the second on once the file is there that says so
    let body = format!("n=$(cat {0}/starts.txt 2>/dev/null | wc -l); echo started >> {0}/starts.txt\nif [ \"$n\" -ge 1 ]; then while [ ! -e {0}/over ]; do sleep 0.05; done; fi\n{LIMIT}", s.kh);
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, &body));
    let _let_go = LetGo(format!("{}/over", s.kh));
    let v = vault(&s);
    for (slot, tok) in [(0, "tok0"), (1, "tok1")] {
        v.put(slot, tok, "a@b").unwrap();
        s.put_account(slot, "a@b", "").unwrap();
    }
    let w: Wins = [("seven_day".to_string(), Win { util: Some(50.0), ..Default::default() })].into_iter().collect();
    s.record_windows(1, &w, "sonnet").unwrap(); // slot 0 looks emptier, so it is tried first
    let t = task(&s, "refused on both", "x", "true", "");
    s.claim(t.id, me()).unwrap();
    let kh = s.kh.clone();
    let time = std::thread::spawn(move || {
        let s = Store::open(&kh).unwrap();
        // while the second account's agent is at work, the refusal of the first comes to its end
        until("the second account is tried", || starts(&s) == 2);
        pass_time(&s);
        fs::write(format!("{kh}/over"), "").unwrap();
    });
    run_task(&s, t.id).unwrap();
    time.join().unwrap();
    assert_eq!(runs(&s, t.id), [(0, "limit".to_string()), (1, "limit".to_string())]);
    let b = s.task(t.id).unwrap();
    assert_eq!((b.status.as_str(), b.attempts), ("blocked", 0));
    // (the first account has room again, and its quarter of an hour is over: the task says so, and names no time)
    assert_eq!(b.result, "slot 0 refused its last attempt for a limit; run it again");
}

/// Once an attempt of the task has been judged, an account whose refusal is over is one like any other again, also for
/// a runner that does not wait: the next attempt goes to the account that suits it best, and not to the one that is
/// left. While the refusal stands it is left alone as before.
#[test]
fn an_account_whose_refusal_is_over_is_used_again_after_an_attempt_was_judged() {
    let _g = env_lock();
    for (over, ran) in [(true, [(0, "limit"), (1, "fail"), (0, "pass")]), (false, [(0, "limit"), (1, "fail"), (1, "pass")])] {
        let s = Store::temp();
        // refused at its first start; at its second it does the work wrong, once the file is there that says so; then right
        let body = format!("n=$(cat {0}/starts.txt 2>/dev/null | wc -l); echo started >> {0}/starts.txt\nif [ \"$n\" -eq 0 ]; then {LIMIT}; fi\nif [ \"$n\" -eq 1 ]; then while [ ! -e {0}/over ]; do sleep 0.05; done; echo wrong > out.txt; echo '{{\"type\":\"result\",\"is_error\":false,\"result\":\"done\",\"usage\":{{}}}}'; exit 0; fi\n{DONE}", s.kh);
        std::env::set_var("KFK_CLAUDE", fake(&s.kh, &body));
        let _let_go = LetGo(format!("{}/over", s.kh));
        let v = vault(&s);
        for (slot, tok) in [(0, "tok0"), (1, "tok1")] {
            v.put(slot, tok, "a@b").unwrap();
            s.put_account(slot, "a@b", "").unwrap();
        }
        // slot 0 looks emptier, so it goes first where both may be taken
        let half = |s: &Store| s.record_windows(1, &[("seven_day".to_string(), Win { util: Some(50.0), ..Default::default() })].into_iter().collect(), "sonnet").unwrap();
        half(&s);
        let t = task(&s, "refused, wrong, right", "x", "grep -q good out.txt", "");
        s.claim(t.id, me()).unwrap();
        let kh = s.kh.clone();
        let time = std::thread::spawn(move || {
            let _then = LetGo(format!("{kh}/over"));
            let s = Store::open(&kh).unwrap();
            until("the second account is tried", || starts(&s) == 2);
            if over {
                pass_time(&s);
                half(&s);
            }
        });
        run_task(&s, t.id).unwrap();
        time.join().unwrap();
        assert_eq!(runs(&s, t.id), ran.map(|(slot, status)| (slot, status.to_string())), "{over}");
        assert_eq!((s.task(t.id).unwrap().status.as_str(), s.task(t.id).unwrap().attempts), ("done", 2));
    }
}

/// A task that is set aside because its time to wait is over, at an attempt that was refused, names an account that has
/// room again by then, also where an attempt was judged since that one refused: it does not say that there is none.
#[test]
fn a_wait_that_ends_at_a_refusal_names_the_account_that_has_room_again() {
    let _g = env_lock();
    let s = Store::temp();
    // refused at every start but the second, which does the work wrong; the fourth once the file is there that says so
    let body = format!("n=$(cat {0}/starts.txt 2>/dev/null | wc -l); echo started >> {0}/starts.txt\nif [ \"$n\" -eq 1 ]; then echo wrong > out.txt; echo '{{\"type\":\"result\",\"is_error\":false,\"result\":\"done\",\"usage\":{{}}}}'; exit 0; fi\nif [ \"$n\" -eq 3 ]; then while [ ! -e {0}/over ]; do sleep 0.05; done; fi\n{LIMIT}", s.kh);
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, &body));
    let _let_go = LetGo(format!("{}/over", s.kh));
    let v = vault(&s);
    for (slot, tok) in [(0, "tok0"), (1, "tok1")] {
        v.put(slot, tok, "a@b").unwrap();
        s.put_account(slot, "a@b", "").unwrap();
    }
    s.record_windows(1, &[("seven_day".to_string(), Win { util: Some(50.0), ..Default::default() })].into_iter().collect(), "sonnet").unwrap(); // slot 0 looks emptier, so it is tried first
    s.set_cfg("capacity_wait_s", "600").unwrap();
    let t = task(&s, "refused, wrong, refused, refused", "x", "grep -q good out.txt", "");
    s.claim(t.id, me()).unwrap();
    let (kh, id) = (s.kh.clone(), t.id);
    let time = std::thread::spawn(move || {
        let _then = LetGo(format!("{kh}/over"));
        let s = Store::open(&kh).unwrap();
        let passes = |slot: i64| {
            s.c.execute("update accounts set windows='{}' where slot=?1", [slot]).unwrap();
            s.c.execute(&format!("update runs set ended=ended-{KEPT_OUT_S}-1 where status='limit' and slot={slot}"), []).unwrap();
        };
        until("the task waits for an account", || s.task(id).unwrap().result.starts_with("waiting: "));
        passes(1);
        until("the second account is tried again", || starts(&s) == 4);
        // the time to wait is over, and the first account has room again
        s.set_cfg("capacity_wait_s", "0").unwrap();
        passes(0);
    });
    run_task(&s, t.id).unwrap();
    time.join().unwrap();
    assert_eq!(runs(&s, t.id), [(0, "limit"), (1, "fail"), (1, "limit"), (1, "limit")].map(|(slot, status)| (slot, status.to_string())));
    let b = s.task(t.id).unwrap();
    assert_eq!((b.status.as_str(), b.result.as_str()), ("blocked", "slot 0 refused its last attempt for a limit; run it again"));
}

/// `capacity_wait_s` ends the wait also where no look without an account comes again. Accounts that refuse in
/// turn, each before its agent did anything and only after a while, are free again by the time the other has
/// refused: the runner finds an account at every look. The time waited is looked at when such an attempt ends, so
/// the attempts, none of them counted, do not follow one another for as long as the refusals last.
#[test]
fn a_wait_is_over_when_its_time_is_though_an_account_is_free_at_every_look() {
    let _g = env_lock();
    let s = Store::temp();
    // refused at its first forty starts, each time after a moment; then it does its work, so that a runner which
    // went on and on comes to an end too, with a task that is done (after twelve seconds at the least)
    let body = format!("n=$(cat {0}/starts.txt 2>/dev/null | wc -l); echo started >> {0}/starts.txt\nif [ \"$n\" -lt 40 ]; then sleep 0.3; {LIMIT}; fi\n{DONE}", s.kh);
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, &body));
    let v = vault(&s);
    for (slot, tok) in [(0, "tok0"), (1, "tok1")] {
        v.put(slot, tok, "a@b").unwrap();
        s.put_account(slot, "a@b", "").unwrap();
    }
    s.set_cfg("capacity_wait_s", "3").unwrap();
    let t = task(&s, "refused in turn", "x", "grep -q good out.txt", "");
    s.claim(t.id, me()).unwrap();
    let (kh, id) = (s.kh.clone(), t.id);
    // (time passes all the while: every refusal is over as soon as it is on record)
    let time = std::thread::spawn(move || {
        let s = Store::open(&kh).unwrap();
        while s.task(id).unwrap().status == "running" {
            pass_time(&s);
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    });
    run_task(&s, t.id).unwrap();
    time.join().unwrap();
    let b = s.task(t.id).unwrap();
    assert_eq!((b.status.as_str(), b.attempts), ("blocked", 0), "{:?}", runs(&s, t.id));
    assert!(b.result.contains(" refused its last attempt for a limit; run it again"), "{}", b.result);
    // each account once, the wait, and then what three seconds have room for
    assert!((3..40).contains(&starts(&s)), "{:?}", runs(&s, t.id));
}

/// An attempt that worked and then ended as refused, with no window named by the server, is repeated on its
/// account once by a runner that waits, when the quarter of an hour is over, and after a second of that kind there
/// no more: kfk cannot tell such a refusal from an agent whose output only reads like one, and attempts of that
/// kind are not counted. Where that leaves no account to go back to, the task is set aside at once, and does not
/// wait for nothing.
#[test]
fn an_attempt_that_worked_and_named_no_window_is_repeated_once_on_its_account() {
    let _g = env_lock();
    for pool in [false, true] {
        let s = Store::temp();
        // works and is then refused at its first six starts: more often than it is started here, and not for
        // ever, so that a runner which went back again and again would come to an end too
        let body = format!("n=$(cat {0}/starts.txt 2>/dev/null | wc -l); echo started >> {0}/starts.txt\nif [ \"$n\" -lt 6 ]; then {WORKED}; fi\n{DONE}", s.kh);
        std::env::set_var("KFK_CLAUDE", fake(&s.kh, &body));
        if pool {
            let v = vault(&s);
            for (slot, tok) in [(0, "tok0"), (1, "tok1")] {
                v.put(slot, tok, "a@b").unwrap();
                s.put_account(slot, "a@b", "").unwrap();
            }
        }
        s.set_cfg("capacity_wait_s", "60").unwrap();
        let t = task(&s, "worked, then refused", "x", "grep -q good out.txt", "");
        s.claim(t.id, me()).unwrap();
        // (time passes as fast as the runner looks: whenever the task says that it waits, every refusal is over)
        let (kh, id) = (s.kh.clone(), t.id);
        let time = std::thread::spawn(move || {
            let s = Store::open(&kh).unwrap();
            while s.task(id).unwrap().status == "running" {
                if s.task(id).unwrap().result.starts_with("waiting: ") {
                    pass_time(&s);
                }
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
        });
        let began = std::time::Instant::now();
        run_task(&s, t.id).unwrap();
        time.join().unwrap();
        // (With a pool the first account has room again when the task is set aside, and its time is over; the
        // login's second refusal is of this moment.)
        let (tried, says) = match pool {
            true => (vec![0, 1, 0, 1], "slot 0 refused its last attempt for a limit; run it again"),
            false => (vec![LOGIN, LOGIN], "the saved login refused its last attempt for a limit; run it again from "),
        };
        assert_eq!(runs(&s, t.id), tried.into_iter().map(|slot| (slot, "limit".to_string())).collect::<Vec<_>>(), "pool: {pool}");
        let b = s.task(t.id).unwrap();
        assert_eq!((b.status.as_str(), b.attempts), ("blocked", 0), "pool: {pool}");
        assert!(b.result.starts_with(says), "pool: {pool}: {}", b.result);
        // (set aside at the look after the second attempt of that kind, and not when the minute it may wait is over)
        assert!(began.elapsed() < std::time::Duration::from_secs(30), "pool: {pool}: {:?}", began.elapsed());
    }
}

/// A task that waits names no account that its runner has given up: nothing is tried there at the time the task
/// would name. (Here the account answers with room again inside its quarter of an hour, and the other is full.)
#[test]
fn a_task_that_waits_names_no_account_that_its_runner_has_given_up() {
    let _g = env_lock();
    let s = Store::temp();
    let body = format!("n=$(cat {0}/starts.txt 2>/dev/null | wc -l); echo started >> {0}/starts.txt\nif [ \"$n\" -lt 6 ]; then {WORKED}; fi\n{DONE}", s.kh);
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, &body));
    let v = vault(&s);
    for (slot, tok) in [(0, "tok0"), (1, "tok1")] {
        v.put(slot, tok, "a@b").unwrap();
        s.put_account(slot, "a@b", "").unwrap();
    }
    // (slot 1 is full by its numbers all along: every attempt is on slot 0)
    s.record_windows(1, &[("seven_day".to_string(), Win { util: Some(99.0), reset: Some(now() + 5000.0), status: None })].into_iter().collect(), "sonnet").unwrap();
    s.set_cfg("capacity_wait_s", "6").unwrap();
    let t = task(&s, "worked twice, refused twice", "x", "grep -q good out.txt", "");
    s.claim(t.id, me()).unwrap();
    let (kh, id) = (s.kh.clone(), t.id);
    let later = std::thread::spawn(move || {
        let s = Store::open(&kh).unwrap();
        let says = |words: &str| until(words, || s.task(id).unwrap().result.starts_with(words));
        let room = || s.c.execute("update accounts set windows='{}' where slot=0", []).unwrap();
        // the first wait: the refusal is over, and the runner goes back
        says("waiting: ");
        room();
        s.c.execute(&format!("update runs set ended=ended-{KEPT_OUT_S}-1 where status='limit'"), []).unwrap();
        until("the account is tried again", || starts(&s) == 2);
        // the second wait: the account has room again, and its second refusal is not over
        says("waiting: ");
        room();
        let mut said = vec![];
        while s.task(id).unwrap().status == "running" {
            said.push(s.task(id).unwrap().result);
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        said
    });
    run_task(&s, t.id).unwrap();
    let said = later.join().unwrap();
    assert!(said.len() >= 10 && said.iter().all(|words| !words.contains("earliest retry")), "{said:?}");
    assert_eq!(runs(&s, t.id), [(0, "limit".to_string()), (0, "limit".to_string())]);
    let b = s.task(t.id).unwrap();
    assert_eq!((b.status.as_str(), b.attempts), ("blocked", 0));
    assert!(b.result.starts_with("slot 0 refused its last attempt for a limit; run it again from "), "{}", b.result);
}

/// A login that the server will not sign in is left alone for an hour by the task that it refused, and the task
/// says what the refusal was: a credential does not mend itself as a limit does.
#[test]
fn with_no_pool_a_refused_sign_in_leaves_the_login_alone_for_an_hour() {
    let _g = env_lock();
    let s = Store::temp();
    // (refused at its first three starts only, so that a runner which started it again at once would come to an
    // end too, and be seen by how often it did)
    let refused = r#"echo '{"type":"result","is_error":true,"result":"Failed to authenticate. API Error: 401 OAuth access token is invalid."}'; exit 1"#;
    let body = format!("n=$(cat {0}/starts.txt 2>/dev/null | wc -l); echo started >> {0}/starts.txt\nif [ \"$n\" -lt 3 ]; then {refused}; fi\n{DONE}", s.kh);
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, &body));
    let t = task(&s, "x", "x", "true", "");
    s.claim(t.id, me()).unwrap();
    run_task(&s, t.id).unwrap();
    assert_eq!((runs(&s, t.id), starts(&s)), (vec![(LOGIN, "limit".to_string())], 1));
    let b = s.task(t.id).unwrap();
    assert_eq!((b.status.as_str(), b.attempts), ("blocked", 0));
    // (no time: at none of them is the login signed in again by itself)
    assert_eq!(b.result, "the saved login refused its last attempt at sign-in (Failed to authenticate. API Error: 401 OAuth access token is invalid.); its owner signs in (claude, then /login), then run it again");
    let kept = kept_from(&s, t.id, 0, "sonnet", true, &[]).unwrap();
    let left: Vec<f64> = kept.iter().map(|k| k.until - now()).collect();
    assert!(left.len() == 1 && left[0] > SIGN_IN_OUT_S - 100.0 && left[0] <= SIGN_IN_OUT_S, "{kept:?}");
}

/// What a runner leaves alone: an account that refused an attempt of its task for a limit, until that refusal is
/// over as the server said it, and for a quarter of an hour where nothing says when. Not what the task met before
/// the runner had it, which goes by the order of the runs and not by the clock; and how full an account is by its
/// numbers is not this rule's business.
#[test]
fn an_account_that_refused_an_attempt_is_left_alone_for_a_while() {
    let s = Store::temp();
    s.put_account(0, "a@b", "").unwrap();
    let (t, at) = (task(&s, "x", "x", "true", ""), now());
    let refused = |slot: i64, ago: f64, what: &str| {
        let row = format!("insert into runs(task,attempt,slot,model,effort,status,started,ended,note) values({},1,{slot},'sonnet','e','limit',0,{},'{what} on this account; moved to another')", t.id, at - ago);
        s.c.execute(&row, []).unwrap();
    };
    // (the slot, in how many seconds its refusal is over, what the refusal was) for a runner that took the task
    // after so many of its runs: `kept` for one that waits for an account
    let all = |after: i64, waits: bool, never: &[i64]| kept_from(&s, t.id, after, "sonnet", waits, never).unwrap().into_iter().map(|k| (k.slot, (k.until - at).round(), if k.sign_in.is_some() { "at sign-in" } else { "for a limit" })).collect::<Vec<_>>();
    let kept = |after: i64| all(after, true, &[]);
    let (limit, auth) = ((0, 800.0, "for a limit"), (LOGIN, 890.0, "at sign-in"));
    refused(0, 100.0, "usage limit");
    refused(LOGIN, 10.0, "auth rejected");
    assert_eq!((kept(0), kept(1), kept(2)), (vec![limit, auth], vec![auth], vec![]));
    // A window that the server refused there, and that binds the model, keeps the runner away until it ends: the
    // later one of two, be that sooner or later than the quarter of an hour.
    let win = |name: &str, util: f64, ends_in: f64, status: Option<&str>| -> Wins { [(name.to_string(), Win { util: Some(util), reset: Some(at + ends_in), status: status.map(str::to_string) })].into_iter().collect() };
    let clear = || s.c.execute("update accounts set windows='{}' where slot=0", []).unwrap();
    s.record_windows(0, &win("five_hour", 100.0, 5000.0, Some("rejected")), "sonnet").unwrap();
    s.record_windows(0, &win("seven_day", 100.0, 300.0, Some("rejected")), "sonnet").unwrap();
    assert_eq!(kept(0), [(0, 5000.0, "for a limit"), auth]);
    clear();
    s.record_windows(0, &win("five_hour", 100.0, 300.0, Some("rejected")), "sonnet").unwrap();
    assert_eq!(kept(0), [(0, 300.0, "for a limit"), auth]);
    // One that has ended since the attempt: the server said until then, and a runner that waits tries the account
    // again. One that does not wait leaves it alone all the same: it does not go round the accounts twice. Nor does
    // a runner go back to an account that it has given up for good.
    clear();
    s.record_windows(0, &win("five_hour", 100.0, -5.0, Some("rejected")), "sonnet").unwrap();
    let over = vec![(0, -5.0, "for a limit"), auth];
    assert_eq!((kept(0), all(0, false, &[]), all(0, true, &[0])), (vec![auth], over.clone(), over));
    // (After an attempt that was judged since, a runner that does not wait goes by the time as well; an account that was
    // given up stays so, and one that refused after that attempt is left alone as before.)
    let judged = |slot: i64| s.c.execute(&format!("insert into runs(task,attempt,slot,model,effort,status,started,ended,note) values({},1,{slot},'sonnet','e','fail',0,{at},'')", t.id), []).unwrap();
    judged(5);
    assert_eq!((all(0, false, &[]), all(0, false, &[0]).len()), (vec![auth], 2));
    refused(6, KEPT_OUT_S + 10.0, "usage limit");
    assert_eq!(all(0, false, &[]), [(6, -10.0, "for a limit"), auth]);
    s.c.execute("delete from runs where slot in (5,6)", []).unwrap();
    // (and each says whether its runner goes back to it)
    let again = |never: &[i64]| kept_from(&s, t.id, 0, "sonnet", false, never).unwrap().into_iter().map(|k| (k.slot, k.again)).collect::<Vec<_>>();
    assert_eq!((again(&[]), again(&[0])), (vec![(0, true), (LOGIN, true)], vec![(0, false), (LOGIN, true)]));
    // Not a window of another family, nor one that is full by its number only, nor one that was over before the
    // attempt ended, nor one whose end is not known: then it is the quarter of an hour.
    clear();
    s.record_windows(0, &win("blocked", 100.0, 5000.0, Some("rejected")), "opus").unwrap();
    s.record_windows(0, &win("seven_day", 99.0, 5000.0, None), "sonnet").unwrap();
    s.record_windows(0, &win("five_hour", 100.0, -150.0, Some("rejected")), "sonnet").unwrap();
    s.record_windows(0, &[("weekly".to_string(), Win { util: None, reset: None, status: Some("rejected".into()) })].into_iter().collect(), "sonnet").unwrap();
    assert_eq!(kept(0), [limit, auth]);
    // an account that is gone from the pool since is left alone as long, by the attempt alone
    refused(7, 30.0, "usage limit");
    assert_eq!(kept(1), [(7, 870.0, "for a limit"), (LOGIN, 890.0, "at sign-in")]);
    // And after the quarter of an hour, none of them is, by a runner that waits. (The window of slot 0 that ended
    // 150 seconds ago is now one that ended after the attempt: the end of that refusal, as the server said it.)
    s.c.execute(&format!("update runs set ended=ended-{KEPT_OUT_S} where task={}", t.id), []).unwrap();
    assert!(kept(0).is_empty());
    assert_eq!(all(0, false, &[]).iter().map(|k| (k.0, k.1)).collect::<Vec<_>>(), [(0, -150.0), (7, -30.0), (LOGIN, -10.0)]);
}
