mod common;
use common::*;
use kfk_store::{Gate, How};
use std::path::Path;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// run a task in a thread as its runner would
fn runner(s: &Store, t: &Task) -> JoinHandle<()> {
    assert!(s.claim(t.id, me()).unwrap());
    claimed(s, t)
}

/// the same, of a task that is claimed already
fn claimed(s: &Store, t: &Task) -> JoinHandle<()> {
    let (home, id) = (s.kh.clone(), t.id);
    std::thread::spawn(move || run_task(&Store::open(&home).unwrap(), id).unwrap())
}

fn says(s: &Store, t: &Task) -> String {
    s.task(t.id).unwrap().result
}

/// the runner is done within a minute (a test that waited for one that never is would not end)
fn done(s: &Store, t: &Task, runner: JoinHandle<()>) -> Task {
    until("the runner is done", || runner.is_finished());
    runner.join().unwrap();
    s.task(t.id).unwrap()
}

fn statuses(s: &Store, t: &Task) -> Vec<String> {
    s.runs_of(t.id).unwrap().into_iter().map(|r| r.status).collect()
}

const NOT_FINISHED: &str = "waiting: git has not finished making the worktree ";

/// an agent that says it is at work by a file, and goes on when it is let
fn waits(on: &str) -> String {
    format!("echo at work > at-work.txt\ni=0; while [ ! -e {on} ] && [ $i -lt 1200 ]; do sleep 0.1; i=$((i+1)); done\n{DONE}")
}

/// A task is stopped while its runner's git is making its worktree, resumed, and run again at once. The new runner
/// waits for the worktree to be finished, before it asks for a place among the agents, and says what it waits for;
/// then its agent works in a whole worktree.
#[test]
fn a_task_run_again_while_its_worktree_is_being_made_waits_for_it_to_be_whole() {
    let _g = env_lock();
    let s = Store::temp();
    let on = format!("{}/agent-go", s.kh);
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, &format!("cat file.txt > saw.txt\n{}", waits(&on))));
    let (r, making, go) = slow_to_check_out(&s);
    let (_let_go, _let_on) = (LetGo(go.clone()), LetGo(on.clone()));
    let t = task(&s, "stopped while its worktree is made", "x", "grep -q good out.txt", &r);
    let first = runner(&s, &t);
    until("git is in the middle of making the worktree", || Path::new(&making).exists());
    assert!(pause(&s, t.id, How::Stop).unwrap().paused);
    resume(&s, t.id).unwrap();
    let second = runner(&s, &t);
    until("the second runner says what it waits for", || says(&s, &t).starts_with(NOT_FINISHED));
    assert_eq!(statuses(&s, &t), ["paused"], "the stopped attempt, and no new one: no place among the agents is held meanwhile");
    fs::write(&go, "").unwrap();
    done(&s, &t, first);
    // the wait is over and the agent is at work: what the task was waiting for is not left on it
    until("the second runner's agent is at work", || Path::new(&format!("{}/at-work.txt", wt(&s, &t))).exists());
    assert_eq!(says(&s, &t), "");
    fs::write(&on, "").unwrap();
    let x = done(&s, &t, second);
    assert_eq!((x.status.as_str(), statuses(&s, &t)), ("done", vec!["paused".to_string(), "pass".to_string()]));
    assert_eq!(fs::read_to_string(format!("{}/saw.txt", wt(&s, &t))).unwrap(), "whole\n", "the agent found the worktree whole");
    assert!(x.result.starts_with(&format!("branch kfk/{}, check passed", t.slug())), "{}", x.result);
}

