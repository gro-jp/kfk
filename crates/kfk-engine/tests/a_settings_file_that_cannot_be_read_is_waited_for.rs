mod common;
use common::*;
use kfk_store::How;
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;

fn settings(s: &Store) -> String {
    format!("{}/settings.json", s.kh)
}

/// what a task says whose runner waits for a settings file that names a key kfk does not have
fn waits_for_the_file(s: &Store) -> String {
    format!("waiting: {}/settings.json: unknown setting \"nope\" (kfk config lists them). Put it right, or move it away to start from the defaults", s.kh)
}

/// Claims the task for this process, breaks the settings file and starts the task's runner in a thread, which meets
/// the broken file before it would begin an attempt. The runner's store is opened before the file is broken: a store
/// does not open while it is (one that is open goes on with the settings as it last read them).
fn runner_on_a_broken_file(s: &Store, t: &Task) -> JoinHandle<()> {
    assert!(s.claim(t.id, me()).unwrap());
    let (store, id) = (Store::open(&s.kh).unwrap(), t.id);
    fs::write(settings(s), "{\"nope\": 1}\n").unwrap();
    std::thread::spawn(move || run_task(&store, id).unwrap())
}

fn done(runner: JoinHandle<()>) {
    until("the runner is done", || runner.is_finished());
    runner.join().unwrap();
}

/// While the settings file cannot be read, a runner begins no attempt (the kfk that would be its process stops on the
/// file): it waits, and the task says what it waits for. Put right, the runner goes on by itself.
#[test]
fn a_runner_waits_while_the_settings_file_cannot_be_read_and_goes_on_by_itself_when_it_is_right() {
    let _g = env_lock();
    let s = Store::temp();
    let t = task(&s, "its settings file is broken before its first attempt", "x", "grep -q good out.txt", "");
    // the agent writes down what the task says while it is at work
    let seen = format!("{}/seen.txt", s.kh);
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, &format!("sqlite3 -cmd '.timeout 60000' '{}/kfk.db' \"select 'said: ' || result from tasks where id={}\" > '{seen}'\n{DONE}", s.kh, t.id)));
    let it = runner_on_a_broken_file(&s, &t);
    until("the task says what it waits for", || s.task(t.id).unwrap().result.starts_with("waiting: "));
    let x = s.task(t.id).unwrap();
    assert_eq!((x.status.as_str(), x.attempts, x.result, s.runs_of(t.id).unwrap().len()), ("running", 0, waits_for_the_file(&s), 0));
    fs::write(settings(&s), "{}\n").unwrap();
    done(it);
    let (x, runs) = (s.task(t.id).unwrap(), s.runs_of(t.id).unwrap());
    assert_eq!((x.status.as_str(), x.attempts, runs.len(), runs[0].status.as_str()), ("done", 1, 1, "pass"));
    // (What the owner sees. Neither of the two shows that the runner takes its wait off: an attempt takes it off as it
    // begins, and a pass writes its own result. The next test, where no attempt begins when the file is right, does.)
    assert!(!x.result.contains("waiting"), "{}", x.result);
    assert_eq!(fs::read_to_string(&seen).unwrap(), "said: \n", "its agent found nothing of the wait on the task");
}

