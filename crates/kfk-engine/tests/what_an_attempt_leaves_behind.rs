mod common;
use common::*;
use kfk_store::{Gate, Left};
use std::io::BufRead;
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// a runner that is dead: a process id that no longer answers
fn dead() -> i64 {
    let mut p = Command::new("true").spawn().unwrap();
    p.wait().unwrap();
    p.id() as i64
}

/// a task whose runner has died in the middle of an attempt, and the process of that attempt
fn orphaned(s: &Store, title: &str, agent: i64) -> (i64, i64) {
    let (t, runner) = (task(s, title, "x", "true", ""), dead());
    assert!(s.claim(t.id, runner).unwrap());
    let Gate::Started { run, .. } = s.begin_run(t.id, runner, 1, "sonnet", "medium", &[]).unwrap() else { panic!() };
    s.run_pid(run, agent).unwrap();
    (t.id, run)
}

fn gone_within(pid: i64, secs: u64) -> bool {
    let end = Instant::now() + Duration::from_secs(secs);
    while kfk_util::alive(pid) && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(50));
    }
    !kfk_util::alive(pid)
}

/// An agent starts things in the background and ends. They would go on writing in the worktree while the check
/// runs and after it: they are stopped first, the one that goes when asked and the one that has to be made to.
#[test]
fn what_an_agent_leaves_running_is_stopped_before_its_check() {
    let _g = ENV.lock().unwrap();
    let s = Store::temp();
    let v = vault(&s);
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, r#"sleep 300 & echo $! > polite.pid
(trap '' TERM; sleep 300) & echo $! > stubborn.pid
sleep 0.3
echo '{"type":"result","is_error":false,"result":"done","usage":{}}'"#));
    // the check passes only when both are gone by the time it runs
    let t = task(&s, "leaves things running", "x", "! kill -0 $(cat polite.pid) 2>/dev/null && ! kill -0 $(cat stubborn.pid) 2>/dev/null", "");
    assert!(s.claim(t.id, me()).unwrap());
    run_task(&s, &v, t.id).unwrap();
    let (x, r) = (s.task(t.id).unwrap(), s.runs_of(t.id).unwrap().pop().unwrap());
    assert_eq!((x.status.as_str(), r.status.as_str(), r.note.as_str()), ("done", "pass", "stopped what the agent left running; check passed"), "{}", x.result);
    std::env::remove_var("KFK_CLAUDE");
}

/// The runner died and its agent is still there, the very process that was recorded (same id, same start): it is
/// asked, and when it does not go it is made to. Nobody has to vouch for a process that is known by its start.
#[test]
fn an_agent_whose_runner_died_is_made_to_stop_when_it_is_surely_that_agent() {
    let s = Store::temp();
    let mut agent = Command::new("bash").args(["-c", "trap '' TERM; sleep 90 & wait"]).process_group(0).spawn().unwrap();
    std::thread::sleep(Duration::from_millis(500)); // let the trap be set
    let pid = agent.id() as i64;
    let (t, run) = orphaned(&s, "its runner dies, and its agent ignores the request", pid);
    assert_eq!(trace(&Left { pid, start: s.run(run).unwrap().pid_start, runner: None }), Trace::Whole);
    assert_eq!(recover_within(&s, 1).unwrap(), 1);
    assert!(!agent.wait().unwrap().success() && kfk_util::group(pid).is_empty(), "made to stop, and nothing of its group is left");
    assert_eq!((s.task(t).unwrap().status, s.run(run).unwrap().status), ("todo".to_string(), "lost".to_string()));
    assert!(left_behind(&s, t).unwrap().is_empty(), "the worktree is free");
}

/// The agent itself has ended and something it started is still in its group, and ignores the request. It is known
/// by the group alone, which is not enough to make it stop. So it is left, and it keeps the worktree: the task is
/// not started again beside it.
#[test]
fn what_is_left_of_an_agent_that_has_ended_is_only_asked_and_keeps_the_worktree() {
    let _g = ENV.lock().unwrap();
    let s = Store::temp();
    let mut agent: Child = Command::new("sh").args(["-c", "(trap '' TERM; sleep 90) & echo up; read line"]).process_group(0).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    let pid = agent.id() as i64;
    let mut line = String::new();
    std::io::BufReader::new(agent.stdout.take().unwrap()).read_line(&mut line).unwrap();
    let (t, run) = orphaned(&s, "its runner dies after its agent, and something stays", pid); // recorded while the agent lives
    let left = Left { pid, start: s.run(run).unwrap().pid_start, runner: None };
    assert!(left.start.is_some());
    drop(agent.stdin.take()); // the agent ends
    agent.wait().unwrap();
    let rest = kfk_util::group(pid).iter().map(|m| m.0).collect::<Vec<_>>();
    assert!(!rest.is_empty() && !rest.contains(&pid));
    assert_eq!(trace(&left), Trace::Rest(rest.clone()));
    assert_eq!(recover_within(&s, 1).unwrap(), 1);
    assert_eq!(trace(&left), Trace::Rest(rest.clone()), "asked, not made to");
    // whoever takes the task next finds it there, tells it again, and starts nothing beside it
    assert!(s.claim(t, me()).unwrap());
    run_task(&s, &vault(&s), t).unwrap();
    let x = s.task(t).unwrap();
    assert_eq!((x.status.as_str(), s.runs_of(t).unwrap().len()), ("blocked", 1), "{}", x.result);
    let named = rest.iter().map(|p| p.to_string()).collect::<Vec<_>>().join(", ");
    assert!(x.result.contains(&format!("did not stop when asked (process {named})")) && x.result.contains(&format!("kfk task reopen {}", x.label)), "{}", x.result);
    // once it is gone the worktree is free again
    rest.iter().for_each(|p| unsafe { libc::kill(*p as i32, libc::SIGKILL); });
    assert!(rest.iter().all(|p| gone_within(*p, 5)) && trace(&left) == Trace::Gone && left_behind(&s, t).unwrap().is_empty());
}

/// A process id that was an agent's and now is another process's: nothing of it is the attempt's, and nothing is
/// asked of it.
#[test]
fn a_process_id_that_went_to_another_process_is_left_alone() {
    let mut other = Command::new("sleep").arg("90").process_group(0).spawn().unwrap();
    let pid = other.id() as i64;
    let born = kfk_util::started(pid).unwrap();
    let stale = Left { pid, start: Some(born - 5_000_000), runner: None }; // recorded for a process that started earlier
    assert_eq!(trace(&stale), Trace::Gone);
    assert!(stop_groups(&[stale], 1).is_empty() && other.try_wait().unwrap().is_none(), "not asked, not made to");
    // the same process id with its own start: that very process
    assert_eq!(trace(&Left { pid, start: Some(born), runner: None }), Trace::Whole);
    assert!(stop_groups(&[Left { pid, start: Some(born), runner: None }], 5).is_empty());
    assert!(!other.wait().unwrap().success());
}

/// what a child left in its group goes when it is asked, without being made to; and where nothing is left,
/// nothing is done
#[test]
fn a_sweep_asks_first_and_does_nothing_where_nothing_is_left() {
    let mut shell = Command::new("sh").args(["-c", "sleep 60 &"]).process_group(0).spawn().unwrap();
    shell.wait().unwrap();
    let group = shell.id() as i64;
    assert_eq!(kfk_util::group(group).len(), 1);
    let began = Instant::now();
    assert!(sweep(group, 30) && kfk_util::group(group).is_empty() && began.elapsed() < Duration::from_secs(20), "asked, and gone at once");
    assert!(!sweep(group, 1));
}
