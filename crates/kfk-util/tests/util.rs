use kfk_util::*;


#[test]
fn ktok_scales() {
    assert_eq!(ktok(999), "999");
    assert_eq!(ktok(1500), "1k");
    assert_eq!(ktok(2_500_000), "2.5M");
}

#[test]
fn ago_units() {
    assert_eq!(ago(None, 100.0), "-");
    assert_eq!(ago(Some(95.0), 100.0), "5s");
    assert_eq!(ago(Some(0.0), 120.0), "2m");
    assert_eq!(ago(Some(0.0), 7200.0), "2h");
    assert_eq!(ago(Some(0.0), 172800.0), "2d");
}

#[test]
fn slots() {
    assert_eq!(parse_slots("3").unwrap(), vec![3]);
    assert_eq!(parse_slots("3,12").unwrap(), vec![3, 12]);
    assert_eq!(parse_slots("10-12, 1").unwrap(), vec![10, 11, 12, 1]);
    assert!(parse_slots("x").is_err());
    assert!(parse_slots("5-2").is_err());
    assert!(parse_slots("100").is_err());
}

#[test]
fn alive_self_and_not() {
    assert!(alive(std::process::id() as i64));
    assert!(!alive(0));
    assert!(!alive(-5));
}

#[test]
fn weights() {
    assert_eq!(weighted(10, 100, 1000, 50), 485);
}

#[test]
fn table_aligns() {
    let t = table(&["a", "bb"], &[vec!["xxx".into(), "y".into()]]);
    assert_eq!(t, "a    bb\nxxx  y");
}

#[test]
fn tails() {
    assert_eq!(tail_lines("a\nb\nc", 2, 100), "b\nc");
    assert_eq!(tail_lines("abcdef", 5, 3), "def");
    assert_eq!(until(None), "-");
    assert!(now() > 1.0e9);
}

#[test]
fn a_time_out_of_range_is_a_dash() {
    assert_eq!(kfk_util::stamp(1e18, "%F"), "-");
    assert_eq!(kfk_util::until(None), "-");
}

#[test]
fn the_data_home_is_the_env_then_the_pointer_then_the_default() {
    use kfk_util::{home_pointer, resolve_home};
    assert_eq!(resolve_home(Some("/e"), Some("/p"), "/u"), "/e");
    assert_eq!(resolve_home(Some(" "), Some(" /p\n"), "/u"), "/p");
    assert_eq!(resolve_home(None, Some(""), "/u"), "/u/.kfk");
    assert_eq!(resolve_home(None, None, "/u"), "/u/.kfk");
    assert_eq!(home_pointer(Some("/x"), "/u"), "/x/kfk/home");
    assert_eq!(home_pointer(Some(""), "/u"), "/u/.config/kfk/home");
    assert_eq!(home_pointer(None, "/u"), "/u/.config/kfk/home");
}

/// a process id is given out again; together with when the process started it names one process for good
#[test]
fn a_process_is_known_by_its_id_and_its_start() {
    let me = std::process::id() as i64;
    let Proc::Live(at, group) = process(me) else { panic!("this process") };
    assert!(group > 0 && process(me) == Proc::Live(at, group), "asked twice, the same answer");
    assert_eq!(started(me), Some(at));
    assert!(alive_as(me, Some(at)) && !alive_as(me, Some(at - 1)), "another start is another process");
    assert!(alive_as(me, None), "with no start on record the process id has to do");
    assert_eq!((process(0), process(-7), started(0)), (Proc::Gone, Proc::Gone, None));
    // another user's process: it is there, and nothing more can be told. So it cannot be shown to be another
    // process than the one on record, and counts as that one: a live process is not taken for dead
    assert_eq!(process(1), Proc::Hidden);
    assert!(started(1).is_none() && alive_as(1, Some(at)) && alive_as(1, None));
    // one that has ended and is not collected yet: gone by its identity, though its id still answers
    let mut child = std::process::Command::new("true").spawn().unwrap();
    let pid = child.id() as i64;
    let born = (0..100).find_map(|_| started(pid)); // it may be gone before it is asked about
    for _ in 0..200 {
        if process(pid) == Proc::Gone {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    assert!(process(pid) == Proc::Gone && alive(pid) && !alive_as(pid, born.or(Some(1))) && !alive_as(pid, None), "ended, not collected");
    child.wait().unwrap();
    assert!(!alive(pid));
}

/// what a process was started with in its environment is handed on to everything it starts, wherever that ends up
#[test]
fn processes_are_found_by_what_they_carry_in_their_environment() {
    use std::io::BufRead;
    let mark = format!("kfk-test-{}-{}", std::process::id(), now() as i64);
    // A process that starts another in a session of its own, which starts a third: a program that comes with the
    // system. The first ends. The second is nobody's child now and in no group of the first, and still carries
    // what the first was given: it is found by that. The third is found as something the second started; whether
    // it is found by the mark too depends on the system (macOS with its protection on shows nobody the environment
    // of its own programs) and on the moment (until it has become `sleep` it is still a copy of the second).
    let script = "import os, sys, time\nif os.fork() == 0:\n    os.setsid()\n    if os.fork() == 0:\n        os.execv('/bin/sleep', ['sleep', '60'])\n    print(os.getpid(), flush=True)\n    time.sleep(60)\n";
    let mut first = std::process::Command::new("python3").args(["-c", script]).env("KFK_TEST_MARK", &mark).stdout(std::process::Stdio::piped()).spawn().unwrap();
    let mut line = String::new();
    std::io::BufReader::new(first.stdout.take().unwrap()).read_line(&mut line).unwrap();
    first.wait().unwrap();
    let second: i64 = line.trim().parse().unwrap();
    let began = std::time::Instant::now();
    let found: Vec<_> = carrying("KFK_TEST_MARK").into_iter().filter(|c| c.2 == mark).collect();
    assert!(found.contains(&(second, started(second).unwrap(), mark.clone())), "found by the mark alone: {found:?}");
    assert!(began.elapsed() < std::time::Duration::from_secs(20), "every process on the machine was asked in {:?}", began.elapsed());
    assert!(carrying("KFK_NO_SUCH_VARIABLE_ANYWHERE").is_empty());
    let third = below(second);
    assert!(third.len() == 1 && third[0].0 != second && started(third[0].0) == Some(third[0].1), "what it started: {third:?}");
    assert!(found.iter().all(|c| c.0 == second || c.0 == third[0].0), "and nothing else carries the mark: {found:?}");
    assert!(below(third[0].0).is_empty() && below(0).is_empty() && !below(std::process::id() as i64).iter().any(|c| c.0 == second), "nothing below the last; not ours any more");
    found.iter().map(|c| c.0).chain(third.iter().map(|c| c.0)).for_each(|p| unsafe { libc::kill(p as i32, libc::SIGKILL); });
    // the same reading, on a listing as `ps` gives it: a process id, the command line, then the environment
    let listing = "  101 /bin/sleep 60 HOME=/x KFK_TEST_MARK=abc TERM=dumb\n 2202 claude -p PATH=/bin\n33 sh -c x KFK_TEST_MARK=\nnot a process KFK_TEST_MARK=zzz\n   44 last KFK_TEST_MARK=end";
    assert_eq!(carried(listing, "KFK_TEST_MARK"), [(101, "abc".to_string()), (33, String::new()), (44, "end".to_string())]);
    assert!(carried(listing, "MARK").is_empty() && carried("", "KFK_TEST_MARK").is_empty(), "the whole name, and nothing from nothing");
}
