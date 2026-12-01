mod common;
use common::*;
use kfk_store::{Gate, Left};
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// What a test started and must not leave behind, whatever becomes of its assertions: each process with when it
/// started, so that only that very process is ended.
struct Started(Vec<(i64, i64)>);
impl Started {
    fn of(pids: &[i64]) -> Started {
        Started(pids.iter().filter_map(|p| kfk_util::started(*p).map(|at| (*p, at))).collect())
    }
    fn and(&mut self, pid: i64) {
        self.0.extend(kfk_util::started(pid).map(|at| (pid, at)));
    }
}
impl Drop for Started {
    fn drop(&mut self) {
        self.0.iter().filter(|c| kfk_util::started(c.0) == Some(c.1)).for_each(|c| unsafe {
            libc::kill(c.0 as i32, libc::SIGKILL);
        });
    }
}

/// the note for an attempt with this mark, from what carries a mark on this machine now
fn noted(mark: &str) -> Option<String> {
    left_note(kfk_util::carrying(MARK), mark)
}

/// A shell line that starts a process in a session of its own, nobody's child, as a server does that puts itself
/// in the background. It is not a program that comes with the system, so its environment can be read. It writes
/// its process id to `file` and stays for five minutes.
fn detached(file: &str) -> String {
    format!("python3 -c 'import os, time\nif os.fork() == 0:\n    os.setsid(); open(\"{file}\", \"w\").write(str(os.getpid())); time.sleep(300)'; while [ ! -s {file} ]; do sleep 0.05; done")
}

/// A shell line that starts a process in a session of its own that stays a child of the shell, as an agent's tool
/// commands are. With `slow`, it takes a second and a half to end when asked, and says in `file`.done that it
/// ended by itself; with `stubborn`, it ignores the request.
fn own_session(file: &str, how: &str) -> String {
    let on_term = match how {
        "slow" => format!("signal.signal(signal.SIGTERM, lambda *a: (time.sleep(1.5), open(\"{file}.done\", \"w\").write(\"clean\"), os._exit(0))); "),
        "stubborn" => "signal.signal(signal.SIGTERM, signal.SIG_IGN); ".to_string(),
        _ => String::new(),
    };
    format!("python3 -c 'import os, signal, time\nos.setsid(); {on_term}open(\"{file}\", \"w\").write(str(os.getpid())); time.sleep(300)' &\nwhile [ ! -s {file} ]; do sleep 0.05; done")
}

fn pid_in(path: &str) -> i64 {
    fs::read_to_string(path).unwrap().trim().parse().unwrap()
}

fn gone_within(pid: i64, secs: u64) -> bool {
    let end = Instant::now() + Duration::from_secs(secs);
    while kfk_util::started(pid).is_some() && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(50));
    }
    kfk_util::started(pid).is_none()
}

/// a runner that is dead: a process id that no longer answers
fn dead() -> i64 {
    let mut p = Command::new("true").spawn().unwrap();
    p.wait().unwrap();
    p.id() as i64
}

/// A task whose runner died in the middle of an attempt, and what that attempt had at work: an "agent" that ignores
/// the request to stop; below it a tool in a session of its own that ignores it too; and something that has put
/// itself in the background and is nobody's child. Returns the task, the attempt, the agent, the tool's process id
/// and the background one's.
fn orphaned(s: &Store, title: &str) -> (i64, i64, Child, i64, i64) {
    let (t, runner) = (task(s, title, "x", "true", ""), dead());
    assert!(s.claim(t.id, runner).unwrap());
    let Gate::Started { run, .. } = s.begin_run(t.id, runner, 1, "sonnet", "medium", &[]).unwrap() else { panic!() };
    let (tool, far) = (format!("{}/tool-{run}.pid", s.kh), format!("{}/far-{run}.pid", s.kh));
    let script = format!("trap '' TERM\n{}\n{}\necho up; wait", own_session(&tool, "stubborn"), detached(&far));
    let mut agent = Command::new("bash").args(["-c", &script]).env(MARK, s.run(run).unwrap().mark.unwrap()).process_group(0).stdout(Stdio::piped()).spawn().unwrap();
    let mut line = String::new();
    std::io::BufRead::read_line(&mut std::io::BufReader::new(agent.stdout.take().unwrap()), &mut line).unwrap();
    s.run_pid(run, agent.id() as i64).unwrap();
    (t.id, run, agent, pid_in(&tool), pid_in(&far))
}