/// The file breaks after the runner has looked at it and before the attempt's own process opens its store (while the
/// attempt is given its place, which on a first attempt is a whole `git worktree add`): that kfk stops on the file
/// before it is the attempt. When the file still cannot be read as the runner looks at what became of the attempt,
/// the task is not set aside over it: the attempt is not counted, the runner waits as it does before an attempt, and
/// goes on by itself when the file is right, at the same try and on the same rung.
#[test]
fn an_attempt_whose_kfk_stops_on_a_file_that_broke_after_its_runner_looked_is_waited_for_while_the_file_is_still_broken() {
    let _g = env_lock();
    let s = Store::temp();
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, DONE));
    // The attempt's process breaks the file the first time it is started, says what kfk says then, and ends; started
    // again, it is the attempt as ever. (Named after `fake`, which names the usual one again.)
    let said = format!("{}/settings.json: unknown setting \"nope\" (kfk config lists them). Put it right, or move it away to start from the defaults", s.kh);
    let once = format!("[ -e \"$KFK_ATTEMPT_HOME/broke\" ] && exec \"$@\"; touch \"$KFK_ATTEMPT_HOME/broke\"; echo '{{\"nope\": 1}}' > \"$KFK_ATTEMPT_HOME/settings.json\"; echo 'kfk: {said}' >&2; exit 1");
    let me_again = std::env::var("KFK_ATTEMPT_CMD").unwrap();
    std::env::set_var("KFK_ATTEMPT_CMD", ["sh", "-c", &once, "sh", &me_again].join("\x1f"));
    let t = task(&s, "its settings file breaks as its first attempt starts", "x", "grep -q good out.txt", "");
    assert!(s.claim(t.id, me()).unwrap());
    let (store, id) = (Store::open(&s.kh).unwrap(), t.id);
    let it = std::thread::spawn(move || run_task(&store, id).unwrap());
    // (or the runner is over: one that set the task aside is, and that is what this shows then)
    until("the task says what it waits for", || it.is_finished() || s.task(t.id).unwrap().result.starts_with("waiting: "));
    let (x, lost) = (s.task(t.id).unwrap(), s.runs_of(t.id).unwrap());
    assert_eq!((x.status.as_str(), x.attempts, x.result, it.is_finished()), ("running", 0, waits_for_the_file(&s), false));
    assert_eq!((lost.len(), lost[0].status.as_str(), lost[0].pid), (1, "error", None), "the attempt ended as one that never began");
    assert!(lost[0].note.starts_with(&format!("its process ended before it started an agent, and said: {said} (all it said is in ")), "{}", lost[0].note);
    fs::write(settings(&s), "{}\n").unwrap();
    done(it);
    let (x, runs) = (s.task(t.id).unwrap(), s.runs_of(t.id).unwrap());
    assert_eq!((x.status.as_str(), x.attempts, runs.len(), runs[1].status.as_str()), ("done", 1, 2, "pass"));
    // (the ladder is the default one, whose first rung is not its second)
    let rung = |r: &kfk_store::Run| (r.attempt, r.model.clone(), r.effort.clone());
    assert_eq!((rung(&runs[0]), rung(&runs[1])), ((1, "sonnet".into(), "medium".into()), (1, "sonnet".into(), "medium".into())), "the try and the rung that could not begin");
    assert!(s.events(Some(t.id), &["blocked"], 9).unwrap().is_empty(), "it was never set aside");
}

/// What the runner waited for is taken off the task as soon as the file is right, also where no attempt begins then:
/// here the task was paused while its runner waited. Resumed, it is run.
#[test]
fn what_a_runner_waited_for_is_taken_off_its_task_when_the_file_is_right_also_while_the_task_is_paused() {
    let _g = env_lock();
    let s = Store::temp();
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, DONE));
    let t = task(&s, "paused while its runner waits for the settings file", "x", "grep -q good out.txt", "");
    let it = runner_on_a_broken_file(&s, &t);
    until("the task says what it waits for", || s.task(t.id).unwrap().result == waits_for_the_file(&s));
    assert!(pause(&s, t.id, How::Finish).unwrap().paused);
    fs::write(settings(&s), "{}\n").unwrap();
    until("what it waited for is taken off the task", || s.task(t.id).unwrap().result.is_empty());
    assert_eq!((s.task(t.id).unwrap().status.as_str(), s.runs_of(t.id).unwrap().len()), ("running", 0), "it is held: no attempt has begun");
    resume(&s, t.id).unwrap();
    done(it);
    let x = s.task(t.id).unwrap();
    assert_eq!((x.status.as_str(), x.attempts), ("done", 1));
}