/// A worktree that stays unfinished was left half-made by a git that is gone. After `worktree_wait_s` the task is
/// set aside, with what to do; no attempt was begun. With no time given, at the first look.
#[test]
fn a_worktree_that_stays_unfinished_sets_its_task_aside() {
    let _g = env_lock();
    let s = Store::temp();
    let (r, making, go) = slow_to_check_out(&s);
    let _let_go = LetGo(go);
    let t = task(&s, "left half-made", "x", "true", &r);
    let mut git_add = adding(&s, &t, &r);
    until("git is in the middle of making the worktree", || Path::new(&making).exists());
    unsafe { libc::killpg(git_add.id() as i32, libc::SIGKILL) };
    git_add.wait().unwrap();
    s.set_cfg("worktree_wait_s", "3").unwrap();
    let began = Instant::now();
    let x = { let it = runner(&s, &t); done(&s, &t, it) };
    let NotWhole(why) = worktree_unfinished(&s, &t, false).unwrap();
    assert_eq!((x.status.as_str(), x.result, x.attempts, statuses(&s, &t).len()), ("blocked", format!("kfk could not run it: {why}. {}", another(&t)), 0, 0));
    assert!(began.elapsed() >= Duration::from_secs(3) && began.elapsed() < Duration::from_secs(60), "after the time it is given, and not long after: {:?}", began.elapsed());
    s.set_cfg("worktree_wait_s", "0").unwrap();
    let n = task(&s, "not a worktree", "x", "true", &r);
    fs::create_dir_all(wt(&s, &n)).unwrap();
    let x = { let it = runner(&s, &n); done(&s, &n, it) };
    assert!(x.status == "blocked" && x.result.contains("is not a worktree that git has made"), "{}", x.result);
    assert_eq!(s.events(Some(n.id), &["waiting"], 9).unwrap().len() + statuses(&s, &n).len(), 0);
}

/// While a task is paused, the time its unfinished worktree is given does not run: nothing is decided on a task that
/// someone is holding, also where no time at all is given (`worktree_wait_s` 0, which sets a task aside at once).
/// Resumed, with the worktree finished meanwhile, it is run.
#[test]
fn the_time_given_to_an_unfinished_worktree_does_not_run_while_the_task_is_paused() {
    let _g = env_lock();
    let s = Store::temp();
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, DONE));
    s.set_cfg("worktree_wait_s", "0").unwrap();
    let r = repo(&s);
    let t = task(&s, "paused over its worktree", "x", "true", &r);
    let at = workdir(&s, &t).unwrap();
    unfinish(&at);
    assert!(s.claim(t.id, me()).unwrap() && pause(&s, t.id, How::Finish).unwrap().paused);
    let it = claimed(&s, &t);
    until("the runner says what it waits for", || says(&s, &t).starts_with(&format!("waiting: {} is not a whole worktree", wt(&s, &t))));
    std::thread::sleep(Duration::from_secs(4));
    assert_eq!(s.task(t.id).unwrap().status, "running", "past the time it is given, and not set aside");
    finish(&at);
    resume(&s, t.id).unwrap();
    assert_eq!(done(&s, &t, it).status, "done");
}

/// The time an unfinished worktree is given starts again when the task is resumed, and when the worktree turns up
/// unfinished again between two attempts of the same runner: what passed before is not counted against it.
#[test]
fn the_time_given_to_an_unfinished_worktree_starts_again() {
    let _g = env_lock();
    let s = Store::temp();
    s.set_cfg("worktree_wait_s", "8").unwrap();
    let r = repo(&s);
    let t = task(&s, "paused for longer than the time", "x", "true", &r);
    let at = workdir(&s, &t).unwrap();
    unfinish(&at);
    assert!(s.claim(t.id, me()).unwrap() && pause(&s, t.id, How::Finish).unwrap().paused);
    let it = claimed(&s, &t);
    until("the runner says what it waits for", || says(&s, &t).starts_with("waiting: "));
    std::thread::sleep(Duration::from_secs(10));
    resume(&s, t.id).unwrap();
    let resumed = Instant::now();
    std::thread::sleep(Duration::from_secs(3));
    assert_eq!(s.task(t.id).unwrap().status, "running", "longer paused than the time it is given, and resumed: its time has only begun");
    assert!(done(&s, &t, it).status == "blocked" && resumed.elapsed() >= Duration::from_secs(6) && resumed.elapsed() < Duration::from_secs(90), "{:?}", resumed.elapsed());

    // unfinished for five of the eight seconds, and again by the first attempt, whose check fails
    let t = task(&s, "unfinished twice", "x", "[ -e again ] || { touch again; false; }", &r);
    let at = workdir(&s, &t).unwrap();
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, &format!("i=$(git rev-parse --git-dir)/index; [ -e again ] || mv $i $i-away\n{DONE}")));
    unfinish(&at);
    let it = runner(&s, &t);
    until("the runner waits", || says(&s, &t).starts_with("waiting: "));
    std::thread::sleep(Duration::from_secs(5));
    finish(&at);
    until("the first attempt has failed, and the runner waits again", || statuses(&s, &t) == ["fail"] && says(&s, &t).starts_with(&format!("waiting: {} is not a whole worktree", wt(&s, &t))));
    std::thread::sleep(Duration::from_secs(5));
    assert_eq!(s.task(t.id).unwrap().status, "running", "it is given its whole time again");
    finish(&at);
    assert_eq!((done(&s, &t, it).status.as_str(), statuses(&s, &t)), ("done", vec!["fail".to_string(), "pass".to_string()]));
}