/// An agent brings something up and leaves it running. The check can use it. When the attempt is over, the
/// attempt says what it left, and stops nothing: kfk cannot tell what was forgotten from what others use.
#[test]
fn what_an_attempt_left_running_is_said_and_not_stopped() {
    let _g = ENV.lock().unwrap();
    let s = Store::temp();
    let v = vault(&s);
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, &format!("{}\necho '{{\"type\":\"result\",\"is_error\":false,\"result\":\"done\",\"usage\":{{}}}}'", detached("left.pid"))));
    // the first task's check passes only while what the agent started is there; the second one's check fails
    let (a, b) = (task(&s, "brings something up", "x", "kill -0 $(cat left.pid)", ""), task(&s, "brings something up, and fails", "x", "false", ""));
    s.c.execute("update tasks set max_attempts=1 where id=?1", [b.id]).unwrap();
    let mut started = Started::of(&[]);
    for t in [&a, &b] {
        assert!(s.claim(t.id, me()).unwrap());
        run_task(&s, &v, t.id).unwrap();
        let r = s.runs_of(t.id).unwrap().pop().unwrap();
        let left = pid_in(&format!("{}/left.pid", r.wd));
        started.and(left);
        // the verdict, then what was left: the program's name and its process id
        let verdict = if t.id == a.id { "check passed; left running: " } else { "check exit 1: kfk task show T-2; left running: " };
        assert!(r.note.starts_with(verdict) && r.note.to_lowercase().contains("python") && r.note.ends_with(&format!(" ({left})")), "{}", r.note);
        assert!(kfk_util::started(left).is_some(), "it is still there");
        assert_eq!(noted(&r.mark.unwrap()), Some(r.note[verdict.len() - "left running: ".len()..].to_string()));
    }
    assert_eq!((s.task(a.id).unwrap().status, s.task(b.id).unwrap().status), ("done".to_string(), "failed".to_string()));
    // an attempt that left nothing says nothing of it; when it cannot be looked for, that is said
    assert_eq!((noted("no such mark"), left_note(None, "any")), (None, Some("what it left running could not be looked for".to_string())));
    let c = task(&s, "leaves nothing", "x", "true", "");
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, "echo '{\"type\":\"result\",\"is_error\":false,\"result\":\"done\",\"usage\":{}}'"));
    assert!(s.claim(c.id, me()).unwrap());
    run_task(&s, &v, c.id).unwrap();
    let r = s.runs_of(c.id).unwrap().pop().unwrap();
    assert_eq!(r.note, "check passed");
    // one from before attempts had marks is not asked about; nor is one that is not there
    s.c.execute("update runs set mark=null where id=?1", [r.id]).unwrap();
    note_left(&s, r.id);
    note_left(&s, 999_999);
    assert_eq!(s.run(r.id).unwrap().note, "check passed");
    std::env::remove_var("KFK_CLAUDE");
}

