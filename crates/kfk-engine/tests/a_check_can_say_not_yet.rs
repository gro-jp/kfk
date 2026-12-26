mod common;
use common::*;
use kfk_store::How;
use std::path::Path;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// a check that says "not yet" (75) so many times, then what it says after; it counts itself in `<kh>/checks`
fn check(s: &Store, times: usize, then: i64) -> String {
    format!("n=$(cat {0}/checks 2>/dev/null || echo 0); echo $((n+1)) > {0}/checks; [ $n -lt {times} ] && exit 75; [ -e {0}/red ] && {{ echo CI_RED; exit 1; }}; exit {then}", s.kh)
}

fn checks(s: &Store) -> usize {
    fs::read_to_string(format!("{}/checks", s.kh)).map(|n| n.trim().parse().unwrap_or(0)).unwrap_or(0)
}

/// an agent that counts how often it was started, and says whether background work was turned off for it
fn agent(s: &Store) -> String {
    fake(&s.kh, &format!("echo x >> {0}/agents; echo \"${{CLAUDE_CODE_DISABLE_BACKGROUND_TASKS:-on}}\" > {0}/background\n{DONE}", s.kh))
}

fn agents(s: &Store) -> usize {
    fs::read_to_string(format!("{}/agents", s.kh)).map(|t| t.lines().count()).unwrap_or(0)
}

/// (a pause of no time is one of a second: the least kfk goes by, which is the pause the task then names)
fn quick(s: &Store, wait: &str) {
    s.set_cfg("check_retry_s", "0").unwrap();
    s.set_cfg("check_wait_s", wait).unwrap();
}

fn runner(s: &Store, t: &Task) -> JoinHandle<()> {
    assert!(s.claim(t.id, me()).unwrap());
    let (home, id) = (s.kh.clone(), t.id);
    std::thread::spawn(move || run_task(&Store::open(&home).unwrap(), id).unwrap())
}

fn done(s: &Store, t: &Task, it: JoinHandle<()>) -> Task {
    until("the runner is done", || it.is_finished());
    it.join().unwrap();
    s.task(t.id).unwrap()
}

/// "Not yet", then yes: the check alone is run again, without the agent; one attempt, done, and the task said what it
/// waited for meanwhile. The agent ran with background work turned off.
#[test]
fn a_check_that_says_not_yet_is_run_again_without_the_agent() {
    let _g = env_lock();
    let s = Store::temp();
    std::env::set_var("KFK_CLAUDE", agent(&s));
    quick(&s, "60");
    let t = task(&s, "waits for CI", "x", &check(&s, 2, 0), "");
    let it = runner(&s, &t);
    until("it waits", || s.task(t.id).unwrap().result.starts_with("waiting: its check says not yet (exit 75); kfk runs it again every 1s"));
    let x = done(&s, &t, it);
    let runs = s.runs_of(t.id).unwrap();
    assert_eq!((x.status.as_str(), x.attempts, runs.len(), runs[0].status.as_str(), agents(&s), checks(&s)), ("done", 1, 1, "pass", 1, 3));
    assert!(runs[0].pending_since.is_some() && x.result.contains("check passed on attempt 1"), "{}", x.result);
    assert!(fs::read_to_string(format!("{}/prompt.md", runs[0].dir)).unwrap().contains("exit 0 = pass, 75 = your work is done and what it waits for has not settled"));
    assert_eq!(fs::read_to_string(format!("{}/background", s.kh)).unwrap().trim(), "1");
    // with background work allowed, the agent has it
    s.set_cfg("agent_background", "on").unwrap();
    let t = task(&s, "may work in the background", "x", "true", "");
    done(&s, &t, runner(&s, &t));
    assert_eq!(fs::read_to_string(format!("{}/background", s.kh)).unwrap().trim(), "on");
}

/// "Not yet", then no: an ordinary failure, and the next attempt is told what the check said.
#[test]
fn a_check_that_turns_red_after_not_yet_fails_as_ever() {
    let _g = env_lock();
    let s = Store::temp();
    std::env::set_var("KFK_CLAUDE", agent(&s));
    quick(&s, "60");
    let t = task(&s, "CI turns red", "x", &check(&s, 1, 0), "");
    fs::write(format!("{}/red", s.kh), "").unwrap();
    let it = runner(&s, &t);
    until("the first attempt has failed", || s.runs_of(t.id).unwrap().first().is_some_and(|r| r.status == "fail"));
    fs::remove_file(format!("{}/red", s.kh)).unwrap();
    let x = done(&s, &t, it);
    let runs = s.runs_of(t.id).unwrap();
    assert_eq!((x.status.as_str(), runs.iter().map(|r| (r.status.as_str(), r.check_rc)).collect::<Vec<_>>()), ("done", vec![("fail", Some(1)), ("pass", Some(0))]));
    assert!(fs::read_to_string(format!("{}/prompt.md", runs[1].dir)).unwrap().contains("CI_RED"));
}