/// The wait for a worktree can end while there is no place among the agents: what the task was waiting for is off it
/// before an attempt begins.
#[test]
fn what_a_task_waited_for_is_off_it_when_the_wait_is_over() {
    let _g = env_lock();
    let s = Store::temp();
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, DONE));
    let r = repo(&s);
    let t = task(&s, "no place among the agents", "x", "true", &r);
    let at = workdir(&s, &t).unwrap();
    s.set_cfg("max_agents", "0").unwrap();
    unfinish(&at);
    let it = runner(&s, &t);
    until("the runner says what it waits for", || says(&s, &t).starts_with(&format!("waiting: {} is not a whole worktree", wt(&s, &t))));
    finish(&at);
    until("the note is off", || says(&s, &t).is_empty());
    assert_eq!((statuses(&s, &t).len(), s.task(t.id).unwrap().status.as_str()), (0, "running"));
    s.set_cfg("max_agents", "1").unwrap();
    assert_eq!(done(&s, &t, it).status, "done");
}

/// Nothing is decided over a worktree in which an earlier attempt of the task is still at work, whatever state it is
/// in: the runner waits for that attempt, and says so. The time the worktree is given begins when that one has ended.
#[test]
fn a_task_is_not_set_aside_over_a_worktree_an_agent_is_at_work_in() {
    let _g = env_lock();
    let s = Store::temp();
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, DONE));
    s.set_cfg("worktree_wait_s", "5").unwrap();
    let r = repo(&s);
    let t = task(&s, "reopened while its agent works", "x", "true", &r);
    assert!(s.claim(t.id, me()).unwrap());
    let Gate::Started { run, .. } = s.begin_run(t.id, me(), 1, "sonnet", "medium", &[]).unwrap() else { panic!() };
    let at = place(&s, run).unwrap();
    unfinish(&at);
    s.set_status(t.id, "todo", None).unwrap(); // by hand
    let it = runner(&s, &t);
    until("it says what it waits for", || says(&s, &t).starts_with("waiting: an earlier attempt of this task is still running"));
    std::thread::sleep(Duration::from_secs(8));
    assert_eq!((s.task(t.id).unwrap().status.as_str(), says(&s, &t).contains("an earlier attempt")), ("running", true));
    s.run_end(run, "fail", Some(1), "x").unwrap();
    std::thread::sleep(Duration::from_secs(2));
    assert_eq!(s.task(t.id).unwrap().status, "running");
    finish(&at);
    assert_eq!(done(&s, &t, it).status, "done");
}

/// Before a task is set aside its worktree is looked at once more, now that nobody was seen at work on it: they may
/// have left it whole since. (A git that puts it in order just after it was asked about the repository.)
#[test]
fn a_worktree_is_looked_at_once_more_before_its_task_is_set_aside() {
    let _g = env_lock();
    let s = Store::temp();
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, DONE));
    s.set_cfg("worktree_wait_s", "0").unwrap();
    let r = repo(&s);
    let t = task(&s, "left whole since", "x", "true", &r);
    let at = workdir(&s, &t).unwrap();
    unfinish(&at);
    let index = format!("{}/index", admin(&at));
    git_is(&s, &_g.1, &format!("*show-toplevel*) [ -e '{index}' ] || mv '{index}-away' '{index}';;"));
    let x = { let it = runner(&s, &t); done(&s, &t, it) };
    std::env::set_var("PATH", &_g.1);
    assert_eq!((x.status.as_str(), statuses(&s, &t)), ("done", vec!["pass".to_string()]));
}

