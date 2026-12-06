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
    s.admit(run, agent.id() as i64).unwrap();
    (t.id, run, agent, pid_in(&tool), pid_in(&far))
}

/// An agent brings something up and leaves it running. The check can use it. When the attempt is over, the
/// attempt says what it left, and stops nothing: kfk cannot tell what was forgotten from what others use.
#[test]
fn what_an_attempt_left_running_is_said_and_not_stopped() {
    let _g = env_lock();
    let s = Store::temp();
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, &format!("{}\necho '{{\"type\":\"result\",\"is_error\":false,\"result\":\"done\",\"usage\":{{}}}}'", detached("left.pid"))));
    // the first task's check passes only while what the agent started is there; the second one's check fails
    let (a, b) = (task(&s, "brings something up", "x", "kill -0 $(cat left.pid)", ""), task(&s, "brings something up, and fails", "x", "false", ""));
    s.c.execute("update tasks set max_attempts=1 where id=?1", [b.id]).unwrap();
    let mut started = Started::of(&[]);
    for t in [&a, &b] {
        assert!(s.claim(t.id, me()).unwrap());
        run_task(&s, t.id).unwrap();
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
    run_task(&s, c.id).unwrap();
    let r = s.runs_of(c.id).unwrap().pop().unwrap();
    assert_eq!(r.note, "check passed");
    // one from before attempts had marks is not asked about; nor is one that is not there
    s.c.execute("update runs set mark=null where id=?1", [r.id]).unwrap();
    note_left(&s, r.id);
    note_left(&s, 999_999);
    assert_eq!(s.run(r.id).unwrap().note, "check passed");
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
    let _g = env_lock();
    let s = Store::temp();
    let (t, old, mut agent, tool, far) = orphaned(&s, "reopened while its agent works");
    let _started = Started::of(&[agent.id() as i64, tool, far]);
    s.set_status(t, "todo", None).unwrap();
    assert!(s.claim(t, me()).unwrap());
    // The new agent says whether the old agent's tool was still there when it started. (The old agent itself is
    // this test's child and stays on the books until the test collects it; its tool is nobody's by then.)
    let seen = format!("{}/seen.txt", s.kh);
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, &format!("kill -0 {tool} 2>/dev/null && echo beside > {seen} || echo alone > {seen}\necho '{{\"type\":\"result\",\"is_error\":false,\"result\":\"done\",\"usage\":{{}}}}'")));
    run_task(&s, t).unwrap();
    assert_eq!(fs::read_to_string(&seen).unwrap().trim(), "alone");
    assert!(!agent.wait().unwrap().success());
    let runs = s.runs_of(t).unwrap();
    assert_eq!((s.task(t).unwrap().status.as_str(), runs.len(), s.run(old).unwrap().status.as_str(), runs[1].status.as_str()), ("done", 2, "lost", "pass"));
}

