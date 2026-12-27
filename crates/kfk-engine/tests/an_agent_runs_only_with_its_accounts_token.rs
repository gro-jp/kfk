mod common;
use common::*;
use std::thread::JoinHandle;

/// A pool of these slots, each with an account; an agent that writes down on what token it was started and what its
/// task says meanwhile, and does its work.
fn pool(s: &Store, slots: &[i64]) {
    slots.iter().for_each(|slot| s.put_account(*slot, "a@b", "").unwrap());
    let body = r#"echo "${CLAUDE_CODE_OAUTH_TOKEN-none}: $(sqlite3 -cmd '.timeout 60000' KH/kfk.db "select result from tasks where id=${KFK_TASK#*T-}" 2>&1)" >> KH/started.txt"#;
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, &format!("{}\n{DONE}", body.replace("KH", &s.kh))));
}

/// of each agent that was started: its token (`none` where it was given none), and what its task said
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
    // (its attempt has ended by then: no agent's place is held, and it is not counted)
    let (x, runs) = (s.task(id).unwrap(), s.runs_of(id).unwrap());
    assert_eq!((x.status.as_str(), x.attempts, runs.len(), runs[0].status.as_str(), started(s).as_str()), ("running", 0, 1, "error", ""));
    (t, runner)
}

/// the store holds this, whole from one moment to the next
fn holds(s: &Store, tokens: &str) {
    fs::write(format!("{}/tok.new", s.kh), tokens).unwrap();
    fs::rename(format!("{}/tok.new", s.kh), format!("{}/tok.json", s.kh)).unwrap();
}

fn done(runner: JoinHandle<()>) {
    until("the runner is done", || runner.is_finished());
    runner.join().unwrap();
}

/// An agent of an account of the pool whose token cannot be read would run on the login Claude Code has, outside the
/// choice of accounts. None is started: the runner waits, the task says for what, and once the store can be read it
/// goes on by itself, at the same try, with the task as it is then.
#[test]
fn while_the_token_store_cannot_be_read_a_runner_waits_and_then_goes_on_by_itself() {
    let _g = env_lock();
    let s = Store::temp();
    pool(&s, &[0]);
    let (t, runner) = waits_for_the_store(&s);
    // (still so at the next look, two seconds later; the task is corrected meanwhile)
    s.set_field(t.id, "spec", "corrected while it waited").unwrap();
    std::thread::sleep(std::time::Duration::from_millis(3000));
    assert!(s.task(t.id).unwrap().result.starts_with("waiting: the token store cannot be read ("));
    holds(&s, r#"{"0":"tok0"}"#);
    done(runner);
    let (x, runs) = (s.task(t.id).unwrap(), s.runs_of(t.id).unwrap());
    assert_eq!((x.status.as_str(), x.attempts), ("done", 1));
    assert_eq!(runs.iter().map(|r| (r.attempt, r.status.as_str())).collect::<Vec<_>>(), [(1, "error"), (1, "pass")]);
    assert_eq!(started(&s), "tok0: \n", "one agent, on its token, and nothing of the wait on the task");
    assert!(fs::read_to_string(format!("{}/runs/{}/prompt.md", s.kh, runs[1].id)).unwrap().contains("corrected while it waited"));
}

/// The way round a store that stays locked: with every account off no token is needed, and agents run on the saved
/// login. A runner that waits takes it at once.
#[test]
fn a_runner_that_waits_for_the_store_goes_on_when_every_account_is_off() {
    let _g = env_lock();
    let s = Store::temp();
    pool(&s, &[0]);
    let (t, runner) = waits_for_the_store(&s);
    s.set_off(0, true).unwrap();
    done(runner);
    assert_eq!((s.task(t.id).unwrap().status.as_str(), started(&s).as_str()), ("done", "none: \n"));
    assert_eq!(s.runs_of(t.id).unwrap().iter().map(|r| (r.slot, r.status.as_str())).collect::<Vec<_>>(), [(0, "error"), (LOGIN, "pass")]);
}

/// A task that is taken away while its runner waits is left: no agent is started for it later.
#[test]
fn a_runner_that_waits_for_the_store_leaves_a_task_that_was_taken_away() {
    let _g = env_lock();
    let s = Store::temp();
    pool(&s, &[0]);
    let (t, runner) = waits_for_the_store(&s);
    s.set_status(t.id, "cancelled", Some("not needed any more")).unwrap();
    holds(&s, r#"{"0":"tok0"}"#);
    done(runner);
    let x = s.task(t.id).unwrap();
    assert_eq!((x.status.as_str(), x.result.as_str(), started(&s).as_str(), s.runs_of(t.id).unwrap().len()), ("cancelled", "not needed any more", "", 1));
}

/// An account for which no token is kept (its entry is gone from the Keychain) is left for another, uncounted. With no
/// other the task is set aside, and names it. No mark is put on the account: a node that runs there has the token
/// that it was started with, and would be moved for it.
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
    let (done, runs) = run("x");
    assert_eq!(runs.iter().map(|r| (r.slot, r.status.as_str())).collect::<Vec<_>>(), [(0, "limit"), (1, "pass")]);
    assert_eq!((done.status.as_str(), done.attempts, runs[0].note.as_str()), ("done", 1, "auth rejected on this account (it holds no token); moved to another"));
    assert!(s.account(0).unwrap().unwrap().wins.is_empty());
    s.set_off(1, true).unwrap();
    let (aside, runs) = run("y");
    assert_eq!((runs.len(), aside.status.as_str(), aside.attempts), (1, "blocked", 0));
    assert_eq!(aside.result, "slot 0 refused its last attempt at sign-in (it holds no token); its owner signs it in again, then run it again");
    assert_eq!(started(&s), "tok1: \n", "no agent was started without a token");
}