/// A worktree that turns out unfinished only when the attempt's place is decided is waited for all the same: the
/// attempt, which never had a process, is ended and not counted.
#[test]
fn a_worktree_found_unfinished_when_an_attempt_is_placed_is_waited_for() {
    let _g = env_lock();
    let s = Store::temp();
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, DONE));
    let r = repo(&s);
    // (a hook that takes the worktree just made apart, and fails: it is there, and not whole, only after the look)
    let hook = format!("{r}/.git/hooks/post-checkout");
    fs::write(&hook, "#!/bin/sh\ni=$(git rev-parse --git-dir)/index; mv $i $i-away; exit 1\n").unwrap();
    fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
    let t = task(&s, "locked as it is made", "x", "true", &r);
    let it = runner(&s, &t);
    until("the runner waits for it", || says(&s, &t).starts_with(&format!("waiting: {} is not a whole worktree", wt(&s, &t))));
    assert_eq!((statuses(&s, &t), s.task(t.id).unwrap().attempts), (vec!["error".to_string()], 0));
    fs::remove_file(&hook).unwrap();
    finish(&wt(&s, &t));
    let x = done(&s, &t, it);
    assert_eq!((x.status.as_str(), x.attempts, statuses(&s, &t)), ("done", 1, vec!["error".to_string(), "pass".to_string()]));
}

/// While a runner waits for a worktree, git may not be there to be asked for a moment: that is no answer, and the
/// wait goes on.
#[test]
fn a_runner_that_waits_goes_on_waiting_when_git_cannot_be_asked() {
    let _g = env_lock();
    let s = Store::temp();
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, DONE));
    let r = repo(&s);
    let t = task(&s, "git is away for a moment", "x", "true", &r);
    let at = workdir(&s, &t).unwrap();
    unfinish(&at);
    let it = runner(&s, &t);
    until("the runner waits", || says(&s, &t).starts_with(&format!("waiting: {} is not a whole worktree", wt(&s, &t))));
    std::env::set_var("PATH", "/nonexistent");
    std::thread::sleep(Duration::from_secs(4));
    let (status, runs) = (s.task(t.id).unwrap().status, statuses(&s, &t));
    std::env::set_var("PATH", &_g.1);
    assert_eq!((status.as_str(), runs.len()), ("running", 0));
    finish(&at);
    assert_eq!(done(&s, &t, it).status, "done");
    // with no wait under way there is nothing to go on: what git cannot be asked is said when the place is decided
    unfinish(&at);
    std::env::set_var("PATH", "/nonexistent");
    let (look, waiting) = (worktree_unfinished(&s, &t, false), worktree_unfinished(&s, &t, true));
    std::env::set_var("PATH", &_g.1);
    assert!(look.is_none() && waiting.is_some_and(|u| u.0.contains(" is not a whole worktree")));
}

/// A runner that waits for a worktree leaves when its task is taken away meanwhile, and has no word on it. Nor does
/// what it was waiting for stay on the task.
#[test]
fn a_runner_that_waits_for_a_worktree_leaves_a_task_that_was_taken_away() {
    let _g = env_lock();
    let s = Store::temp();
    s.set_cfg("worktree_wait_s", "90").unwrap();
    let (r, making, go) = slow_to_check_out(&s);
    let _let_go = LetGo(go);
    let t = task(&s, "dropped while its runner waited", "x", "true", &r);
    let mut git_add = adding(&s, &t, &r);
    until("git is in the middle of making the worktree", || Path::new(&making).exists());
    let it = runner(&s, &t);
    until("the runner says what it waits for", || says(&s, &t).starts_with(NOT_FINISHED));
    s.set_status(t.id, "cancelled", None).unwrap();
    let began = Instant::now();
    let x = done(&s, &t, it);
    assert!(began.elapsed() < Duration::from_secs(60), "it left, well before the time given to the worktree was over");
    assert_eq!((x.status.as_str(), x.result.as_str(), s.events(Some(t.id), &["late-verdict", "blocked"], 9).unwrap().len(), statuses(&s, &t).len()), ("cancelled", "", 0, 0));
    unsafe { libc::killpg(git_add.id() as i32, libc::SIGKILL) };
    git_add.wait().unwrap();
}