/// While a runner waits for another attempt of its task to be over, the task says what it waits for.
#[test]
fn a_runner_that_waits_for_another_attempt_says_so() {
    let _g = env_lock();
    let s = Store::temp();
    let t = task(&s, "another attempt is at work", "x", "true", "");
    // an attempt at work under a runner that lives (this process), and the task put back by hand meanwhile
    assert!(s.claim(t.id, me()).unwrap());
    let Gate::Started { run: old, .. } = s.begin_run(t.id, me(), 1, "sonnet", "medium", &[]).unwrap() else { panic!() };
    s.set_status(t.id, "todo", None).unwrap();
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, "echo '{\"type\":\"result\",\"is_error\":false,\"result\":\"done\",\"usage\":{}}'"));
    assert!(s.claim(t.id, me()).unwrap());
    let (store, id) = (Store::open(&s.kh).unwrap(), t.id);
    let second = std::thread::spawn(move || run_task(&store, id).unwrap());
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
    let left = |start, runner| Left { run: 0, pid, start, runner, runner_start: None, work: None };
    // (the runner that vouches is alive: without the start on record, the process would be made to stop)
    assert!(stop_groups(&[left(Some(born - 5_000_000), Some(me()))], 1).is_empty() && other.try_wait().unwrap().is_none(), "not asked, not made to");
    // Ids that no process of an attempt can have are not signalled. (Of these, only 0 would show here if it were:
    // it names the caller's own group. The others are refused by the system or by the filter, whichever comes first.)
    let never = |pid: i64| Left { run: 0, pid, start: None, runner: Some(me()), runner_start: None, work: None };
    assert!(stop_groups(&[never(1), never(0), never(-9), never(me()), never(i64::MAX)], 1).is_empty());
    // The same of what an attempt had at work: a process id that is another process's by now is not the attempt's,
    // and neither it nor its group is touched; nor is this process, should its own id be on record.
    let at_work = |work| Left { run: 0, pid: 0, start: None, runner: Some(me()), runner_start: None, work: Some(work) };
    let mut busy = Command::new("bash").args(["-c", "sleep 300 & wait"]).process_group(0).spawn().unwrap();
    let mut below = vec![];
    for _ in 0..1200 {
        below = kfk_util::below(busy.id() as i64);
        if !below.is_empty() {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(!below.is_empty(), "the shell has started its child");
    let _its = Started::of(&[busy.id() as i64, below[0].0]);
    let was = (busy.id() as i64, kfk_util::started(busy.id() as i64).unwrap() - 5_000_000);
    assert!(stop_groups(&[at_work(was), at_work((me(), kfk_util::started(me()).unwrap()))], 1).is_empty());
    assert!(busy.try_wait().unwrap().is_none() && kfk_util::started(below[0].0) == Some(below[0].1), "not asked, not made to; nor what it has started");
    assert!(stop_groups(&[left(Some(born), None)], 5).is_empty());
    assert!(!other.wait().unwrap().success());
}

/// One process is the attempt: the first that puts itself on record for it. A second one that is started for the
/// same attempt leaves, having started nothing.
#[test]
fn one_process_is_the_attempt() {
    let _g = env_lock();
    let s = Store::temp();
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, "echo $$ >> agents.txt; sleep 300"));
    let t = task(&s, "started twice", "x", "true", "");
    assert!(s.claim(t.id, me()).unwrap());
    let Gate::Started { run, .. } = s.begin_run(t.id, me(), 1, "sonnet", "medium", &[]).unwrap() else { panic!() };
    place(&s, run).unwrap();
    let mut first = start_attempt(&s, run).unwrap();
    let agents = || fs::read_to_string(format!("{}/agents.txt", s.run(run).unwrap().wd)).unwrap_or_default().lines().filter_map(|l| l.trim().parse::<i64>().ok()).collect::<Vec<_>>();
    let end = Instant::now() + Duration::from_secs(120);
    while agents().is_empty() && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(50));
    }
    let r = s.run(run).unwrap();
    let _started = Started::of(&[first.id() as i64, agents()[0]]);
    assert_eq!((r.pid, r.pid_start), (Some(first.id() as i64), kfk_util::started(first.id() as i64)), "it put itself on record, with its start");
    // its agent is in its process group, and it leads that group
    assert_eq!((kfk_util::process(agents()[0]), kfk_util::process(first.id() as i64)), (kfk_util::Proc::Live(kfk_util::started(agents()[0]).unwrap(), first.id() as i64), kfk_util::Proc::Live(r.pid_start.unwrap(), first.id() as i64)));
    assert!(start_attempt(&s, run).unwrap().wait().unwrap().success(), "the second leaves");
    assert_eq!((agents().len(), s.run(run).unwrap().pid), (1, Some(first.id() as i64)), "and has started nothing");
    // Asked to stop, it goes with its agent and gives no verdict: that is whoever asked's to give. (Its runner waits
    // for it meanwhile, as a runner does; a stop is over when the process has been collected.)
    let (pid, began) = (first.id() as i64, Instant::now());
    let its_runner = std::thread::spawn(move || first.wait().unwrap());
    assert!(stop_groups(&[Left { run, pid, start: r.pid_start, runner: None, runner_start: None, work: None }], 20).is_empty());
    assert!(began.elapsed() < Duration::from_secs(15), "it went when asked, without being made to: {:?}", began.elapsed());
    assert!(its_runner.join().unwrap().success() && gone_within(agents()[0], 2) && s.run(run).unwrap().status == "running");
}

