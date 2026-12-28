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

/// what a task says while it waits for the token store
const WAITS: &str = "waiting: the token store cannot be read (";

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
    assert!(s.task(t.id).unwrap().result.starts_with(WAITS));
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
    done(runner); // (the store stays as it is: the runner does not go on asking it)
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

/// A Keychain that says this of slot 0, and cannot be asked for the token of slot 1: it is locked, and slot 0 has no
/// entry in it (it says so all the same); or it refuses the entry of slot 1 alone.
struct Locked(Option<&'static str>);
impl Vault for Locked {
    fn read(&self, slot: i64) -> anyhow::Result<Option<String>> {
        anyhow::ensure!(slot == 0, "locked");
        Ok(self.0.map(String::from))
    }
    fn put(&self, _: i64, _: &str, _: &str) -> anyhow::Result<()> {
        unreachable!()
    }
    fn relabel(&self, _: i64, _: &str) -> anyhow::Result<bool> {
        unreachable!()
    }
    fn del(&self, _: i64) -> anyhow::Result<()> { Ok(()) }
}

/// A task that is given slot 1 (it looks emptier than slot 0), whose token no attempt can read, and its runner in a
/// thread, which looks at `vault`.
fn meets_slot_1(s: &Store, vault: Locked) -> (i64, JoinHandle<()>) {
    pool(s, &[0, 1]);
    fs::write(format!("{}/tok.json", s.kh), "not json").unwrap();
    let w: Wins = [("seven_day".to_string(), Win { util: Some(50.0), ..Default::default() })].into_iter().collect();
    s.record_windows(0, &w, "sonnet").unwrap();
    let id = task(s, "x", "x", "grep -q good out.txt", "").id;
    assert!(s.claim(id, me()).unwrap());
    let store = Store::open(&s.kh).unwrap();
    (id, std::thread::spawn(move || kfk_engine::run_task(&store, &vault, id).unwrap()))
}

/// The runner goes by the account whose token could not be read. (By the other, it would start one attempt after
/// another, each to fail at once.)
#[test]
fn a_runner_that_waits_for_the_store_is_not_misled_by_another_account() {
    let _g = env_lock();
    for slot_0 in [None, Some("tok0")] {
        let s = Store::temp();
        let (id, runner) = meets_slot_1(&s, Locked(slot_0));
        until("the runner has looked at the store", || s.task(id).unwrap().result == format!("{WAITS}locked)"));
        std::thread::sleep(std::time::Duration::from_millis(1500));
        assert_eq!((s.runs_of(id).unwrap().len(), s.task(id).unwrap().result), (1, format!("{WAITS}locked)")), "{slot_0:?}");
        [0, 1].iter().for_each(|slot| assert!(s.set_off(*slot, true).unwrap()));
        done(runner);
        assert_eq!(s.runs_of(id).unwrap().iter().map(|r| (r.slot, r.status.as_str())).collect::<Vec<_>>(), [(1, "error"), (LOGIN, "pass")]);
    }
}

/// Where the store can be read at each look and fails each attempt all the same, the attempts come further and further
/// apart: a look alone does not begin the pauses anew.
#[test]
fn attempts_that_cannot_read_the_store_come_further_and_further_apart() {
    let _g = env_lock();
    let s = Store::temp();
    let (id, runner) = meets_slot_1(&s, Locked(Some("tok0")));
    until("the first attempt has ended", || s.task(id).unwrap().result.starts_with(WAITS));
    s.set_off(1, true).unwrap(); // (so the runner looks at slot 0, and its attempts go there)
    until("there are three attempts", || s.runs_of(id).unwrap().len() == 3);
    let at: Vec<f64> = s.runs_of(id).unwrap().iter().map(|r| r.started).collect();
    assert!(at[1] - at[0] >= 2.0 && at[2] - at[1] >= 4.0, "{at:?}");
    s.set_off(0, true).unwrap();
    done(runner);
    assert_eq!(s.runs_of(id).unwrap().iter().map(|r| (r.slot, r.status.as_str())).collect::<Vec<_>>(), [(1, "error"), (0, "error"), (0, "error"), (LOGIN, "pass")]);
}

/// "Within a minute of the store being readable again": the pauses between two looks grow, and no further than that.
#[test]
fn a_runner_looks_at_the_store_again_after_a_minute_at_the_most() {
    let pauses: Vec<u64> = std::iter::successors(Some(LOOK), |p| Some(next_look(*p))).take(7).map(|p| p.as_secs()).collect();
    assert_eq!(pauses, [2, 4, 8, 16, 32, 60, 60]);
}

/// Beside an account without a token there may be one that is only full, and takes the task sooner than an owner signs
/// anything in: the task says when, and names the other beside it. A runner that waits goes on as soon as the account
/// holds a token.
#[test]
fn an_account_without_a_token_is_named_beside_those_that_are_full() {
    let _g = env_lock();
    named_beside_the_full(None);
    named_beside_the_full(Some(format!("{}{}", kfk_token::KEY_PREFIX, "k".repeat(95)))); // (an API key is no token)
}

/// `kept`: what is kept for the account without a token
fn named_beside_the_full(kept: Option<String>) {
    let s = Store::temp();
    pool(&s, &[0, 1]);
    vault(&s).put(1, "tok1", "a@b").unwrap();
    kept.iter().for_each(|secret| vault(&s).put(0, secret, "a@b").unwrap());
    // (what is on record of slot 0 ends sooner, which frees nothing)
    let free = now() + 50_000.0;
    for (slot, util, reset) in [(0, 30.0, now() + 5000.0), (1, 100.0, free)] {
        let w: Wins = [("five_hour".to_string(), Win { util: Some(util), reset: Some(reset), ..Default::default() })].into_iter().collect();
        s.record_windows(slot, &w, "sonnet").unwrap();
    }
    let words = format!("no account has headroom for sonnet; earliest reset {}; slot 0 holds no token, which its owner mends", kfk_util::until(Some(free)));
    let says = |x: &Task| x.result.ends_with(&words);
    let t = task(&s, "x", "x", "grep -q good out.txt", "");
    s.claim(t.id, me()).unwrap();
    run_task(&s, t.id).unwrap();
    let x = s.task(t.id).unwrap();
    assert!(x.status == "blocked" && says(&x), "{} {}", x.status, x.result);
    s.set_cfg("capacity_wait_s", "600").unwrap();
    let t = task(&s, "y", "x", "grep -q good out.txt", "");
    assert!(s.claim(t.id, me()).unwrap());
    let (store, id) = (Store::open(&s.kh).unwrap(), t.id);
    let runner = std::thread::spawn(move || run_task(&store, id).unwrap());
    until("the task says what it waits for", || says(&s.task(id).unwrap()));
    vault(&s).put(0, "tok0", "a@b").unwrap();
    done(runner);
    assert_eq!((s.task(id).unwrap().status.as_str(), started(&s).as_str()), ("done", "tok0: \n"));
}

/// An account that was signed in is free for the task again, until an attempt finds it without a token once more: then
/// it is left alone as before, and not tried again and again because it held one in between.
#[test]
fn an_account_that_loses_its_token_again_is_left_alone_again() {
    let _g = env_lock();
    let s = Store::temp();
    pool(&s, &[0, 1]);
    vault(&s).put(1, "tok1", "a@b").unwrap();
    let w: Wins = [("five_hour".to_string(), Win { util: Some(100.0), reset: Some(now() + 50_000.0), ..Default::default() })].into_iter().collect();
    s.record_windows(1, &w, "sonnet").unwrap();
    s.set_cfg("capacity_wait_s", "600").unwrap();
    // (while the first agent runs, which does no work, the token it was started with is taken away)
    let body = r#"if [ "$CLAUDE_CODE_OAUTH_TOKEN" = first ]; then echo '{"1":"tok1"}' > KH/tok.json; else echo good > out.txt; fi
echo '{"type":"result","is_error":false,"result":"ok","usage":{}}'"#;
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, &body.replace("KH", &s.kh)));
    let id = task(&s, "x", "x", "grep -q good out.txt", "").id;
    assert!(s.claim(id, me()).unwrap());
    let store = Store::open(&s.kh).unwrap();
    let runner = std::thread::spawn(move || run_task(&store, id).unwrap());
    let runs = || s.runs_of(id).unwrap().iter().map(|r| (r.slot, r.status.clone())).collect::<Vec<_>>();
    let waits = || s.task(id).unwrap().result.ends_with("; slot 0 holds no token, which its owner mends");
    until("the task waits for an account", waits);
    vault(&s).put(0, "first", "a@b").unwrap();
    until("and waits again, once the token is gone", || runs().len() == 3 && waits());
    std::thread::sleep(std::time::Duration::from_millis(2500)); // (longer than its runner waits between two looks)
    assert_eq!(runs(), [(0, "limit".to_string()), (0, "fail".to_string()), (0, "limit".to_string())]);
    vault(&s).put(0, "second", "a@b").unwrap();
    done(runner);
    assert_eq!((s.task(id).unwrap().status.as_str(), s.task(id).unwrap().attempts, runs().len()), ("done", 2, 4));
}

