mod common;
use common::*;
use std::thread::JoinHandle;

/// a pool of these slots, each with an account; an agent that says on what token it was started, and does its work
fn pool(s: &Store, slots: &[i64]) {
    slots.iter().for_each(|slot| s.put_account(*slot, "a@b", "").unwrap());
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, &format!("echo \"${{CLAUDE_CODE_OAUTH_TOKEN-none}}\" >> {}/started.txt\n{DONE}", s.kh)));
}

/// the token of each agent that was started, `none` where it was given none
fn started(s: &Store) -> String {
    fs::read_to_string(format!("{}/started.txt", s.kh)).unwrap_or_default()
}

/// Starts the runner of a task in a thread, on a token store that cannot be read, and waits until the task says so.
fn waits_for_the_store(s: &Store) -> (Task, JoinHandle<()>) {
    fs::write(format!("{}/tok.json", s.kh), "not json").unwrap();
    let t = task(s, "x", "x", "grep -q good out.txt", "");
    assert!(s.claim(t.id, me()).unwrap());
    let (store, id) = (Store::open(&s.kh).unwrap(), t.id);
    let runner = std::thread::spawn(move || run_task(&store, id).unwrap());
    until("the task says what it waits for", || s.task(id).unwrap().result.starts_with(&format!("waiting: the token store cannot be read ({}/tok.json cannot be read: ", s.kh)));
    (t, runner)
}

/// An agent of an account of the pool whose token cannot be read would run on the login Claude Code has, outside the
/// choice of accounts. None is started: the attempt waits, the task says for what, and once the store can be read
/// it goes on by itself, as the same attempt.
#[test]
fn while_the_token_store_cannot_be_read_an_attempt_waits_and_then_goes_on_by_itself() {
    let _g = env_lock();
    let s = Store::temp();
    pool(&s, &[0]);
    let (t, runner) = waits_for_the_store(&s);
    assert_eq!((started(&s).as_str(), s.runs_of(t.id).unwrap().len()), ("", 1));
    fs::write(format!("{}/tok.new", s.kh), r#"{"0":"tok0"}"#).unwrap();
    fs::rename(format!("{}/tok.new", s.kh), format!("{}/tok.json", s.kh)).unwrap();
    until("the runner is done", || runner.is_finished());
    runner.join().unwrap();
    let (x, runs) = (s.task(t.id).unwrap(), s.runs_of(t.id).unwrap());
    assert_eq!((x.status.as_str(), x.attempts, runs.len(), runs[0].status.as_str(), started(&s).as_str()), ("done", 1, 1, "pass", "tok0\n"));
    assert!(!x.result.contains("waiting"), "{}", x.result);
}

/// An attempt that waits for its token can be ended like any other: no agent is started then.
#[test]
fn an_attempt_that_waits_for_its_token_can_be_ended() {
    let _g = env_lock();
    let s = Store::temp();
    pool(&s, &[0]);
    let (t, runner) = waits_for_the_store(&s);
    s.run_end(s.runs_of(t.id).unwrap()[0].id, "paused", None, "ended by the test").unwrap();
    until("the runner is done", || runner.is_finished());
    runner.join().unwrap();
    assert_eq!((started(&s).as_str(), s.runs_of(t.id).unwrap().len()), ("", 1));
}

/// An account for which no token is kept (its entry is gone from the Keychain) is out of the choice for an hour, like
/// one whose sign-in was refused, and the work goes on on another. With no other the task is set aside, and names it.
#[test]
fn an_account_that_holds_no_token_is_left_for_another() {
    let _g = env_lock();
    let s = Store::temp();
    pool(&s, &[0, 1]);
    vault(&s).put(1, "tok1", "a@b").unwrap();
    let w: Wins = [("seven_day".to_string(), Win { util: Some(50.0), ..Default::default() })].into_iter().collect();
    s.record_windows(1, &w, "sonnet").unwrap(); // slot 0 looks emptier, so it is tried first
    let run = |title: &str| {
        let t = task(&s, title, "x", "grep -q good out.txt", "");
        s.claim(t.id, me()).unwrap();
        run_task(&s, t.id).unwrap();
        (s.task(t.id).unwrap(), s.runs_of(t.id).unwrap())
    };
    let began = now();
    let (done, runs) = run("x");
    assert_eq!(runs.iter().map(|r| (r.slot, r.status.as_str())).collect::<Vec<_>>(), [(0, "limit"), (1, "pass")]);
    assert_eq!((done.status.as_str(), done.attempts, runs[0].note.as_str()), ("done", 1, "auth rejected on this account (it holds no token); moved to another"));
    let hour = s.account(0).unwrap().unwrap().wins["blocked@sonnet"].reset.unwrap() - began;
    assert!((3600.0..3700.0).contains(&hour), "{hour}");
    s.set_off(1, true).unwrap();
    let (aside, runs) = run("y");
    assert!(runs.is_empty() && aside.status == "blocked" && aside.result.ends_with("; slot 0 was refused at sign-in, which its owner mends"), "{}", aside.result);
    assert_eq!(started(&s), "tok1\n", "no agent was started without a token");
}