/// An attempt's process that ends without a verdict (it was killed outright): its runner stops what it left at
/// work, which is in the attempt's process group (the agent, or the check), puts on record what happened, and sets
/// the task aside.
#[test]
fn an_attempt_that_ends_without_a_verdict_is_cleared_up_by_its_runner() {
    let _g = env_lock();
    let s = Store::temp();
    let ok = "echo '{\"type\":\"result\",\"is_error\":false,\"result\":\"done\",\"usage\":{}}'";
    let spent = r#"echo '{"type":"assistant","message":{"id":"m1","usage":{"input_tokens":1000,"cache_creation_input_tokens":0,"cache_read_input_tokens":0,"output_tokens":500}}}'"#;
    for (what, agent, check) in [("agent", format!("{spent}; echo $$ > agent.pid; sleep 300"), "true"), ("check", ok.to_string(), "echo $$ > check.pid; sleep 300")] {
        std::env::set_var("KFK_CLAUDE", fake(&s.kh, &agent));
        let t = task(&s, &format!("its attempt is killed while its {what} is at work"), "x", check, "");
        assert!(s.claim(t.id, me()).unwrap());
        let home = s.kh.clone();
        let runner = std::thread::spawn(move || run_task(&Store::open(&home).unwrap(), t.id).unwrap());
        let at_work = || s.runs_of(t.id).unwrap().first().and_then(|r| fs::read_to_string(format!("{}/{what}.pid", r.wd)).ok()).and_then(|p| p.trim().parse::<i64>().ok());
        let end = Instant::now() + Duration::from_secs(120);
        while at_work().is_none() && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(50));
        }
        let (attempt, at_work) = (s.runs_of(t.id).unwrap()[0].pid.unwrap(), at_work().unwrap());
        let _started = Started::of(&[attempt, at_work]);
        unsafe { libc::kill(attempt as i32, libc::SIGKILL) };
        runner.join().unwrap();
        let (x, r) = (s.task(t.id).unwrap(), s.runs_of(t.id).unwrap().remove(0));
        let why = format!("its process ended without a verdict; what it said is in {}/runs/{}/kfk.log", s.kh, r.id);
        assert_eq!((x.status.as_str(), x.result.as_str(), r.status.as_str(), r.note.as_str()), ("blocked", format!("kfk could not run it: {why}").as_str(), "error", why.as_str()));
        assert!(gone_within(at_work, 2), "the {what} it left is gone");
        // (by the runner, where the attempt's process was killed before its agent had gone)
        assert_eq!((r.in_tok, r.out_tok, std::path::Path::new(&format!("{}/result.md", r.dir)).exists()), if what == "agent" { (1000, 500, true) } else { (0, 0, true) }, "what the agent had spent is on record");
    }
}

/// an attempt at work, as its own process, with the file its agent or its check wrote its process id to
fn at_work(s: &Store, title: &str, check: &str, pid_file: &str) -> (i64, Child, i64) {
    at_work_under(s, me(), title, check, pid_file)
}

/// the same, begun by this runner
fn at_work_under(s: &Store, runner: i64, title: &str, check: &str, pid_file: &str) -> (i64, Child, i64) {
    let t = task(s, title, "x", check, "");
    assert!(s.claim(t.id, runner).unwrap());
    let Gate::Started { run, .. } = s.begin_run(t.id, runner, 1, "sonnet", "medium", &[]).unwrap() else { panic!() };
    place(s, run).unwrap();
    let attempt = start_attempt(s, run).unwrap();
    let said = || fs::read_to_string(format!("{}/{pid_file}", s.run(run).unwrap().wd)).ok().and_then(|p| p.trim().parse::<i64>().ok());
    let end = Instant::now() + Duration::from_secs(120);
    while said().is_none() && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(50));
    }
    (run, attempt, said().expect("its agent or check started"))
}

/// Asked to stop, an attempt's process does not end at once. The request went to its whole group, so its agent (or
/// its check) has it too; the attempt's process stays until that one has gone, gives no verdict, and leaves. An
/// agent that needs a moment to go gets it.
#[test]
fn an_attempt_asked_to_stop_waits_for_its_agent_or_check_and_gives_no_verdict() {
    let _g = env_lock();
    let s = Store::temp();
    // each takes two seconds to go when it is asked, and says that it went by itself
    let slow = |name: &str| format!("trap 'sleep 2; echo by-itself > {name}.gone; exit 0' TERM; echo $$ > {name}.pid; while :; do sleep 0.1; done");
    let ok = "echo '{\"type\":\"result\",\"is_error\":false,\"result\":\"done\",\"usage\":{}}'";
    for (what, agent, check) in [("agent", slow("agent"), "echo checked > checked.txt".to_string()), ("check", ok.to_string(), slow("check"))] {
        std::env::set_var("KFK_CLAUDE", fake(&s.kh, &agent));
        let (run, mut attempt, at_work) = at_work(&s, &format!("asked to stop while its {what} is at work"), &check, &format!("{what}.pid"));
        let r = s.run(run).unwrap();
        let _started = Started::of(&[attempt.id() as i64, at_work]);
        let (pid, began) = (attempt.id() as i64, Instant::now());
        // (when the attempt's own process left is what shows that it waited: whoever stops it waits for the group anyway)
        let its_runner = std::thread::spawn(move || (attempt.wait().unwrap(), Instant::now()));
        assert!(stop_groups(&[Left { run, pid, start: r.pid_start, runner: None, runner_start: None, work: None }], 20).is_empty());
        assert!(began.elapsed() < Duration::from_secs(15), "it was not made to stop: {:?}", began.elapsed());
        let (ended, left_at) = its_runner.join().unwrap();
        assert!(ended.success() && left_at.duration_since(began) >= Duration::from_secs(2), "the attempt's process stayed until its {what} had gone, and ended by itself: {:?}", left_at.duration_since(began));
        let gone = fs::read_to_string(format!("{}/{what}.gone", r.wd)).unwrap_or_default();
        assert_eq!((gone.trim(), s.run(run).unwrap().status.as_str(), std::path::Path::new(&format!("{}/checked.txt", r.wd)).exists()), ("by-itself", "running", false), "its {what} went by itself; no check after, and no verdict");
    }
}