/// An API key where a token belongs is no token: no agent is started with it, and the account is left for another as
/// one without a token is. A runner that waits does not take the account for one that was signed in; nor does one of an
/// earlier kfk, which would for the words of an account without a token, so the attempt says it in others.
#[test]
fn an_account_whose_entry_is_an_api_key_is_one_without_a_token() {
    let _g = env_lock();
    let s = Store::temp();
    pool(&s, &[0]);
    vault(&s).put(0, &format!("{}{}", kfk_token::KEY_PREFIX, "k".repeat(95)), "a@b").unwrap();
    s.set_cfg("capacity_wait_s", "600").unwrap();
    let id = task(&s, "x", "x", "grep -q good out.txt", "").id;
    assert!(s.claim(id, me()).unwrap());
    let store = Store::open(&s.kh).unwrap();
    let runner = std::thread::spawn(move || run_task(&store, id).unwrap());
    let runs = || s.runs_of(id).unwrap();
    until("the first attempt has ended", || runs().iter().any(|r| r.status == "limit"));
    std::thread::sleep(std::time::Duration::from_millis(2500)); // (longer than its runner waits between two looks)
    let all = runs();
    assert_eq!(all.iter().map(|r| (r.status.as_str(), r.note.as_str())).collect::<Vec<_>>(), [("limit", "auth rejected on this account (it holds an API key, not a token); moved to another")]);
    assert_eq!((s.task(id).unwrap().attempts, started(&s).as_str()), (0, ""));
    assert!(s.task(id).unwrap().result.contains("slot 0 refused its last attempt at sign-in (it holds an API key, not a token); its owner signs it in again; earliest retry "), "{}", s.task(id).unwrap().result);
    assert!(s.account(0).unwrap().unwrap().wins.is_empty());
    vault(&s).put(0, "tok0", "a@b").unwrap();
    done(runner);
    assert_eq!((s.task(id).unwrap().status.as_str(), started(&s).as_str()), ("done", "tok0: \n"));
}