/// The runner died. Its agent ignores the request to stop, and so does a tool below it, in a session of its own.
/// The agent is the very process that was recorded (same id, same start), so it and what it has started are
/// surely the attempt's: they are asked, and then made to. What has put itself in the background is nobody's
/// child any more; it is known by the attempt's mark alone, and is left.
#[test]
fn a_dead_runners_agent_is_stopped_with_everything_below_it() {
    let s = Store::temp();
    let (t, run, mut agent, tool, far) = orphaned(&s, "its runner dies; its agent and the agent's tool ignore the request");
    let _started = Started::of(&[agent.id() as i64, tool, far]);
    assert!(kfk_util::below(agent.id() as i64).iter().any(|c| c.0 == tool) && !kfk_util::below(agent.id() as i64).iter().any(|c| c.0 == far));
    let began = Instant::now();
    assert_eq!(recover_within(&s, 1).unwrap(), 1);
    assert!(began.elapsed() >= Duration::from_secs(1), "they were given the time to go");
    assert!(!agent.wait().unwrap().success() && gone_within(tool, 5), "made to stop: the agent, and the tool below it");
    assert_eq!((s.task(t).unwrap().status, s.run(run).unwrap().status), ("todo".to_string(), "lost".to_string()));
    let said = noted(&s.run(run).unwrap().mark.unwrap()).unwrap_or_default();
    assert!(kfk_util::started(far).is_some() && said.ends_with(&format!(" ({far})")), "what is known by the mark alone is left, and can be said: {said}");
}

/// A task is reopened by hand while its agent works, and run again. One attempt at a time in a worktree: the new
/// runner waits for the old attempt. Here the old attempt's runner is dead, which the new runner finds out; the
/// old agent and what is below it are stopped before the new agent starts.
#[test]
fn a_task_run_again_while_an_attempt_is_at_work_waits_for_that_attempt_to_be_over() {
    let _g = ENV.lock().unwrap();
    let s = Store::temp();
    let v = vault(&s);
    let (t, old, mut agent, tool, far) = orphaned(&s, "reopened while its agent works");
    let _started = Started::of(&[agent.id() as i64, tool, far]);
    s.set_status(t, "todo", None).unwrap();
    assert!(s.claim(t, me()).unwrap());
    // The new agent says whether the old agent's tool was still there when it started. (The old agent itself is
    // this test's child and stays on the books until the test collects it; its tool is nobody's by then.)
    let seen = format!("{}/seen.txt", s.kh);
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, &format!("kill -0 {tool} 2>/dev/null && echo beside > {seen} || echo alone > {seen}\necho '{{\"type\":\"result\",\"is_error\":false,\"result\":\"done\",\"usage\":{{}}}}'")));
    run_task(&s, &v, t).unwrap();
    assert_eq!(fs::read_to_string(&seen).unwrap().trim(), "alone");
    assert!(!agent.wait().unwrap().success());
    let runs = s.runs_of(t).unwrap();
    assert_eq!((s.task(t).unwrap().status.as_str(), runs.len(), s.run(old).unwrap().status.as_str(), runs[1].status.as_str()), ("done", 2, "lost", "pass"));
    std::env::remove_var("KFK_CLAUDE");
}

/// While a runner waits for another attempt of its task to be over, the task says what it waits for.
#[test]
fn a_runner_that_waits_for_another_attempt_says_so() {
    let _g = ENV.lock().unwrap();
    let s = Store::temp();
    let t = task(&s, "another attempt is at work", "x", "true", "");
    // an attempt at work under a runner that lives (this process), and the task put back by hand meanwhile
    assert!(s.claim(t.id, me()).unwrap());
    let Gate::Started { run: old, .. } = s.begin_run(t.id, me(), 1, "sonnet", "medium", &[]).unwrap() else { panic!() };
    s.set_status(t.id, "todo", None).unwrap();
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, "echo '{\"type\":\"result\",\"is_error\":false,\"result\":\"done\",\"usage\":{}}'"));
    assert!(s.claim(t.id, me()).unwrap());
    let (store, id) = (Store::open(&s.kh).unwrap(), t.id);
    let second = std::thread::spawn(move || run_task(&store, &vault(&store), id).unwrap());
    let end = Instant::now() + Duration::from_secs(60);
    while !s.task(t.id).unwrap().result.starts_with("waiting: an earlier attempt") && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(100));
    }
    let x = s.task(t.id).unwrap();
    assert!(x.result.contains("an earlier attempt of this task is still running") && x.result.contains("kfk task pause --stop") && s.runs_of(t.id).unwrap().len() == 1, "{}", x.result);
    // the earlier attempt ends; the one that waited begins
    s.run_end(old, "fail", Some(1), "check exit 1").unwrap();
    second.join().unwrap();
    assert_eq!((s.task(t.id).unwrap().status.as_str(), s.runs_of(t.id).unwrap().len()), ("done", 2));
    std::env::remove_var("KFK_CLAUDE");
}