/// An attempt's process that is asked to stop by itself (someone's `kill`), so that its agent was not asked, and
/// whose agent stays: after ten seconds it asks the agent, which gets its time to go, and leaves without a verdict.
#[test]
fn an_attempt_asked_to_stop_alone_asks_an_agent_that_stays_after_ten_seconds() {
    let _g = env_lock();
    let s = Store::temp();
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, "trap 'sleep 1; echo by-itself > agent.gone; exit 0' TERM; echo $$ > agent.pid; while :; do sleep 0.1; done"));
    s.set_cfg("timeout_s", "90").unwrap(); // (it is not the agent's time limit that ends it)
    let (run, mut attempt, agent) = at_work(&s, "asked alone", "true", "agent.pid");
    let _started = Started::of(&[attempt.id() as i64, agent]);
    let began = Instant::now();
    unsafe { libc::kill(attempt.id() as i32, libc::SIGTERM) };
    assert!(attempt.wait().unwrap().success());
    assert!(began.elapsed() >= Duration::from_secs(10) && began.elapsed() < Duration::from_secs(60), "{:?}", began.elapsed());
    let r = s.run(run).unwrap();
    assert!(gone_within(agent, 2) && r.status == "running" && fs::read_to_string(format!("{}/agent.gone", r.wd)).unwrap_or_default().trim() == "by-itself", "asked, and it went by itself");
}

/// An attempt that was ended from outside in the moment after its process had put itself on record starts nothing.
#[test]
fn an_attempt_that_was_ended_as_it_began_starts_nothing() {
    let _g = env_lock();
    let s = Store::temp();
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, "echo started > started.txt"));
    let t = task(&s, "paused as it began", "x", "true", "");
    assert!(s.claim(t.id, me()).unwrap());
    let Gate::Started { run, .. } = s.begin_run(t.id, me(), 1, "sonnet", "medium", &[]).unwrap() else { panic!() };
    place(&s, run).unwrap();
    assert!(s.admit(run, me()).unwrap());
    s.run_end(run, "paused", None, "stopped: its ticket was paused").unwrap();
    attempt(&s, &vault(&s), run).unwrap();
    let r = s.run(run).unwrap();
    assert!(r.status == "paused" && !std::path::Path::new(&format!("{}/started.txt", r.wd)).exists());
}

/// A check that runs past its time limit is stopped with what it started: also what a script of its that has ended
/// put in the background. That one has no starter left to be found through; it is in the attempt's process group,
/// came into it after the check started, and is found by that.
#[test]
fn a_check_past_its_time_limit_is_stopped_with_what_it_left_in_the_background() {
    let _g = env_lock();
    let s = Store::temp();
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, "echo '{\"type\":\"result\",\"is_error\":false,\"result\":\"done\",\"usage\":{}}'"));
    s.set_cfg("check_timeout_s", "4").unwrap(); // (long enough for its first line on a busy machine)
    // a part of the check that ends at once leaves a process in the background; then the check hangs
    let (run, mut attempt, left) = at_work(&s, "a check that hangs", "(sleep 300 & echo $! > left.pid); sleep 300", "left.pid");
    let _started = Started::of(&[attempt.id() as i64, left]);
    assert!(attempt.wait().unwrap().success());
    let r = s.run(run).unwrap();
    assert_eq!((r.status.as_str(), r.check_rc), ("fail", Some(124)), "{}", r.note);
    assert!(gone_within(left, 2), "what the check left in the background is gone with it");
}