/// An account on an API key takes no attempt without its owner's yes to paying, whatever its entry holds: an attempt
/// that is on it all the same (a kfk that knows no kinds chose it) starts no agent and does not look at what is kept
/// there. No runner goes back to it for a token that it finds.
#[test]
fn an_account_on_an_api_key_takes_no_attempt_without_a_yes_whatever_is_kept_for_it() {
    let _g = env_lock();
    let s = Store::temp();
    pool(&s, &[0]);
    vault(&s).put(0, "tok0", "a@b").unwrap();
    s.set_cfg("capacity_wait_s", "600").unwrap();
    let id = task(&s, "x", "x", "grep -q good out.txt", "").id;
    assert!(s.claim(id, me()).unwrap());
    let kfk_store::Gate::Started { run, .. } = s.begin_run(id, me(), 1, "sonnet", "medium", &[]).unwrap() else { panic!() };
    s.run_place(run, &format!("{}/runs/{run}", s.kh), &s.kh).unwrap();
    s.c.execute("update accounts set kind='key' where slot=0", []).unwrap();
    struct Unasked;
    impl kfk_token::Vault for Unasked {
        fn read(&self, slot: i64) -> anyhow::Result<Option<String>> {
            panic!("slot {slot} was looked at")
        }
        fn put(&self, _: i64, _: &str, _: &str) -> anyhow::Result<()> {
            unreachable!()
        }
        fn relabel(&self, _: i64, _: &str) -> anyhow::Result<bool> {
            unreachable!()
        }
        fn del(&self, _: i64) -> anyhow::Result<()> { Ok(()) }
    }
    attempt(&s, &Unasked, run).unwrap();
    let runs = || s.runs_of(id).unwrap().iter().map(|r| (r.slot, r.status.clone(), r.note.clone())).collect::<Vec<_>>();
    let refused = (0, "limit".to_string(), "the API key in slot 0 is off; moved to another".to_string());
    assert_eq!((runs(), started(&s).as_str()), (vec![refused.clone()], ""));
    // With it as the only account, the task goes on on the saved login, with no token and no key.
    let store = Store::open(&s.kh).unwrap();
    done(std::thread::spawn(move || run_task(&store, id).unwrap()));
    assert_eq!((runs().len(), &runs()[0], runs()[1].0, runs()[1].1.as_str()), (2, &refused, kfk_usage::LOGIN, "pass"));
    assert_eq!(started(&s), "none: \n");
}
