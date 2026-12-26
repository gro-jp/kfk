mod common;
use common::*;
use std::process::Command;
use std::os::unix::process::CommandExt;

#[test]
fn a_group_that_ignores_term_is_killed() {
    let mut p = Command::new("bash").args(["-c", "trap '' TERM; sleep 60 & wait"]).process_group(0).spawn().unwrap();
    std::thread::sleep(std::time::Duration::from_millis(300));
    let t = std::time::Instant::now();
    kill_group(&mut p, 1);
    assert!(p.try_wait().unwrap().is_some());
    assert!(t.elapsed().as_secs() < 5);
    let mut q = Command::new("sleep").arg("60").process_group(0).spawn().unwrap();
    kill_group(&mut q, 5); // stops at TERM
    assert!(q.try_wait().unwrap().is_some());
    assert_eq!(wait_timeout(&mut Command::new("true").spawn().unwrap(), 5), Some(0));
    // one that has ended already and was not collected: there is nothing to stop, and it is collected at once
    let mut r = Command::new("true").spawn().unwrap();
    for _ in 0..200 {
        if kfk_util::process(r.id() as i64) == kfk_util::Proc::Gone {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    let t = std::time::Instant::now();
    kill_group(&mut r, 5);
    assert!(r.try_wait().unwrap().is_some() && t.elapsed().as_secs() < 2);
}

/// A kfk that is started in the background is told what file it is started from, as that file was just before: a
/// loop goes by it when it looks whether another kfk was installed since (`started_as`). The child here is this
/// test binary, running this test: it says what it was told, and that is all it does.
#[test]
fn a_detached_child_is_told_what_file_it_was_started_from() {
    if std::env::var("KFK_TEST_SAYS_WHAT_IT_WAS_TOLD").is_ok() {
        println!("told {}", std::env::var(STARTED_AS).unwrap_or_default());
        return;
    }
    let s = Store::temp();
    let me = seen(&std::env::current_exe().unwrap()).unwrap();
    std::env::set_var("KFK_TEST_SAYS_WHAT_IT_WAS_TOLD", "1");
    let child = spawn_detached(&s.kh, &["--exact".into(), "a_detached_child_is_told_what_file_it_was_started_from".into(), "--nocapture".into()], "told");
    std::env::remove_var("KFK_TEST_SAYS_WHAT_IT_WAS_TOLD");
    assert!(child.unwrap().wait().unwrap().success());
    let said = fs::read_to_string(format!("{}/log/told.log", s.kh)).unwrap();
    assert!(said.contains(&format!("told {}\n", me.told())), "{said}");
}

#[test]
fn a_detached_child_logs_under_the_home() {
    let s = Store::temp();
    let mut c = spawn_detached(&s.kh, &["--list".into()], "self").unwrap(); // this test binary, listing its tests
    assert!(c.wait().unwrap().success());
    assert!(fs::read_to_string(format!("{}/log/self.log", s.kh)).unwrap().contains("a_detached_child_logs_under_the_home"));
}