/// What a task said had kept it from running is taken off it when an attempt of it begins: here why kfk could not
/// run it, with what to do about a worktree that is no more, on a task that was reopened after that was done.
#[test]
fn what_kept_a_task_from_running_is_not_left_on_it_when_it_runs() {
    let _g = env_lock();
    let s = Store::temp();
    let on = format!("{}/agent-go", s.kh);
    let _let_on = LetGo(on.clone());
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, &waits(&on)));
    s.set_cfg("worktree_wait_s", "0").unwrap();
    let t = task(&s, "set aside over its worktree, then reopened", "x", "true", &repo(&s));
    fs::create_dir_all(wt(&s, &t)).unwrap();
    { let it = runner(&s, &t); done(&s, &t, it) };
    assert!(says(&s, &t).ends_with(&another(&t)), "set aside, with what to do: {}", says(&s, &t));
    // someone does it, and reopens the task
    new_worktree(&s, &t).unwrap();
    s.set_status(t.id, "todo", None).unwrap();
    assert!(says(&s, &t).contains("new-worktree"));
    let t = s.task(t.id).unwrap();
    let it = runner(&s, &t);
    until("the agent is at work", || Path::new(&format!("{}/at-work.txt", worktree_of(&s, &t))).exists());
    assert_eq!(says(&s, &t), "");
    fs::write(&on, "").unwrap();
    assert_eq!(done(&s, &t, it).status, "done");
}

/// The word on a passed task names the task's branch where the attempt worked in the task's worktree, and only
/// there: not because a directory happens to be in the place such a worktree would have.
#[test]
fn the_branch_is_named_only_where_the_attempt_worked_in_the_worktree() {
    let _g = env_lock();
    let s = Store::temp();
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, DONE));
    let t = task(&s, "no repository", "x", "grep -q good out.txt", "");
    fs::create_dir_all(wt(&s, &t)).unwrap();
    let x = { let it = runner(&s, &t); done(&s, &t, it) };
    assert!(x.status == "done" && x.result.starts_with("check passed on attempt 1 ("), "{}", x.result);
}

/// An attempt that never had a process is not counted, whatever was in its way: running the task again and again does
/// not use its attempts up, as if an agent had failed its check.
#[test]
fn an_attempt_that_never_had_a_process_is_not_counted() {
    let _g = env_lock();
    let s = Store::temp();
    let r = repo(&s);
    let t = task(&s, "its repository is away", "x", "true", &r);
    fs::rename(&r, format!("{r}-away")).unwrap();
    for n in 1..5 {
        let x = { let it = runner(&s, &t); done(&s, &t, it) };
        assert_eq!((x.status.as_str(), x.result.as_str(), x.attempts, statuses(&s, &t).len()), ("blocked", format!("kfk could not run it: the task's repository is not there: {r}").as_str(), 0, n));
    }
}

/// the fleet has one account, which has used so much of its week
fn only_account(s: &Store, used: f64) {
    s.set_cfg("capacity_wait_s", "600").unwrap();
    vault(s).put(0, "tok0", "a@b").unwrap();
    s.put_account(0, "a@b", "").unwrap();
    for model in ["sonnet", "opus", "haiku"] {
        s.record_windows(0, &[("seven_day".to_string(), Win { util: Some(used), reset: Some(now() + 900.0), status: None })].into_iter().collect(), model).unwrap();
    }
}

