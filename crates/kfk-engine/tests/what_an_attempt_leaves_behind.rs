mod common;
use common::*;
use kfk_store::{Gate, Left};
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// A shell line that starts a process in a session of its own, nobody's child, as an agent's tools do and as a
/// server does that puts itself in the background; it writes its process id to `file` and stays for five minutes.
/// With `stubborn`, it ignores the request to stop.
fn detached(file: &str, stubborn: bool) -> String {
    let ignore = if stubborn { "signal.signal(signal.SIGTERM, signal.SIG_IGN); " } else { "" };
    format!(r#"python3 -c 'import os, signal, time
if os.fork() == 0:
    os.setsid(); {ignore}open("{file}", "w").write(str(os.getpid())); time.sleep(300)'; while [ ! -s {file} ]; do sleep 0.05; done"#)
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
/// the request to stop, and something the agent started in a session of its own. Both carry the attempt's mark.
fn orphaned(s: &Store, title: &str) -> (i64, i64, Child, i64) {
    let (t, runner) = (task(s, title, "x", "true", ""), dead());
    assert!(s.claim(t.id, runner).unwrap());
    let Gate::Started { run, .. } = s.begin_run(t.id, runner, 1, "sonnet", "medium", &[]).unwrap() else { panic!() };
    let file = format!("{}/far-{run}.pid", s.kh);
    let script = format!("trap '' TERM; {}; echo up; sleep 300 & wait", detached(&file, true));
    let mut agent = Command::new("bash").args(["-c", &script]).env(MARK, s.run(run).unwrap().mark.unwrap()).process_group(0).stdout(Stdio::piped()).spawn().unwrap();
    let mut line = String::new();
    std::io::BufRead::read_line(&mut std::io::BufReader::new(agent.stdout.take().unwrap()), &mut line).unwrap();
    s.run_pid(run, agent.id() as i64).unwrap();
    (t.id, run, agent, pid_in(&file))
}

/// An agent brings something up and leaves it running: the check can use it, and when the attempt is over it is
/// stopped, the part that goes when asked and the part that has to be made to, though neither is in the agent's
/// process group or its child any more.
#[test]
fn what_an_attempt_started_ends_with_it_after_its_check() {
    let _g = ENV.lock().unwrap();
    let s = Store::temp();
    let v = vault(&s);
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, &format!("{}\n{}\necho '{{\"type\":\"result\",\"is_error\":false,\"result\":\"done\",\"usage\":{{}}}}'", detached("polite.pid", false), detached("stubborn.pid", true))));
    // the check passes only when both are still there while it runs
    let t = task(&s, "brings things up", "x", "kill -0 $(cat polite.pid) && kill -0 $(cat stubborn.pid)", "");
    assert!(s.claim(t.id, me()).unwrap());
    run_task(&s, &v, t.id).unwrap();
    let (x, r) = (s.task(t.id).unwrap(), s.runs_of(t.id).unwrap().pop().unwrap());
    assert_eq!((x.status.as_str(), r.status.as_str(), r.note.as_str()), ("done", "pass", "stopped what it left running; check passed"), "{}", x.result);
    let wd = r.wd.clone();
    assert!(kfk_util::started(pid_in(&format!("{wd}/polite.pid"))).is_none() && kfk_util::started(pid_in(&format!("{wd}/stubborn.pid"))).is_none(), "both are gone");
    assert!(carriers(&[r.mark.unwrap()]).is_empty());
    std::env::remove_var("KFK_CLAUDE");
}