/// An attempt whose process cannot be started (kfk's own program is not where it was): the attempt is ended with
/// the reason, and the task is set aside with it.
#[test]
fn an_attempt_that_cannot_be_started_sets_its_task_aside() {
    let _g = env_lock();
    let s = Store::temp();
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, "echo started > started.txt"));
    std::env::set_var("KFK_ATTEMPT_CMD", "/nonexistent/kfk\x1f_attempt");
    let t = task(&s, "no kfk to run it", "x", "true", "");
    assert!(s.claim(t.id, me()).unwrap());
    let ran = run_task(&s, t.id);
    attempts_are_this_binary();
    ran.unwrap();
    let (x, r) = (s.task(t.id).unwrap(), s.runs_of(t.id).unwrap().remove(0));
    assert_eq!((x.status.as_str(), r.status.as_str(), r.pid), ("blocked", "error", None));
    assert!(x.result.starts_with("kfk could not run it: cannot start /nonexistent/kfk for the attempt: ") && r.note.starts_with("cannot start /nonexistent/kfk for the attempt: "), "{} | {}", x.result, r.note);
}

/// The attempt's own process is killed outright, and its runner is dead too: what it had at work (its agent, then
/// its check) ignores the request to stop, and so does a tool below that, in a session of its own. Nothing is alive
/// that recorded them. They are still the attempt's for sure, by what the attempt put on record as at work: asked,
/// and then made to stop, with the group they are in; and the attempt is ended as lost.
#[test]
fn what_a_killed_attempt_had_at_work_is_known_by_what_it_put_on_record() {
    let _g = env_lock();
    let s = Store::temp();
    let ok = "echo '{\"type\":\"result\",\"is_error\":false,\"result\":\"done\",\"usage\":{}}'";
    for what in ["agent", "check"] {
        // it leaves a process in its group that has no starter any more (a script that has ended put it in the
        // background), starts a tool in a session of its own, and stays; none of the three heeds the request
        let (tool, left) = (format!("{}/tool-of-the-{what}.pid", s.kh), format!("{}/left-by-the-{what}.pid", s.kh));
        let stays = format!("trap '' TERM\n(sleep 300 & echo $! > {left})\n{}\necho $$ > {what}.pid; wait", own_session(&tool, "stubborn"));
        let (agent, check) = if what == "agent" { (stays.as_str(), "true") } else { (ok, stays.as_str()) };
        std::env::set_var("KFK_CLAUDE", fake(&s.kh, agent));
        let (run, mut attempt, at_work) = at_work_under(&s, dead(), &format!("killed while its {what} is at work"), check, &format!("{what}.pid"));
        let (tool, left) = (pid_in(&tool), pid_in(&left));
        let _started = Started::of(&[attempt.id() as i64, at_work, tool, left]);
        assert!(kfk_util::grouped(attempt.id() as i64).iter().any(|c| c.0 == left) && !kfk_util::below(at_work).iter().any(|c| c.0 == left), "in the attempt's group, and nobody's below the {what}");
        assert_eq!(s.run(run).unwrap().work, Some((at_work, kfk_util::started(at_work).unwrap())), "the {what} is on record as at work");
        unsafe { libc::kill(attempt.id() as i32, libc::SIGKILL) };
        attempt.wait().unwrap();
        let began = Instant::now();
        assert_eq!(recover_within(&s, 1).unwrap(), 1);
        assert!(began.elapsed() >= Duration::from_secs(1), "they were given the time to go");
        assert!(gone_within(at_work, 5) && gone_within(tool, 5) && gone_within(left, 5), "made to stop: the {what}, the tool below it, and what was left in its group");
        let r = s.run(run).unwrap();
        assert_eq!((r.status.as_str(), r.note.as_str(), s.task(r.task).unwrap().status.as_str()), ("lost", "its runner died", "todo"));
    }
}