/// A child is stopped with what it started in sessions of their own, the way an agent's tools run. All of them
/// get the same time to go: one that needs a moment to end cleanly gets it, one that will not go is made to.
#[test]
fn a_child_is_stopped_with_what_it_started_and_each_gets_its_time() {
    let s = Store::temp();
    let file = |name: &str| format!("{}/{name}", s.kh);
    let script = format!("{}\n{}\necho up; wait", own_session(&file("slow.pid"), "slow"), own_session(&file("stubborn.pid"), "stubborn"));
    let mut child = Command::new("bash").args(["-c", &script]).process_group(0).stdout(Stdio::piped()).spawn().unwrap();
    let mut line = String::new();
    std::io::BufRead::read_line(&mut std::io::BufReader::new(child.stdout.take().unwrap()), &mut line).unwrap();
    let (slow, stubborn) = (pid_in(&file("slow.pid")), pid_in(&file("stubborn.pid")));
    let _started = Started::of(&[child.id() as i64, slow, stubborn]);
    let began = Instant::now();
    kill_group(&mut child, 4); // the child itself goes at once
    assert!(began.elapsed() >= Duration::from_secs(3), "the others were given the time, though the child had gone");
    assert_eq!(fs::read_to_string(file("slow.pid.done")).unwrap_or_default(), "clean", "the one that needed a moment ended by itself");
    assert!(gone_within(slow, 2) && gone_within(stubborn, 5), "and the one that would not go was made to");
}

/// A process id on record that is another process's by now names nothing of the attempt's: neither that process
/// nor its group is asked. The same id with its own start is that very process, and is stopped.
#[test]
fn a_process_id_that_went_to_another_process_is_left_alone() {
    let mut other = Command::new("sleep").arg("300").process_group(0).spawn().unwrap();
    let pid = other.id() as i64;
    let _started = Started::of(&[pid]);
    let born = kfk_util::started(pid).unwrap();
    let left = |start, runner| Left { run: 0, pid, start, runner, runner_start: None };
    // (the runner that vouches is alive: without the start on record, the process would be made to stop)
    assert!(stop_groups(&[left(Some(born - 5_000_000), Some(me()))], 1).is_empty() && other.try_wait().unwrap().is_none(), "not asked, not made to");
    // Ids that no process of an attempt can have are not signalled. (Of these, only 0 would show here if it were:
    // it names the caller's own group. The others are refused by the system or by the filter, whichever comes first.)
    let never = |pid: i64| Left { run: 0, pid, start: None, runner: Some(me()), runner_start: None };
    assert!(stop_groups(&[never(1), never(0), never(-9), never(me()), never(i64::MAX)], 1).is_empty());
    assert!(stop_groups(&[left(Some(born), None)], 5).is_empty());
    assert!(!other.wait().unwrap().success());
}

/// An agent that cannot be put on record does not stay: nothing would name it for a pause or a recovery to find.
#[test]
fn an_agent_that_cannot_be_put_on_record_is_stopped() {
    let _g = ENV.lock().unwrap();
    let s = Store::temp();
    let agent = fake(&s.kh, "sleep 300");
    std::env::set_var("KFK_CLAUDE", &agent);
    let t = task(&s, "its agent cannot be recorded", "x", "true", "");
    assert!(s.claim(t.id, me()).unwrap());
    let Gate::Started { run, slot } = s.begin_run(t.id, me(), 1, "sonnet", "medium", &[]).unwrap() else { panic!() };
    s.c.execute_batch("create trigger no_pid before update of pid on runs begin select raise(abort, 'not today'); end;").unwrap();
    assert!(attempt(&s, &vault(&s), &s.task(t.id).unwrap(), run, slot, "sonnet", "medium").is_err());
    // nothing runs that agent's script any more (its path is its own: no other process has it on its command line)
    let listing = kfk_util::listed("/bin/ps", &["-axww", "-o", "pid=", "-o", "command="], 20).expect("ps");
    let running: Vec<&str> = listing.lines().filter(|l| l.contains(agent.as_str())).collect();
    assert!(running.is_empty(), "{running:?}");
    std::env::remove_var("KFK_CLAUDE");
}