/// The runner died. Its agent ignores the request to stop, and so does what the agent started in a session of
/// its own. Both carry the attempt's mark, which is proof enough: they are asked, and then made to.
#[test]
fn what_a_dead_runners_attempt_had_at_work_is_stopped_wherever_it_is() {
    let s = Store::temp();
    let (t, run, mut agent, far) = orphaned(&s, "its runner dies; its agent and what that started ignore the request");
    let r = s.run(run).unwrap();
    let left = [Left { mark: r.mark.clone(), pid: agent.id() as i64, start: r.pid_start, runner: None }];
    // what is surely the attempt's: what carries its mark (found though it is nobody's child), the agent itself,
    // and what the agent has started (found though the system shows nobody the environment of its own programs)
    let all: Vec<i64> = surely(&left).iter().map(|c| c.0).collect();
    assert!(all.len() >= 3 && all.contains(&far) && all.contains(&(agent.id() as i64)), "{all:?}");
    assert_eq!(recover_within(&s, 1).unwrap(), 1);
    assert!(!agent.wait().unwrap().success() && gone_within(far, 5) && all.iter().all(|p| gone_within(*p, 5)) && surely(&left).is_empty(), "made to stop, all of it");
    assert_eq!((s.task(t).unwrap().status, s.run(run).unwrap().status), ("todo".to_string(), "lost".to_string()));
    assert!(left_behind(&carriers, &s, t).unwrap().is_empty(), "the worktree is free");
}

/// A task is reopened by hand while its agent works, and run again. One attempt at a time in a worktree: the new
/// runner waits for the old attempt; here the old attempt's runner is dead, which the new runner finds out, and
/// what that attempt had at work is stopped before the new agent starts.
#[test]
fn a_task_run_again_while_an_attempt_is_at_work_waits_for_that_attempt_to_be_over() {
    let _g = ENV.lock().unwrap();
    let s = Store::temp();
    let v = vault(&s);
    let (t, old, mut agent, far) = orphaned(&s, "reopened while its agent works");
    s.set_status(t, "todo", None).unwrap();
    assert!(s.claim(t, me()).unwrap());
    // the new agent says whether anything of the old attempt was still there when it started
    let seen = format!("{}/seen.txt", s.kh);
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, &format!("kill -0 {far} 2>/dev/null && echo beside > {seen} || echo alone > {seen}\necho '{{\"type\":\"result\",\"is_error\":false,\"result\":\"done\",\"usage\":{{}}}}'")));
    run_task(&s, &v, t).unwrap();
    assert_eq!(fs::read_to_string(&seen).unwrap().trim(), "alone");
    assert!(!agent.wait().unwrap().success());
    let runs = s.runs_of(t).unwrap();
    assert_eq!((s.task(t).unwrap().status.as_str(), runs.len(), s.run(old).unwrap().status.as_str(), runs[1].status.as_str()), ("done", 2, "lost", "pass"));
    std::env::remove_var("KFK_CLAUDE");
}

/// What an earlier attempt left running and what cannot be stopped: nothing is started beside it. The task is set
/// aside with the process named.
#[test]
fn nothing_is_started_beside_what_could_not_be_stopped() {
    let s = Store::temp();
    let t = task(&s, "something of an earlier attempt stays", "x", "true", "");
    assert!(s.claim(t.id, 4242).unwrap());
    let Gate::Started { run, .. } = s.begin_run(t.id, 4242, 1, "sonnet", "medium", &[]).unwrap() else { panic!() };
    s.run_end(run, "lost", None, "its runner died").unwrap();
    s.set_status(t.id, "todo", None).unwrap();
    // something that is there again however often it is stopped: every look for the attempt's mark finds a new one
    let mark = s.run(run).unwrap().mark.unwrap();
    let again = std::cell::RefCell::new(vec![]);
    let find = |marks: &[String]| {
        let one = Command::new("sleep").arg("300").spawn().unwrap();
        let found = (one.id() as i64, kfk_util::started(one.id() as i64).unwrap());
        again.borrow_mut().push(one);
        if marks.contains(&mark) { vec![found] } else { vec![] }
    };
    assert!(s.claim(t.id, me()).unwrap());
    run_task_with(&find, &s, &vault(&s), t.id).unwrap();
    let x = s.task(t.id).unwrap();
    assert_eq!((x.status.as_str(), s.runs_of(t.id).unwrap().len()), ("blocked", 1), "{}", x.result);
    assert!(x.result.contains("could not be stopped (process ") && x.result.contains(&format!("kfk task reopen {}", x.label)), "{}", x.result);
    let mut all = again.into_inner();
    assert!(all.len() > 3, "it was told to stop, and made to, again and again");
    all.iter_mut().for_each(|c| { let _ = c.kill(); let _ = c.wait(); });
}