/// "Not yet" for longer than it is given, or "what I need is not there": the task is set aside, uncounted, with no
/// other attempt and no dearer model; reopened, it begins on the same rung, without being told of a failure.
#[test]
fn a_check_that_never_settles_sets_its_task_aside() {
    let _g = env_lock();
    let s = Store::temp();
    std::env::set_var("KFK_CLAUDE", agent(&s));
    quick(&s, "2");
    let t = task(&s, "CI never settles", "x", &check(&s, 1000, 0), "");
    let x = done(&s, &t, runner(&s, &t));
    let runs = s.runs_of(t.id).unwrap();
    assert_eq!((x.status.as_str(), x.attempts, runs.len(), runs[0].status.as_str(), runs[0].check_rc, agents(&s)), ("blocked", 0, 1, "fail", Some(75), 1));
    // (in two seconds the check ran once, and again after each pause: a pause is no less than a second)
    assert!(checks(&s) <= 3, "{} runs of the check in two seconds", checks(&s));
    assert!(x.result.starts_with(&format!("kfk could not finish it: its check still said not yet (exit 75) after 2s. The agent's work is done: see what the check waits for (kfk task show {0}); once it has settled, kfk run {0} goes on, on the same rung", t.label)), "{}", x.result);
    s.set_status(t.id, "todo", None).unwrap();
    fs::write(format!("{}/checks", s.kh), "1000").unwrap();
    let x = done(&s, &t, runner(&s, &t));
    let runs = s.runs_of(t.id).unwrap();
    assert_eq!((x.status.as_str(), runs[1].attempt, runs[1].model.as_str()), ("done", 1, runs[0].model.as_str()));
    assert!(!fs::read_to_string(format!("{}/prompt.md", runs[1].dir)).unwrap().contains("previous attempt"));
    // What it needs is not there: set aside at once, with what the check said. That is for whoever owns the task
    // to mend or to ask about: a check does not call for the owner, whatever it prints.
    let t = task(&s, "no Xcode licence", "x", "echo 'needs owner: xcrun: error: the licence is not agreed to' >&2; exit 69", "");
    let x = done(&s, &t, runner(&s, &t));
    let runs = s.runs_of(t.id).unwrap();
    assert_eq!((x.status.as_str(), x.attempts, runs.len(), runs[0].check_rc), ("blocked", 0, 1, Some(69)));
    assert!(x.result.starts_with("set aside: its check says what it needs is not there (exit 69): needs owner: xcrun: error: the licence is not agreed to"), "{}", x.result);
    assert!(!x.asks_owner());
    // A review says so that it asks for changes: that is its verdict, set aside at once and uncounted like the
    // other, and it is counted as a round in which changes were asked on the work it reads.
    let review = task(&s, "review 1 of it", "x", "echo 'CHANGES: 2 blocking' >&2; exit 69", "");
    s.set_field(review.id, "reviews", &t.label).unwrap();
    let x = done(&s, &s.task(review.id).unwrap(), runner(&s, &review));
    assert_eq!((x.status.as_str(), x.attempts), ("blocked", 0));
    assert!(x.result.starts_with("changes asked (exit 69): CHANGES: 2 blocking"), "{}", x.result);
    assert!(x.asked_changes() && !x.asks_owner());
    assert_eq!(s.reviews_of(t.id).unwrap().iter().map(|r| (r.id, r.verdicts, r.asked)).collect::<Vec<_>>(), [(review.id, 1, 1)]);
}

/// Less than no time to wait is no time: the check is not run again, and the task names the wait that was kept.
#[test]
fn a_wait_of_less_than_nothing_is_none() {
    let _g = env_lock();
    let s = Store::temp();
    std::env::set_var("KFK_CLAUDE", agent(&s));
    quick(&s, "-5");
    let t = task(&s, "CI is given no time", "x", &check(&s, 1000, 0), "");
    let x = done(&s, &t, runner(&s, &t));
    assert_eq!((x.status.as_str(), x.attempts, checks(&s)), ("blocked", 0, 1));
    assert!(x.result.starts_with("kfk could not finish it: its check still said not yet (exit 75) after 0s. "), "{}", x.result);
}