/// A recovery puts a task back before it has stopped what the dead runner's attempt had at work, and the stopping
/// takes its time. Nothing begins on the task in between: its lost attempt is on record as running until then.
#[test]
fn nothing_begins_on_a_task_while_its_lost_attempt_is_being_stopped() {
    let s = Store::temp();
    let (t, old, mut agent, tool, far) = orphaned(&s, "its runner died, and the stopping takes a while");
    let _started = Started::of(&[agent.id() as i64, tool, far]);
    let home = s.kh.clone();
    let recovery = std::thread::spawn(move || recover_within(&Store::open(&home).unwrap(), 8).unwrap());
    let end = Instant::now() + Duration::from_secs(60);
    while s.task(t).unwrap().status != "todo" && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(20));
    }
    // the task is back in the queue and someone takes it at once: the agent ignores the request, so it is still there
    assert!(s.claim(t, me()).unwrap() && kfk_util::started(agent.id() as i64).is_some());
    assert_eq!((s.begin_run(t, me(), 1, "sonnet", "medium", &[]).unwrap(), s.run(old).unwrap().status), (Gate::Busy, "running".to_string()));
    assert_eq!(recovery.join().unwrap(), 1);
    assert!(!agent.wait().unwrap().success() && gone_within(tool, 5) && s.run(old).unwrap().status == "lost");
    assert!(matches!(s.begin_run(t, me(), 1, "sonnet", "medium", &[]).unwrap(), Gate::Started { .. }));
}

/// A recovery that the store fails part-way still stops what it had named, and says that it failed.
#[test]
fn a_recovery_that_fails_part_way_still_stops_what_it_named() {
    let s = Store::temp();
    // (the one that cannot be put back is the first the recovery comes to)
    let b = task(&s, "cannot be put back", "x", "true", "");
    assert!(s.claim(b.id, dead()).unwrap());
    let (a, ra, mut agent, tool, far) = orphaned(&s, "is put back, and its agent is stopped");
    let _started = Started::of(&[agent.id() as i64, tool, far]);
    s.c.execute_batch(&format!("create trigger stays before update of status on tasks when new.id={} and new.status='todo' begin select raise(abort, 'not today'); end;", b.id)).unwrap();
    assert!(recover_within(&s, 1).is_err());
    assert!(!agent.wait().unwrap().success() && gone_within(tool, 5), "the agent of the task that was put back is stopped all the same");
    assert_eq!((s.task(a).unwrap().status, s.run(ra).unwrap().status, s.task(b.id).unwrap().status), ("todo".to_string(), "lost".to_string(), "running".to_string()));
}