/// An attempt is ended from outside in the moment between its last look and the start of its agent, or of its check:
/// the request to stop did not reach what was started then. The attempt's process looks again right after each
/// start, and stops what it has just started.
#[test]
fn what_starts_in_the_moment_an_attempt_is_ended_is_stopped_at_once() {
    let _g = env_lock();
    let ok = "echo '{\"type\":\"result\",\"is_error\":false,\"result\":\"done\",\"usage\":{}}'";
    for (what, agent, check, first) in [("agent", "sleep 300", "echo checked > checked.txt", "old.work is null"), ("check", ok, "sleep 300", "old.work is not null")] {
        let s = Store::temp();
        // the store ends the attempt, as a pause with stop does, at the very moment its agent (its check) is put on
        // record as at work: after the attempt's look before the start, and before its look after
        s.c.execute_batch(&format!("create trigger ended_as_it_starts after update of work on runs when new.work is not null and {first} begin update runs set status='paused' where id=new.id; end;")).unwrap();
        s.set_cfg("timeout_s", "60").unwrap();
        s.set_cfg("check_timeout_s", "60").unwrap();
        std::env::set_var("KFK_CLAUDE", fake(&s.kh, agent));
        let t = task(&s, &format!("ended as its {what} starts"), "x", check, "");
        assert!(s.claim(t.id, me()).unwrap());
        let Gate::Started { run, .. } = s.begin_run(t.id, me(), 1, "sonnet", "medium", &[]).unwrap() else { panic!() };
        place(&s, run).unwrap();
        let (began, mut attempt) = (Instant::now(), start_attempt(&s, run).unwrap());
        let _started = Started::of(&[attempt.id() as i64]);
        assert!(attempt.wait().unwrap().success());
        assert!(began.elapsed() < Duration::from_secs(40), "its {what} was stopped, not waited for until its time limit: {:?}", began.elapsed());
        let r = s.run(run).unwrap();
        let (at_work, born) = r.work.expect("what it started is on record");
        assert!(kfk_util::started(at_work) != Some(born), "the {what} is gone");
        assert_eq!((r.status.as_str(), r.check_rc, std::path::Path::new(&format!("{}/checked.txt", r.wd)).exists()), ("paused", None, false), "no check after, and no verdict");
    }
}

/// A runner whose attempt was ended as lost while it ran (the runner was taken for dead, and its agent stopped) has
/// no word of its own on that attempt: it leaves, and sets nothing aside.
#[test]
fn a_runner_whose_attempt_was_ended_as_lost_has_no_word_on_it() {
    let _g = env_lock();
    let s = Store::temp();
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, "echo $$ > agent.pid; sleep 300"));
    let t = task(&s, "its runner is taken for dead", "x", "true", "");
    assert!(s.claim(t.id, me()).unwrap());
    let home = s.kh.clone();
    let runner = std::thread::spawn(move || run_task(&Store::open(&home).unwrap(), t.id).unwrap());
    let agent = || s.runs_of(t.id).unwrap().first().and_then(|r| fs::read_to_string(format!("{}/agent.pid", r.wd)).ok()).and_then(|p| p.trim().parse::<i64>().ok());
    let end = Instant::now() + Duration::from_secs(120);
    while agent().is_none() && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(50));
    }
    let r = s.runs_of(t.id).unwrap().remove(0);
    let _started = Started::of(&[r.pid.unwrap(), agent().unwrap()]);
    s.run_end(r.id, "lost", None, "its runner died").unwrap();
    assert!(stop_groups(&[Left { run: r.id, pid: r.pid.unwrap(), start: r.pid_start, runner: None, runner_start: None, work: r.work }], 5).is_empty());
    runner.join().unwrap();
    let x = s.task(t.id).unwrap();
    assert_eq!((x.status.as_str(), x.runner, s.run(r.id).unwrap().status.as_str()), ("running", Some(me()), "lost"));
    assert!(s.events(Some(t.id), &["late-verdict", "blocked"], 9).unwrap().is_empty());
}

/// An attempt's process that cannot put itself on record says so in its log and starts nothing. Its runner sets the
/// task aside with what that process said, and says where that log is. The attempt is not counted: no agent worked.
#[test]
fn an_attempt_that_cannot_put_itself_on_record_says_so_in_its_log() {
    let _g = env_lock();
    let s = Store::temp();
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, "echo started > started.txt"));
    s.c.execute_batch("create trigger refused before update of pid on runs begin select raise(abort, 'the store refuses'); end;").unwrap();
    let t = task(&s, "cannot be put on record", "x", "true", "");
    assert!(s.claim(t.id, me()).unwrap());
    run_task(&s, t.id).unwrap();
    let (x, r) = (s.task(t.id).unwrap(), s.runs_of(t.id).unwrap().remove(0));
    let log = format!("{}/runs/{}/kfk.log", s.kh, r.id);
    assert_eq!((x.status.as_str(), x.attempts, r.status.as_str(), r.pid, x.result.as_str()), ("blocked", 0, "error", None, format!("kfk could not run it: {}", r.note).as_str()));
    // (what the process said last, and where all of it is; the words of the store's refusal are the store's)
    assert!(r.note.starts_with("its process ended before it started an agent, and said: ") && r.note.contains(&format!("attempt {} could not put itself on record: ", r.id)), "{}", r.note);
    assert!(r.note.contains("the store refuses") && r.note.ends_with(&format!(" (all it said is in {log})")), "{}", r.note);
    let said = fs::read_to_string(&log).unwrap();
    assert!(said.contains(&format!("kfk: attempt {} could not put itself on record: ", r.id)) && said.contains("the store refuses"), "{said}");
    assert!(!std::path::Path::new(&format!("{}/work/{}/started.txt", s.kh, x.slug())).exists(), "and no agent started");
}