/// A child is stopped with what it started in sessions of their own, the way an agent's tools run: asked together,
/// and what does not go is made to.
#[test]
fn a_child_is_stopped_with_what_it_started_in_sessions_of_their_own() {
    let s = Store::temp();
    let own_session = |file: &str, stubborn: bool| format!("python3 -c 'import os, signal, time\nos.setsid(); {}open(\"{}/{file}\", \"w\").write(str(os.getpid())); time.sleep(300)' &", if stubborn { "signal.signal(signal.SIGTERM, signal.SIG_IGN); " } else { "" }, s.kh);
    let script = format!("{}\n{}\nwhile [ ! -s {kh}/a.pid ] || [ ! -s {kh}/b.pid ]; do sleep 0.05; done; echo up; wait", own_session("a.pid", false), own_session("b.pid", true), kh = s.kh);
    let mut child = Command::new("bash").args(["-c", &script]).process_group(0).stdout(Stdio::piped()).spawn().unwrap();
    let mut line = String::new();
    std::io::BufRead::read_line(&mut std::io::BufReader::new(child.stdout.take().unwrap()), &mut line).unwrap();
    let (a, b) = (pid_in(&format!("{}/a.pid", s.kh)), pid_in(&format!("{}/b.pid", s.kh)));
    assert!(kfk_util::started(a).is_some() && kfk_util::started(b).is_some());
    kill_group(&mut child, 2);
    assert!(gone_within(a, 5) && gone_within(b, 5), "the one that went when asked, and the one that was made to");
}

/// A process id that is another process's by now is not signalled, whatever a finder said a moment ago; and with
/// nothing to look for, nothing is looked for.
#[test]
fn only_the_very_process_that_was_found_is_signalled() {
    let mut other = Command::new("sleep").arg("300").process_group(0).spawn().unwrap();
    let pid = other.id() as i64;
    let born = kfk_util::started(pid).unwrap();
    let stale = move || vec![(pid, born - 5_000_000)]; // found under this id: a process that started earlier
    assert!(stop_found(&stale, 1).is_empty() && other.try_wait().unwrap().is_none(), "not asked, not made to");
    // the same when it is the process on record of an attempt: not that process, so nothing of it is the attempt's
    let not_it = [Left { mark: None, pid, start: Some(born - 5_000_000), runner: None }];
    assert!(surely(&not_it).is_empty() && stop_groups(&not_it, 1).is_empty() && other.try_wait().unwrap().is_none());
    // with no mark to look for, nothing is looked for; an attempt with no mark and no process on record leaves nothing
    assert!(carriers(&[]).is_empty() && stop_groups(&[Left { mark: None, pid: 0, start: None, runner: Some(me()) }], 1).is_empty());
    other.kill().unwrap();
    other.wait().unwrap();
}

/// An agent that cannot be put on record does not stay: nothing would name it for a pause or a recovery to find.
#[test]
fn an_agent_that_cannot_be_put_on_record_is_stopped() {
    let _g = ENV.lock().unwrap();
    let s = Store::temp();
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, "echo $$ > agent.pid; sleep 300"));
    let t = task(&s, "its agent cannot be recorded", "x", "true", "");
    assert!(s.claim(t.id, me()).unwrap());
    let Gate::Started { run, slot } = s.begin_run(t.id, me(), 1, "sonnet", "medium", &[]).unwrap() else { panic!() };
    s.c.execute_batch("create trigger no_pid before update of pid on runs begin select raise(abort, 'not today'); end;").unwrap();
    let began = Instant::now();
    assert!(attempt(&s, &vault(&s), &s.task(t.id).unwrap(), run, slot, "sonnet", "medium").is_err());
    assert!(began.elapsed() < Duration::from_secs(120), "it was stopped, not waited for");
    let said = fs::read_to_string(format!("{}/agent.pid", s.run(run).unwrap().wd)).unwrap_or_default();
    assert!(said.trim().parse::<i64>().map(|pid| gone_within(pid, 5)).unwrap_or(true), "the agent is gone");
    std::env::remove_var("KFK_CLAUDE");
}
