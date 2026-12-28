//! A stand-in for a tmux whose server hangs, and goes on again. It has a process of its own: what kfk remembers of the
//! silence, and the PATH, are the process's.
use kfk_diwan::*;
use kfk_store::Store;
use kfk_token::FileVault;
use std::os::unix::fs::PermissionsExt;
use std::time::{Duration, Instant};

/// It notes what it is asked, and answers once `hangs` is gone. Every window is there.
const TMUX: &str = r#"#!/bin/bash
cd "$(dirname "$0")" || exit 9
echo "$1" >> asked
while [ -e hangs ]; do sleep 0.05; done
"#;

#[test]
fn one_question_waits_for_a_tmux_that_hangs_and_what_it_opens_then_is_given_time() {
    let s = Store::temp();
    let bin = std::path::PathBuf::from(&s.kh).join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::write(bin.join("tmux"), TMUX).unwrap();
    std::fs::set_permissions(bin.join("tmux"), std::fs::Permissions::from_mode(0o755)).unwrap();
    std::env::set_var("PATH", format!("{}:/usr/bin:/bin", bin.display()));
    std::env::remove_var("KFK_TMUX_SOCKET");
    let asked = || std::fs::read_to_string(bin.join("asked")).unwrap_or_default().lines().map(String::from).collect::<Vec<_>>();
    let hangs = |yes: bool| if yes { std::fs::write(bin.join("hangs"), "").unwrap() } else { std::fs::remove_file(bin.join("hangs")).unwrap() };
    let late = || There::Unasked("tmux did not answer within 10s".into());
    assert_eq!((session_there(&s), just_back()), (There::Yes, false));

    // the first question has its ten seconds; it goes on waiting, and no other is sent while it does
    hangs(true);
    let began = Instant::now();
    assert_eq!(session_there(&s), late());
    assert!(began.elapsed() >= Duration::from_secs(10), "{:?}", began.elapsed());
    let began = Instant::now();
    assert_eq!((session_there(&s), window_there(&s, "cos")), (late(), late()));
    assert!(answers(&s).unwrap_err().to_string() == "tmux did not answer within 10s" && capture(&s, "cos").is_err());
    assert!(began.elapsed() < Duration::from_secs(2), "{:?}", began.elapsed());
    assert_eq!(asked(), ["has-session"; 2]);

    // it is told by that question that tmux goes on, at the next one that is asked
    hangs(false);
    let began = Instant::now();
    while session_there(&s) != There::Yes {
        assert!(began.elapsed() < Duration::from_secs(5));
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(just_back());

    // A node that was to start when tmux fell silent, minutes ago: its window comes up only now, and no process is on
    // record yet. It is not started a second time over that.
    s.put_seat("cos", "cos", "opus", "high").unwrap();
    s.c.execute("update seats set state='up', pid=null, since=1 where seat='cos'", []).unwrap();
    let vault = FileVault(format!("{}/tok.json", s.kh));
    let acts = round(&s, &vault).unwrap();
    assert!(!acts.iter().any(|a| a.contains("cos")) && !asked().iter().any(|a| a == "respawn-window"), "{acts:?} {:?}", asked());

    // a command that ends takes the question that still waits with it
    hangs(true);
    assert_eq!(session_there(&s), late());
    let waiting = || std::process::Command::new("/usr/bin/pgrep").args(["-f", &bin.join("tmux").to_string_lossy()]).env("LC_ALL", "C").output().unwrap().status.success();
    assert!(waiting());
    hang_up();
    assert!(!waiting());
    hangs(false);
}