/// The kfk that is started as an attempt's process stops before it is the attempt: it says why in one line, as kfk
/// does when it cannot read the settings file, and starts no agent. The attempt is not counted, and the task is set
/// aside with that line and where the log is. Run again when kfk starts again, the task is on the rung of its ladder
/// that the lost attempt had: no rung is spent where no agent worked.
#[test]
fn an_attempt_whose_kfk_could_not_start_is_not_counted_and_its_task_says_what_that_kfk_said() {
    let _g = env_lock();
    let s = Store::temp();
    s.set_cfg("ladder_impl", "sonnet:low opus:high fable:max").unwrap();
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, DONE));
    let said = format!("{}/settings.json: unknown setting \"nope\" (kfk config lists them). Put it right, or move it away to start from the defaults", s.kh);
    // (a blank line after what it says: the last line that says something is the one that is quoted)
    std::env::set_var("KFK_ATTEMPT_CMD", ["sh", "-c", &format!("echo 'kfk: {said}' >&2; echo; exit 1")].join("\x1f"));
    let t = task(&s, "kfk cannot start for its second attempt", "x", "grep -q good out.txt", "");
    s.c.execute("update tasks set attempts=1 where id=?1", [t.id]).unwrap(); // (one attempt of it has failed its check)
    assert!(s.claim(t.id, me()).unwrap());
    let ran = run_task(&s, t.id);
    attempts_are_this_binary();
    ran.unwrap();
    let (x, lost) = (s.task(t.id).unwrap(), s.runs_of(t.id).unwrap().remove(0));
    let why = format!("its process ended before it started an agent, and said: {said} (all it said is in {}/runs/{}/kfk.log)", s.kh, lost.id);
    assert_eq!((x.status.as_str(), x.attempts, x.result.as_str()), ("blocked", 1, format!("kfk could not run it: {why}").as_str()));
    assert_eq!((lost.status.as_str(), lost.pid, lost.note.as_str(), lost.attempt, lost.model.as_str(), lost.effort.as_str()), ("error", None, why.as_str(), 2, "opus", "high"));
    assert_eq!(s.events(Some(t.id), &["blocked"], 9).unwrap().pop().unwrap().3, format!("kfk could not run it: {why}"));
    // kfk starts again: the task is run again, and its attempt is the one that was lost
    assert!(s.claim(t.id, me()).unwrap());
    run_task(&s, t.id).unwrap();
    let (x, again) = (s.task(t.id).unwrap(), s.runs_of(t.id).unwrap().remove(1));
    assert_eq!((x.status.as_str(), x.attempts, again.status.as_str(), again.attempt, again.model.as_str(), again.effort.as_str()), ("done", 2, "pass", 2, "opus", "high"));
}

/// The same of a process that ends without a word, as one does that is killed before it is the attempt: the task
/// says that it said nothing, and where its log is.
#[test]
fn an_attempt_whose_process_ends_at_once_without_a_word_is_not_counted_either() {
    let _g = env_lock();
    let s = Store::temp();
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, "echo started > started.txt"));
    std::env::set_var("KFK_ATTEMPT_CMD", "false");
    let t = task(&s, "its process says nothing", "x", "true", "");
    assert!(s.claim(t.id, me()).unwrap());
    let ran = run_task(&s, t.id);
    attempts_are_this_binary();
    ran.unwrap();
    let (x, r) = (s.task(t.id).unwrap(), s.runs_of(t.id).unwrap().remove(0));
    let why = format!("its process ended before it started an agent, and said nothing (its log is {}/runs/{}/kfk.log)", s.kh, r.id);
    assert_eq!((x.status.as_str(), x.attempts, x.result.as_str()), ("blocked", 0, format!("kfk could not run it: {why}").as_str()));
    assert_eq!((r.status.as_str(), r.pid, r.note.as_str(), fs::read_to_string(format!("{}/runs/{}/kfk.log", s.kh, r.id)).unwrap().as_str()), ("error", None, why.as_str(), ""));
    assert!(!std::path::Path::new(&format!("{}/work/{}/started.txt", s.kh, x.slug())).exists(), "and no agent started");
}