/// A task and its worktree are looked at again after every wait: for a place among the agents, for a resume, for an
/// account. What it is to work in is no longer whole when the wait is over, and the model was changed meanwhile. What
/// someone wrote on it meanwhile stays.
#[test]
fn a_task_and_its_worktree_are_looked_at_again_after_every_wait() {
    let _g = env_lock();
    let s = Store::temp();
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, DONE));
    let r = repo(&s);
    for (what, wait, end) in [
        ("a place", (|s, _| s.set_cfg("max_agents", "0").unwrap()) as fn(&Store, i64), (|s, _| s.set_cfg("max_agents", "1").unwrap()) as fn(&Store, i64)),
        ("a resume", |s, id| assert!(pause(s, id, How::Finish).unwrap().paused), |s, id| { resume(s, id).unwrap(); }),
        ("an account", |s, _| only_account(s, 99.0), |s, _| only_account(s, 1.0)),
    ] {
        let t = task(&s, what, "x", "true", &r);
        let at = workdir(&s, &t).unwrap();
        assert!(s.claim(t.id, me()).unwrap());
        wait(&s, t.id);
        let it = claimed(&s, &t);
        std::thread::sleep(Duration::from_secs(2));
        assert_eq!((statuses(&s, &t).len(), s.task(t.id).unwrap().status.as_str()), (0, "running"), "it waits for {what}");
        unfinish(&at);
        s.set_field(t.id, "model", "opus").unwrap();
        until("the runner waits for the worktree", || says(&s, &t).contains("is not a whole worktree"));
        end(&s, t.id);
        std::thread::sleep(Duration::from_secs(3));
        assert_eq!(statuses(&s, &t).len(), 0, "no attempt was begun in it, after {what}");
        finish(&at);
        assert_eq!(done(&s, &t, it).status, "done");
        assert_eq!(s.runs_of(t.id).unwrap()[0].model, "opus", "{what}");
    }
    // the model alone, and someone's words
    let t = task(&s, "waits with words on it", "x", "true", &r);
    let at = workdir(&s, &t).unwrap();
    s.set_cfg("max_agents", "0").unwrap();
    unfinish(&at);
    let it = runner(&s, &t);
    until("the runner waits for the worktree", || says(&s, &t).contains("is not a whole worktree"));
    s.c.execute("update tasks set result='ask me first' where id=?1", [t.id]).unwrap();
    finish(&at);
    std::thread::sleep(Duration::from_secs(3));
    assert_eq!(says(&s, &t), "ask me first");
    s.set_field(t.id, "model", "haiku").unwrap();
    s.set_cfg("max_agents", "1").unwrap();
    done(&s, &t, it);
    assert_eq!(s.runs_of(t.id).unwrap()[0].model, "haiku");
}

/// The attempt of a runner that died is not waited for over a worktree that is not whole: that it is dead is found out
/// by the runner that waits.
#[test]
fn a_dead_runners_attempt_is_found_out_while_its_worktree_is_waited_for() {
    let _g = env_lock();
    let s = Store::temp();
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, DONE));
    let r = repo(&s);
    let t = task(&s, "its first runner died", "x", "true", &r);
    let at = workdir(&s, &t).unwrap();
    assert!(s.claim(t.id, me()).unwrap());
    let Gate::Started { run, .. } = s.begin_run(t.id, me(), 1, "sonnet", "medium", &[]).unwrap() else { panic!() };
    s.set_status(t.id, "todo", None).unwrap();
    s.c.execute("update runs set runner=99999999 where id=?1", [run]).unwrap();
    unfinish(&at);
    let it = runner(&s, &t);
    until("the dead runner's attempt is ended", || statuses(&s, &t) == ["lost"]);
    finish(&at);
    assert_eq!(done(&s, &t, it).status, "done");
}

/// A task that has no attempts left is not set failed while it is paused (they may have been lowered while it was
/// held), nor by a runner whose task it no longer is.
#[test]
fn a_task_is_not_failed_while_it_is_paused_nor_by_another_runner() {
    let _g = env_lock();
    let s = Store::temp();
    let t = task(&s, "its attempts are lowered", "x", "true", "");
    s.c.execute("update tasks set attempts=2 where id=?1", [t.id]).unwrap();
    assert!(s.claim(t.id, me()).unwrap() && pause(&s, t.id, How::Finish).unwrap().paused);
    s.c.execute("update tasks set attempts=2, max_attempts=1 where id=?1", [t.id]).unwrap();
    let it = claimed(&s, &t);
    std::thread::sleep(Duration::from_secs(3));
    assert_eq!((s.task(t.id).unwrap().status.as_str(), says(&s, &t).as_str()), ("running", "waiting: to be resumed; it has no attempt left"));
    resume(&s, t.id).unwrap();
    let x = done(&s, &t, it);
    assert_eq!((x.status.as_str(), x.result.as_str()), ("failed", "check still failing after 2 attempts"));
    // given to another runner meanwhile
    let t = task(&s, "taken away", "x", "true", "");
    assert!(s.claim(t.id, me()).unwrap() && pause(&s, t.id, How::Finish).unwrap().paused);
    let it = claimed(&s, &t);
    std::thread::sleep(Duration::from_secs(1));
    s.c.execute("update tasks set attempts=1, max_attempts=1, runner=99999999, paused=null where id=?1", [t.id]).unwrap();
    let x = done(&s, &t, it);
    assert_eq!((x.status.as_str(), s.events(Some(t.id), &["late-verdict"], 9).unwrap().len()), ("running", 0));
}