/// While a check only waits, its attempt holds no place among the agents: another task runs meanwhile.
#[test]
fn a_waiting_check_holds_no_place() {
    let _g = env_lock();
    let s = Store::temp();
    std::env::set_var("KFK_CLAUDE", agent(&s));
    quick(&s, "120");
    s.set_cfg("max_agents", "1").unwrap();
    let go = format!("{}/settled", s.kh);
    let _go = LetGo(go.clone());
    let a = task(&s, "waits for CI", "x", &format!("[ -e {go} ] || exit 75"), "");
    let first = runner(&s, &a);
    until("it waits", || s.runs_of(a.id).unwrap().first().is_some_and(|r| r.pending_since.is_some()));
    let b = task(&s, "meanwhile", "x", "true", "");
    assert_eq!(done(&s, &b, runner(&s, &b)).status, "done");
    fs::write(&go, "").unwrap();
    assert_eq!(done(&s, &a, first).status, "done");
    assert!(s.pending_tasks().unwrap().is_empty());
}

/// A wait that is stopped (pause --stop), or whose task is taken away, ends within moments, with no verdict and no
/// further check.
#[test]
fn a_waiting_check_is_stopped_at_once() {
    let _g = env_lock();
    let s = Store::temp();
    std::env::set_var("KFK_CLAUDE", agent(&s));
    s.set_cfg("check_retry_s", "120").unwrap();
    s.set_cfg("check_wait_s", "3600").unwrap();
    let t = task(&s, "stopped while it waits", "x", &check(&s, 1000, 0), "");
    let it = runner(&s, &t);
    until("it waits", || checks(&s) == 1 && s.runs_of(t.id).unwrap()[0].pending_since.is_some());
    let began = Instant::now();
    assert!(pause(&s, t.id, How::Stop).unwrap().paused);
    let x = done(&s, &t, it);
    assert!(began.elapsed() < Duration::from_secs(20), "{:?}", began.elapsed());
    assert_eq!((x.status.as_str(), x.attempts, s.runs_of(t.id).unwrap()[0].status.as_str(), checks(&s), x.result.as_str()), ("todo", 0, "paused", 1, ""));
    resume(&s, t.id).unwrap();
    // dropped while it waits: the attempt's process leaves without a word
    fs::remove_file(format!("{}/checks", s.kh)).unwrap();
    let t = task(&s, "dropped while it waits", "x", &check(&s, 1000, 0), "");
    let it = runner(&s, &t);
    until("it waits", || checks(&s) == 1 && s.runs_of(t.id).unwrap()[0].pending_since.is_some());
    s.set_status(t.id, "cancelled", None).unwrap();
    let began = Instant::now();
    until("the attempt has left", || !s.runs_of(t.id).unwrap()[0].pid.is_some_and(kfk_util::alive));
    assert!(began.elapsed() < Duration::from_secs(20) && checks(&s) == 1, "{:?}", began.elapsed());
    std::thread::sleep(Duration::from_secs(2));
    assert_eq!((done(&s, &t, it).status.as_str(), s.events(Some(t.id), &["late-verdict"], 9).unwrap().len(), s.runs_of(t.id).unwrap()[0].status.as_str()), ("cancelled", 0, "lost"));
    assert!(!Path::new(&format!("{}/red", s.kh)).exists());
}

/// A check that is mended while it waits is run as it is now; and after a wait, the next agent is not told of a failure
/// that an attempt after it moved past.
#[test]
fn a_waiting_check_is_run_as_it_is_now() {
    let _g = env_lock();
    let s = Store::temp();
    std::env::set_var("KFK_CLAUDE", agent(&s));
    quick(&s, "60");
    let t = task(&s, "a wrong PR number", "x", "exit 75", "");
    let it = runner(&s, &t);
    until("it waits", || s.runs_of(t.id).unwrap().first().is_some_and(|r| r.pending_since.is_some()));
    s.set_field(t.id, "check", "true").unwrap();
    assert_eq!(done(&s, &t, it).status, "done");
    // a real failure, then a wait that ran out: reopened, the agent is told of neither
    let t = task(&s, "failed, then waited", "x", &format!("[ -e {0}/second ] || {{ touch {0}/second; echo OLD_FAILURE; exit 1; }}; exit 75", s.kh), "");
    s.set_cfg("check_wait_s", "2").unwrap();
    assert_eq!(done(&s, &t, runner(&s, &t)).status, "blocked");
    s.set_field(t.id, "check", "true").unwrap();
    s.set_status(t.id, "todo", None).unwrap();
    assert_eq!(done(&s, &t, runner(&s, &t)).status, "done");
    let runs = s.runs_of(t.id).unwrap();
    assert_eq!(runs.iter().map(|r| r.check_rc).collect::<Vec<_>>(), [Some(1), Some(75), Some(0)]);
    assert!(!fs::read_to_string(format!("{}/prompt.md", runs[2].dir)).unwrap().contains("OLD_FAILURE"));
}
