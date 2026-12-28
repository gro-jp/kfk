use kfk_util::*;


#[test]
fn ktok_scales() {
    assert_eq!(ktok(999), "999");
    assert_eq!(ktok(1500), "1k");
    assert_eq!(ktok(2_500_000), "2.5M");
}

#[test]
fn amounts_are_said_in_dollars_and_cents() {
    assert_eq!([0.0, 0.004, 0.5, 4.1, 20.0, 19.999].map(dollars), ["$0", "under $0.01", "$0.50", "$4.10", "$20", "$20.00"]);
}

#[test]
fn a_word_of_a_command_is_quoted_where_a_shell_would_not_take_it_as_it_is() {
    for (word, shown) in [("/code/my-app/v1.2_b", "/code/my-app/v1.2_b"), ("/Volumes/My Code", "'/Volumes/My Code'"), ("it's", "'it'\\''s'"), ("$HOME", "'$HOME'"), ("", "''")] {
        assert_eq!(kfk_util::word(word), shown);
    }
}

#[test]
fn ago_units() {
    assert_eq!([0.0, 0.004, 0.5, 4.1, 20.0, 19.999].map(dollars), ["$0", "under $0.01", "$0.50", "$4.10", "$20", "$20.00"]);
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
fn the_next_free_slot_is_the_lowest_without_an_account() {
    let none = |_: i64| false;
    assert_eq!(next_free(&[], &none), (Some(0), vec![]));
    assert_eq!(next_free(&[0, 1, 2], &none), (Some(3), vec![]));
    // a gap is filled before the pool grows, in whatever order the accounts are given
    assert_eq!(next_free(&[3, 0, 2], &none), (Some(1), vec![]));
    assert_eq!(next_free(&[1, 2], &none), (Some(0), vec![]));
}

#[test]
fn a_slot_that_holds_a_token_without_an_account_is_passed_over_not_written_over() {
    let kept = |s: i64| s == 1 || s == 2;
    assert_eq!(next_free(&[0], &kept), (Some(3), vec![1, 2]));
    // only slots without an account are asked about: an account's own token says nothing new
    let asked = std::cell::RefCell::new(vec![]);
    let (slot, passed) = next_free(&[0, 2], &|s| {
        asked.borrow_mut().push(s);
        s == 1
    });
    assert_eq!((slot, passed, asked.into_inner()), (Some(3), vec![1], vec![1, 3]));
}

#[test]
fn when_every_slot_is_in_use_none_is_free() {
    let all: Vec<i64> = (0..=LAST_SLOT).collect();
    assert_eq!(next_free(&all, &|_| false), (None, vec![]));
    // the last slot is one too
    assert_eq!(next_free(&all[..99], &|_| false), (Some(99), vec![]));
    // and slots that only hold tokens are in use as well
    assert_eq!(next_free(&all[..98], &|_| true), (None, vec![98, 99]));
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
    // one in range is said as it is asked for (September 2001, whatever the time zone): a day and a time
    assert_eq!(kfk_util::stamp(1e9, "%Y"), "2001");
    assert_eq!(kfk_util::until(Some(1e9)).len(), "Sun 10:46".len());
}

#[test]
fn a_timestamp_is_read_with_its_zone() {
    assert_eq!(kfk_util::epoch("2001-09-09T01:46:40Z"), Some(1e9));
    assert_eq!(kfk_util::epoch("2001-09-09T10:46:40.250+09:00"), Some(1e9 + 0.25));
    assert_eq!((kfk_util::epoch(""), kfk_util::epoch("10:46:40")), (None, None));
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

#[test]
fn the_machine_was_started_before_every_process_that_runs_on_it() {
    let up = booted().expect("macOS says when it was started");
    assert!(up > 0 && (up as f64) / 1e6 < now());
    assert!(started(std::process::id() as i64).unwrap() > up);
}

/// what a process started and left behind is the system's to look after
#[test]
fn a_process_whose_starter_has_ended_is_left_over() {
    let o = std::process::Command::new("/bin/sh").args(["-c", "sleep 60 > /dev/null 2>&1 & echo $!"]).output().unwrap();
    let left: i64 = String::from_utf8_lossy(&o.stdout).trim().parse().unwrap();
    let mut mine = std::process::Command::new("sleep").arg("60").spawn().unwrap();
    assert!(left_over(left) && !left_over(mine.id() as i64) && !left_over(0));
    unsafe { libc::kill(left as i32, libc::SIGKILL) };
    mine.kill().unwrap();
    mine.wait().unwrap();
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
    // another user's process: whatever kfk recorded under that id, it is not that (to root there is no such thing)
    if unsafe { libc::getuid() } != 0 {
        assert_eq!(process(1), Proc::Others);
        assert!(started(1).is_none() && !alive_as(1, Some(at)) && !alive_as(1, None) && alive(1));
    }
    assert_eq!((process(i64::MAX), below(i64::MAX).len()), (Proc::Gone, 0), "an id that no process can have");
    assert!(grouped(i64::MAX).is_empty() && grouped(0).is_empty() && grouped(1).is_empty(), "nor a group");
    // A process group's members are found by the group, also one whose starter has ended (nothing is below
    // anything of ours then): a shell that leads a group puts a process in the background and ends.
    let mut shell = std::os::unix::process::CommandExt::process_group(std::process::Command::new("bash").args(["-c", "sleep 30 > /dev/null & echo $!"]), 0).stdout(std::process::Stdio::piped()).spawn().unwrap();
    let (group, mut said) = (shell.id() as i64, String::new());
    std::io::Read::read_to_string(&mut shell.stdout.take().unwrap(), &mut said).unwrap();
    shell.wait().unwrap();
    let left: i64 = said.trim().parse().unwrap();
    assert_eq!(grouped(group), [(left, started(left).unwrap())], "the one it left, with its start");
    assert!(!below(std::process::id() as i64).iter().any(|c| c.0 == left), "which is nobody's below us");
    unsafe { libc::kill(left as i32, libc::SIGKILL) };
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
    let found: Vec<Carrier> = carrying("KFK_TEST_MARK").expect("ps").into_iter().filter(|c| c.value == mark).collect();
    let it = found.iter().find(|c| c.pid == second).unwrap_or_else(|| panic!("found by the mark alone: {found:?}"));
    assert!(it.start == started(second).unwrap() && it.command.to_lowercase().contains("python") && it.command.len() <= 200, "{it:?}");
    assert!(began.elapsed() < std::time::Duration::from_secs(40), "every process on the machine was asked in {:?}", began.elapsed());
    assert_eq!(carrying("KFK_NO_SUCH_VARIABLE_ANYWHERE"), Some(vec![]));
    let third = below(second);
    assert!(third.len() == 1 && third[0].0 != second && started(third[0].0) == Some(third[0].1), "what it started: {third:?}");
    assert!(found.iter().all(|c| c.pid == second || c.pid == third[0].0), "and nothing else carries the mark: {found:?}");
    assert!(below(third[0].0).is_empty() && below(0).is_empty() && !below(std::process::id() as i64).iter().any(|c| c.0 == second), "nothing below the last; not ours any more");
    found.iter().map(|c| c.pid).chain(third.iter().map(|c| c.0)).for_each(|p| unsafe { libc::kill(p as i32, libc::SIGKILL); });
    // The same reading, on listings as `ps` gives them: one of command lines alone, one with the environment after
    // each command line. A variable is one that stands in the environment: the same text in an argument is not.
    let plain = "  101 /bin/tool --flag\n 2202 claude -p\n33 sh -c x\n   44 grep KFK_TEST_MARK=inarg\n 55 env KFK_TEST_MARK=inarg sleep 9\n 66 long-gone\n";
    let with_env = "  101 /bin/tool --flag HOME=/x KFK_TEST_MARK=abc TERM=dumb\n 2202 claude -p PATH=/bin\n33 sh -c x KFK_TEST_MARK=\n   44 grep KFK_TEST_MARK=inarg PATH=/bin\n 55 env KFK_TEST_MARK=inarg sleep 9 A=1 KFK_TEST_MARK=real\n 66 another process by now KFK_TEST_MARK=late\n 77 new KFK_TEST_MARK=unlisted\nnot a process KFK_TEST_MARK=zzz\n";
    assert_eq!(carried(plain, with_env, "KFK_TEST_MARK"), [(101, "abc".to_string(), "/bin/tool --flag".to_string()), (33, String::new(), "sh -c x".to_string()), (55, "real".to_string(), "env KFK_TEST_MARK=inarg sleep 9".to_string())]);
    assert!(carried(plain, with_env, "MARK").is_empty() && carried("", "", "KFK_TEST_MARK").is_empty(), "the whole name, and nothing from nothing");
    let long = format!("9 {}", "x".repeat(500));
    assert_eq!(carried(&long, &format!("{long} V=1"), "V")[0].2.len(), 200, "of a long command line, the start");
}

/// asking another program is given a time limit; what it said counts only if it ended well and in time
#[test]
fn a_program_that_is_asked_has_to_answer_well_and_in_time() {
    assert_eq!(listed("/bin/echo", &["one", "two"], 5).as_deref(), Some("one two\n"));
    assert_eq!(listed("/usr/bin/false", &[], 5), None, "it ended badly");
    assert_eq!(listed("/no/such/program", &[], 5), None, "it did not start");
    let began = std::time::Instant::now();
    assert_eq!(listed("/bin/sh", &["-c", "echo half; sleep 6"], 1), None, "it took too long: what it had said is not used");
    assert!(began.elapsed() < std::time::Duration::from_secs(5), "{:?}", began.elapsed());
    // it ended well and at once, and left something behind that holds its output open: that is not waited for
    let began = std::time::Instant::now();
    assert_eq!(listed("/bin/sh", &["-c", "sleep 6 & echo said"], 5), None);
    assert!(began.elapsed() < std::time::Duration::from_secs(5), "{:?}", began.elapsed());
    // a command that is made already is asked the same way, with what it was given: here a variable of its own
    let mut made = std::process::Command::new("/bin/sh");
    made.args(["-c", "echo $KFK_ASKED; echo aside >&2"]).env("KFK_ASKED", "heard").stderr(std::process::Stdio::null());
    assert_eq!(said(&mut made, 5).as_deref(), Some("heard\n"));
}

/// what a command says is read as it comes, however much it is, and one that does not end in time gives no answer
#[test]
fn a_command_with_a_limit_ends_or_gives_no_answer() {
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};
    let sh = |script: &str, limit: u64| heard(Command::new("/bin/sh").args(["-c", script]).stderr(Stdio::piped()), Duration::from_secs(limit));
    let both = sh("echo one; echo two >&2; exit 3", 5).unwrap().unwrap();
    assert_eq!((both.status.code(), both.out.as_slice(), both.err.as_slice(), both.whole), (Some(3), &b"one\n"[..], &b"two\n"[..], true));
    let much = sh("head -c 300000 /dev/zero; head -c 300000 /dev/zero >&2", 10).unwrap().unwrap();
    assert_eq!((much.out.len(), much.err.len(), much.whole), (300_000, 300_000, true), "more than a pipe holds");
    // it does not end, and another process holds its output open: neither is waited for, and it is the caller's to end
    let began = Instant::now();
    let mut late = sh("sleep 6 & echo half; sleep 7", 1).unwrap().err().unwrap();
    assert!(late.try_wait().unwrap().is_none() && late.kill().is_ok() && !late.wait().unwrap().success());
    assert!(began.elapsed() < Duration::from_secs(4), "{:?}", began.elapsed());
    let left = sh("sleep 6 & echo said", 5).unwrap().unwrap();
    assert_eq!((left.out.as_slice(), left.whole), (&b"said\n"[..], false));
    assert_eq!(heard(&mut Command::new("/no/such/program"), Duration::from_secs(1)).map(|_| ()).unwrap_err().kind(), std::io::ErrorKind::NotFound);
}

#[test]
fn a_directory_that_is_named_is_a_path_from_the_root_however_it_is_written() {
    let at = |named: &str| abs_dir(named, Some("/work/app"), "/Users/me").unwrap();
    assert_eq!(at("/Volumes/data/x"), "/Volumes/data/x");
    assert_eq!((at("~"), at("~/data/x")), ("/Users/me".to_string(), "/Users/me/data/x".to_string()));
    assert_eq!((at("."), at("./"), at("sub"), at("./sub/x"), at("../other")), ("/work/app/.".into(), "/work/app/./".into(), "/work/app/sub".into(), "/work/app/./sub/x".into(), "/work/app/../other".into()));
    assert_eq!(at("  ~/data  "), "/Users/me/data");
    // only a tilde of its own is the home: `~name` is a directory of that name, as it is written
    assert_eq!(at("~other/x"), "/work/app/~other/x");
    // by its words alone, for a directory that is not there to ask
    let tidy = |named: &str| tidy_path(&at(named));
    assert_eq!((tidy("."), tidy("./"), tidy("./sub/x/"), tidy("../other"), tidy("a//b/./c/..")), ("/work/app".into(), "/work/app".into(), "/work/app/sub/x".into(), "/work/other".into(), "/work/app/a/b".into()));
    assert_eq!((tidy_path("/"), tidy_path("/../.."), tidy_path("/a/../../b")), ("/".to_string(), "/".to_string(), "/b".to_string()));
}

/// `kfk up --dir ""`, or `""` typed at its question: no directory is named, wherever kfk is called. Read as a path
/// from here, it was the directory kfk was called in, where the fleet started without a question.
#[test]
fn a_name_of_blanks_names_no_directory() {
    let read = |named: &str, cwd: Option<&str>| abs_dir(named, cwd, "/Users/me").map_err(|e| e.to_string());
    let none = Err::<String, String>("no directory was named (the path is empty)".into());
    assert_eq!((read("", Some("/work/app")), read("  \t", Some("/work/app")), read("", None)), (none.clone(), none.clone(), none));
}

/// kfk was called in a directory that has been removed since (`mkdir d && cd d && rmdir ../d`): the system cannot
/// say where that is. Read from the root instead, `.` would be `/`, and the fleet would start there.
#[test]
fn a_path_from_a_directory_that_is_gone_is_refused_and_a_full_path_is_not() {
    let gone = |named: &str| abs_dir(named, None, "/Users/me").map_err(|e| e.to_string());
    let refused = |named: &str| Err::<String, String>(format!("{named:?} is a path from the current directory, which cannot be told (it was removed, or a directory above it cannot be read). Give a full path (/... or ~/...)"));
    assert_eq!((gone("."), gone("./x"), gone("sub/x"), gone("../other")), (refused("."), refused("./x"), refused("sub/x"), refused("../other")));
    // as it is named, without the spaces around it; `~name` is a directory of that name, so it is one from here too
    assert_eq!((gone("  ./x \n"), gone("~other/x")), (refused("./x"), refused("~other/x")));
    // a path from the root and one from the home need no directory to start in
    assert_eq!((gone("/Volumes/data/x"), gone("~"), gone(" ~/data/x ")), (Ok("/Volumes/data/x".into()), Ok("/Users/me".into()), Ok("/Users/me/data/x".into())));
}

#[test]
fn a_path_that_is_typed_at_a_question_is_read_as_a_shell_would_have_read_it() {
    assert_eq!(typed_path("  /Volumes/data/x \n"), "/Volumes/data/x");
    assert_eq!(typed_path("/Volumes/my\\ data/a\\(1\\)"), "/Volumes/my data/a(1)");
    assert_eq!((typed_path("\"/Volumes/my data\""), typed_path("'~/my data'")), ("/Volumes/my data".to_string(), "~/my data".to_string()));
    // inside quotes a backslash is a backslash; one quote alone is part of the name; a last backslash stays
    assert_eq!((typed_path("'/a\\ b'"), typed_path("/it's"), typed_path("/a\\")), ("/a\\ b".to_string(), "/it's".to_string(), "/a\\".to_string()));
    assert_eq!(typed_path(""), "");
}

/// A directory is only offered to be made where one can be made: the nearest thing that is there decides.
#[test]
fn a_directory_can_be_made_where_the_nearest_thing_that_is_there_is_a_directory() {
    // what there is: two directories, a file, and a link that leads nowhere
    let at = |p: &str| match p {
        "/" | "/work" | "/work/repos" => Some(true),
        "/work/notes.txt" | "/work/dangling" => Some(false),
        _ => None,
    };
    // in a directory, however deep the path goes on from it
    assert!(can_be_made("/work/new", &at) && can_be_made("/work/repos/a/b/c", &at) && can_be_made("/fresh", &at));
    // not under a file, and not at or under a link that leads nowhere
    assert!(!can_be_made("/work/notes.txt/x", &at) && !can_be_made("/work/notes.txt/x/y", &at));
    assert!(!can_be_made("/work/dangling", &at) && !can_be_made("/work/dangling/x", &at));
    // nor where nothing is there at all (a path that does not start at the root has no root to be made from)
    assert!(!can_be_made("x/y", &|_| None) && !can_be_made("", &at));
}

#[test]
fn what_up_offers_when_it_has_no_directory_to_start_in() {
    use DirOffer::*;
    let offers = |wanted, default, here| dir_offers(wanted, default, here).into_iter().map(|(o, p)| (o, p.leak() as &str)).collect::<Vec<_>>();
    // the first start: nothing is saved and nothing was asked for
    assert_eq!(offers(None, None, Some("/here")), [(Here, "/here")]);
    // --dir names a directory that is not there: the default, here, and making it
    assert_eq!(offers(Some(("/x/y", false)), Some("/def"), Some("/here")), [(Default, "/def"), (Here, "/here"), (Create, "/x/y")]);
    // the saved default is gone (so no default is given): here, and making it again
    assert_eq!(offers(Some(("/def", false)), None, Some("/here")), [(Here, "/here"), (Create, "/def")]);
    // a file is at the path: it cannot be made
    assert_eq!(offers(Some(("/x/file", true)), Some("/def"), Some("/here")), [(Default, "/def"), (Here, "/here")]);
    // a directory is offered once: the default that is also here
    assert_eq!(offers(Some(("/x/y", false)), Some("/here"), Some("/here")), [(Default, "/here"), (Create, "/x/y")]);
    // kfk was called in a directory that is gone, and a file is in the way: only a path can be typed
    assert_eq!(offers(Some(("/x/file", true)), None, None), []);
}

#[test]
fn the_answer_to_the_question_of_up_is_a_number_or_a_path() {
    use DirAnswer::*;
    assert_eq!((dir_answer("1\n", 3), dir_answer(" 3 ", 3)), (Offer(0), Offer(2)));
    assert_eq!((dir_answer("0", 3), dir_answer("4", 3), dir_answer("1", 0)), (NoSuch("0".into()), NoSuch("4".into()), NoSuch("1".into())));
    assert_eq!(dir_answer("99999999999999999999999999", 3), NoSuch("99999999999999999999999999".into()));
    assert_eq!((dir_answer("\n", 3), dir_answer("   ", 3)), (Nothing, Nothing));
    assert_eq!((dir_answer("~/code/app\n", 3), dir_answer("./7", 3), dir_answer("/my\\ data", 0)), (Path("~/code/app".into()), Path("./7".into()), Path("/my data".into())));
}

#[test]
fn the_time_a_limit_resets_is_read_from_the_words_on_a_screen() {
    let local = |s: &str| chrono::TimeZone::from_local_datetime(&chrono::Local, &chrono::NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M").unwrap()).earliest().unwrap().timestamp() as f64;
    let read = |now: &str, said: &str| kfk_util::reset_at(said, local(now)).map(|t| kfk_util::stamp(t, "%Y-%m-%d %H:%M"));
    for (now, said, at) in [
        // (as Claude Code 2.1.358 writes them)
        ("2026-12-28 11:24", "1:24pm (Asia/Tokyo)", "2026-12-28 13:24"),
        ("2026-12-28 11:24", "1:24pm", "2026-12-28 13:24"),
        ("2026-12-28 11:24", "Dec 30 at 6:57pm (Asia/Tokyo)", "2026-12-30 18:57"),
        ("2026-12-28 11:24", "Jan 3, 2027 at 6:18am (Asia/Tokyo)", "2027-01-03 06:18"),
        ("2026-12-08 09:00", "Dec 9 at 6pm (Asia/Tokyo). Switch to another model to continue.", "2026-12-09 18:00"),
        // no date: the next such time; no year: the next such day
        ("2026-12-28 22:00", "3am", "2026-12-29 03:00"),
        ("2026-12-28 22:00", "12am", "2026-12-29 00:00"),
        ("2026-12-28 09:00", "12pm", "2026-12-28 12:00"),
        ("2026-12-28 22:00", "Jan 2 at 6pm", "2027-01-02 18:00"),
    ] {
        assert_eq!(read(now, said).as_deref(), Some(at), "{said}, read at {now}");
    }
    // one that has just passed, or is over, one too far away for any window, and what is no time at all
    for (now, said) in [
        ("2026-12-28 13:25", "1:24pm (Asia/Tokyo)"),
        ("2026-12-28 11:24", "Dec 9 at 6pm"),
        ("2026-12-28 11:24", "Dec 27, 2026 at 6pm"),
        ("2026-12-28 11:24", "Jan 20, 2027 at 6pm"),
        ("2026-12-28 11:24", "Dec 30"),
        ("2026-12-28 11:24", "Dec 30 at"),
        ("2026-12-28 11:24", "Feb 30 at 6pm"),
        ("2026-12-28 11:24", "Dec 30, next at 6pm"),
        ("2026-12-28 11:24", "on Wed Dec 30 at 6pm"),
        ("2026-12-28 11:24", "13pm"),
        ("2026-12-28 11:24", "soon"),
        ("2026-12-28 11:24", "m"),
        ("2026-12-28 11:24", "時m"),
        ("2026-12-28 11:24", ""),
    ] {
        assert_eq!(read(now, said), None, "{said}, read at {now}");
    }
}