/// A stop while the attempt's place is being decided is the last word on it, also when no place could be found.
#[test]
fn a_stop_while_an_attempt_is_placed_is_the_last_word() {
    let _g = env_lock();
    let s = Store::temp();
    let r = repo(&s);
    // (a git that takes its time over the worktree, and fails)
    let (at_it, go) = (format!("{}/at-it", s.kh), format!("{}/go", s.kh));
    let _let_go = LetGo(go.clone());
    git_is(&s, &_g.1, &format!("*worktree\\ add*) echo x >> '{at_it}'; i=0; while [ ! -e '{go}' ] && [ $i -lt 1200 ]; do sleep 0.1; i=$((i+1)); done; echo 'fatal: no' >&2; exit 1;;"));
    let t = task(&s, "stopped while it is placed", "x", "true", &r);
    let it = runner(&s, &t);
    until("git is at it", || Path::new(&at_it).exists());
    pause(&s, t.id, How::Stop).unwrap();
    fs::write(&go, "").unwrap();
    let x = done(&s, &t, it);
    assert_eq!((x.status.as_str(), x.result.as_str(), statuses(&s, &t), s.events(Some(t.id), &["late-verdict", "blocked"], 9).unwrap().len()), ("todo", "", vec!["paused".to_string()], 0));
    assert_eq!(fs::read_to_string(&at_it).unwrap().lines().count(), 1, "nor is it tried again for an attempt that was stopped");
    // paused to finish over it, it is not set aside before it is resumed
    for f in [&at_it, &go] {
        fs::remove_file(f).unwrap();
    }
    let t = task(&s, "paused while it is placed", "x", "true", &r);
    let it = runner(&s, &t);
    until("git is at it", || Path::new(&at_it).exists());
    pause(&s, t.id, How::Finish).unwrap();
    fs::write(&go, "").unwrap();
    until("the attempt was ended", || statuses(&s, &t) == ["error"]);
    std::thread::sleep(Duration::from_secs(3));
    assert_eq!((s.task(t.id).unwrap().status.as_str(), statuses(&s, &t).len()), ("running", 1));
    std::env::set_var("PATH", &_g.1);
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, DONE));
    resume(&s, t.id).unwrap();
    assert_eq!(done(&s, &t, it).status, "done");
}

/// A worktree that turned out not to be whole when an attempt was placed is waited for also when git cannot be asked
/// for a moment at the next look: the wait is under way.
#[test]
fn a_wait_that_began_at_the_place_goes_on_when_git_cannot_be_asked() {
    let _g = env_lock();
    let s = Store::temp();
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, DONE));
    let r = repo(&s);
    let t = task(&s, "git is away at the next look", "x", "true", &r);
    let at = wt(&s, &t);
    // (a worktree that is not whole once it is made; and from then on a git that cannot be asked for the repository)
    git_is(&s, &_g.1, &format!("*worktree\\ add*) git \"$@\"; mv $(git -C '{at}' rev-parse --git-dir)/index $(git -C '{at}' rev-parse --git-dir)/index-away; exit 0;; *show-toplevel*) [ ! -e '{at}' ] || exit 1;;"));
    let it = runner(&s, &t);
    until("the attempt was ended", || statuses(&s, &t) == ["error"]);
    until("the runner waits", || says(&s, &t).starts_with("waiting: "));
    std::thread::sleep(Duration::from_secs(4));
    assert_eq!((s.task(t.id).unwrap().status.as_str(), statuses(&s, &t).len()), ("running", 1));
    std::env::set_var("PATH", &_g.1);
    finish(&at);
    assert_eq!(done(&s, &t, it).status, "done");
}