/// A runner that waits for the settings file leaves when its task is taken away meanwhile, and has no word on it. Nor
/// does what it was waiting for stay on the task.
#[test]
fn a_runner_that_waits_for_the_settings_file_leaves_a_task_that_was_taken_away() {
    let _g = env_lock();
    let s = Store::temp();
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, DONE));
    let t = task(&s, "dropped while its runner waits for the settings file", "x", "true", "");
    let it = runner_on_a_broken_file(&s, &t);
    until("the task says what it waits for", || s.task(t.id).unwrap().result == waits_for_the_file(&s));
    s.set_status(t.id, "cancelled", None).unwrap();
    // (the file stays broken until the runner has left: it is that wait the runner leaves from)
    done(it);
    let x = s.task(t.id).unwrap();
    assert_eq!((x.status.as_str(), x.result.as_str(), s.runs_of(t.id).unwrap().len(), s.events(Some(t.id), &["late-verdict", "blocked"], 9).unwrap().len()), ("cancelled", "", 0, 0));
}

/// exec starts no runner while the settings file cannot be read: it would stop on the file at once, be taken for dead
/// and, after three such deaths, its task set aside. The task waits as it is, todo and nobody's, with no death
/// counted; once the file is right it is started, and run to done.
#[test]
fn exec_starts_no_runner_while_the_settings_file_cannot_be_read() {
    let s = Store::temp();
    let m = task(&s, "milestone", "x", "true", "");
    let kid = s.add_task(&Task { title: "waits for the settings file".into(), parent: Some(m.id), spec: "s".into(), dod: "d".into(), chk: "true".into(), class: "impl".into(), ..Default::default() }).unwrap();
    // (the loop's store is opened before the file is broken, as the runner's is above)
    let (store, kh, root) = (Store::open(&s.kh).unwrap(), s.kh.clone(), m.id);
    let starts = Arc::new(AtomicUsize::new(0));
    let counted = starts.clone();
    // (the quiet rounds the loop is told of: in those it looks whether another kfk is installed, and goes on as it)
    let quiet = Arc::new(AtomicUsize::new(0));
    let told = quiet.clone();
    fs::write(settings(&s), "{\"nope\": 1}\n").unwrap();
    let it = std::thread::spawn(move || {
        let mut round = |is_quiet: bool| {
            if is_quiet {
                told.fetch_add(1, SeqCst);
            }
        };
        exec_stream(&store, root, 0, &mut round, &mut |id| {
            counted.fetch_add(1, SeqCst);
            stand_in(&kh, id, "done")
        })
        .unwrap()
    });
    // The loop has come to where it starts runners when it has met the broken file: it reads max_agents just before,
    // and says once, in the event log, that it goes on with the settings as it last read them. It would have started
    // the runner right after; it is given a moment more to show that it does not.
    until("the loop has met the broken file", || !s.events(None, &["settings"], 9).unwrap().is_empty());
    std::thread::sleep(Duration::from_millis(500));
    let x = s.task(kid).unwrap();
    assert_eq!((starts.load(SeqCst), x.status.as_str(), x.deaths, x.runner, it.is_finished()), (0, "todo", 0, None, false));
    // It is told of its rounds while it waits, and they are quiet ones, since nothing of its own is at work: so a
    // loop that cannot read a file which names a key of a later kfk goes on as that kfk once it is installed. One
    // that waited for the file before it was told of a round would stand still for good.
    until("the loop is told of quiet rounds while it cannot read the file", || quiet.load(SeqCst) >= 2);
    assert_eq!((starts.load(SeqCst), it.is_finished()), (0, false));
    fs::write(settings(&s), "{}\n").unwrap();
    until("the loop is done", || it.is_finished());
    it.join().unwrap();
    assert_eq!((starts.load(SeqCst), s.task(kid).unwrap().status.as_str()), (1, "done"));
}