/// A process that is asked to stop may start something yet: a shell runs its handler. What it starts then is found
/// too. It is not asked to stop, so that a handler can clear up: one that needs a second gets it. What is still
/// there when the grace is over is made to stop with the rest.
#[test]
fn what_is_started_while_it_is_being_stopped_gets_the_grace_and_then_ends_too() {
    let s = Store::temp();
    for by_recovery in [false, true] {
        let (late, cleared) = (format!("{}/late-{by_recovery}.pid", s.kh), format!("{}/cleared-{by_recovery}", s.kh));
        // On the request to stop it clears up, which takes a second, and starts a tool in a session of its own that
        // stays. Then it goes on as if nothing had been asked.
        let clear = format!("python3 -c 'import time; time.sleep(1); open(\\\"{cleared}\\\", \\\"w\\\").write(\\\"cleared\\\")'");
        let tool = format!("python3 -c 'import os, time; os.setsid(); open(\\\"{late}\\\", \\\"w\\\").write(str(os.getpid())); time.sleep(300)' & ");
        let script = format!("trap \"{tool}{clear}\" TERM\necho up\nwhile :; do sleep 0.2; done");
        let mut child = Command::new("bash").args(["-c", &script]).process_group(0).stdout(Stdio::piped()).spawn().unwrap();
        let mut line = String::new();
        std::io::BufRead::read_line(&mut std::io::BufReader::new(child.stdout.take().unwrap()), &mut line).unwrap();
        let pid = child.id() as i64;
        let mut started = Started::of(&[pid]);
        if by_recovery {
            assert!(stop_groups(&[Left { run: 0, pid, start: kfk_util::started(pid), runner: None, runner_start: None }], 6).is_empty());
            child.wait().unwrap();
        } else {
            kill_group(&mut child, 6);
        }
        assert_eq!(fs::read_to_string(&cleared).unwrap_or_default(), "cleared", "its clearing up was left to finish (by a recovery: {by_recovery})");
        let tool = pid_in(&late);
        started.and(tool);
        assert!(gone_within(tool, 5), "started after the request, and stopped with the rest (by a recovery: {by_recovery})");
    }
}

/// A runner that waits for a free place finds out when the place is held by the attempt of a dead runner that
/// nobody has ended: nothing else would, where no keeper runs and the attempt's own task is not run again.
#[test]
fn a_runner_that_waits_for_a_place_ends_what_a_dead_runner_left() {
    let _g = ENV.lock().unwrap();
    let s = Store::temp();
    s.set_cfg("max_agents", "1").unwrap();
    let (a, runner) = (task(&s, "its runner died, and it was dropped", "x", "true", ""), dead());
    assert!(s.claim(a.id, runner).unwrap());
    let Gate::Started { run: old, .. } = s.begin_run(a.id, runner, 1, "sonnet", "medium", &[]).unwrap() else { panic!() };
    s.set_status(a.id, "cancelled", None).unwrap();
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, "echo '{\"type\":\"result\",\"is_error\":false,\"result\":\"done\",\"usage\":{}}'"));
    let b = task(&s, "waits for the place", "x", "true", "");
    assert!(s.claim(b.id, me()).unwrap());
    run_task(&s, &vault(&s), b.id).unwrap();
    assert_eq!((s.task(b.id).unwrap().status, s.run(old).unwrap().status), ("done".to_string(), "lost".to_string()));
    std::env::remove_var("KFK_CLAUDE");
}

/// What an attempt left running cannot be noted (the store refuses the note): the verdict stands, and the task goes
/// on to its next attempt as after any failed check.
#[test]
fn a_note_that_cannot_be_written_does_not_change_the_verdict() {
    let _g = ENV.lock().unwrap();
    let s = Store::temp();
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, &format!("{}\necho '{{\"type\":\"result\",\"is_error\":false,\"result\":\"done\",\"usage\":{{}}}}'", detached("left.pid"))));
    let t = task(&s, "leaves something, fails, and cannot be noted", "x", "false", "");
    s.c.execute("update tasks set max_attempts=2 where id=?1", [t.id]).unwrap();
    s.c.execute_batch("create trigger no_note before update of note on runs when new.note like '%left running%' begin select raise(abort, 'not today'); end;").unwrap();
    assert!(s.claim(t.id, me()).unwrap());
    run_task(&s, &vault(&s), t.id).unwrap();
    let runs = s.runs_of(t.id).unwrap();
    // (each of the two attempts left one: they are found by the attempts' marks)
    let marks: Vec<String> = runs.iter().filter_map(|r| r.mark.clone()).collect();
    let left: Vec<i64> = kfk_util::carrying(MARK).unwrap_or_default().iter().filter(|c| marks.contains(&c.value)).map(|c| c.pid).collect();
    let _started = Started::of(&left);
    assert_eq!((s.task(t.id).unwrap().status.as_str(), runs.len(), runs[0].note.as_str(), left.len()), ("failed", 2, "check exit 1: kfk task show T-1", 2));
    std::env::remove_var("KFK_CLAUDE");
}