/// A recovery does not end an attempt of which something is surely still there when it has done what it can: here
/// what the attempt has at work is the recovering process itself, which it does not stop. The attempt stays on
/// record as running, so nothing begins beside it, and the next recovery takes it up again.
#[test]
fn an_attempt_whose_work_is_surely_still_there_is_not_ended() {
    let s = Store::temp();
    let (t, runner) = (task(&s, "what it had at work stays", "x", "true", ""), dead());
    assert!(s.claim(t.id, runner).unwrap());
    let Gate::Started { run, .. } = s.begin_run(t.id, runner, 1, "sonnet", "medium", &[]).unwrap() else { panic!() };
    s.run_work(run, me()).unwrap();
    assert_eq!(recover_within(&s, 1).unwrap(), 1);
    assert_eq!((s.task(t.id).unwrap().status.as_str(), s.run(run).unwrap().status.as_str()), ("todo", "running"), "back in the queue, and its attempt not ended");
    assert!(s.claim(t.id, me()).unwrap() && s.begin_run(t.id, me(), 1, "sonnet", "medium", &[]).unwrap() == Gate::Busy, "nothing begins beside it");
    // what it had at work is gone (here: no longer on record): the next recovery ends the attempt
    s.run_work(run, i64::MAX).unwrap();
    recover_within(&s, 1).unwrap();
    assert_eq!(s.run(run).unwrap().status, "lost");
}

/// Whoever stops an attempt may itself be below what it stops: an agent's tool that runs `kfk task pause --stop` on
/// the agent's own ticket. It stops the rest, and is not among what it stops.
#[test]
fn a_stop_from_below_what_it_stops_does_not_stop_itself() {
    let s = Store::temp();
    let said = format!("{}/stopper.txt", s.kh);
    let me = std::env::current_exe().unwrap();
    // (a shell that leads a group, as an attempt's process does, and waits for the stopper it started)
    let mut above = Command::new("bash").args(["-c", &format!("'{}' --exact common::stopper_below --nocapture kfk-stop-from-below || exit 9; sleep 300", me.display())]).env("KFK_STOP_FROM_BELOW", &said).stdout(Stdio::null()).process_group(0).spawn().unwrap();
    let _started = Started::of(&[above.id() as i64]);
    let end = Instant::now() + Duration::from_secs(120);
    while !std::path::Path::new(&said).exists() && Instant::now() < end && above.try_wait().unwrap().is_none() {
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(!above.wait().unwrap().success(), "what it stopped is gone");
    let end = Instant::now() + Duration::from_secs(120);
    while !std::path::Path::new(&said).exists() && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(50));
    }
    assert_eq!(fs::read_to_string(&said).unwrap_or_default(), "survived []", "and the stopper was there to say so (it was: {})", fs::read_to_string(format!("{said}.began")).unwrap_or_default());
}

/// The attempt's process works where it was placed by whoever started it, and makes no place of its own: one that
/// was started without a place says so, and starts nothing.
#[test]
fn an_attempt_that_was_given_no_place_to_work_in_makes_none() {
    let _g = env_lock();
    let s = Store::temp();
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, "echo started > started.txt"));
    let t = task(&s, "started without a place", "x", "true", &repo(&s));
    assert!(s.claim(t.id, me()).unwrap());
    let Gate::Started { run, .. } = s.begin_run(t.id, me(), 1, "sonnet", "medium", &[]).unwrap() else { panic!() };
    assert!(!start_attempt(&s, run).unwrap().wait().unwrap().success());
    let r = s.run(run).unwrap();
    assert_eq!((r.status.as_str(), r.note.as_str(), std::path::Path::new(&format!("{}/wt", s.kh)).exists()), ("error", "the place it was given to work in is not there: none was given", false));
    // nor does it make one again that was there when it was placed and is gone since: it says which
    let t = task(&s, "its place is gone", "x", "true", "");
    assert!(s.claim(t.id, me()).unwrap());
    let Gate::Started { run, .. } = s.begin_run(t.id, me(), 1, "sonnet", "medium", &[]).unwrap() else { panic!() };
    let wd = place(&s, run).unwrap();
    fs::remove_dir_all(&wd).unwrap();
    assert!(!start_attempt(&s, run).unwrap().wait().unwrap().success());
    assert_eq!((s.run(run).unwrap().note, std::path::Path::new(&wd).exists()), (format!("the place it was given to work in is not there: {wd}"), false));
}
