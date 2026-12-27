mod common;
use common::*;

#[test]
fn env_is_scrubbed() {
    let _g = env_lock();
    std::env::set_var("CLAUDE_CODE_OAUTH_TOKEN", "leak");
    std::env::set_var("KFK_SEAT", "cos");
    // (a key or a gateway's token in the caller's shell would be used before the account kfk hands over)
    let _w = with(&[("ANTHROPIC_API_KEY", "a key of the caller"), ("ANTHROPIC_AUTH_TOKEN", "a token of the caller"), ("CLAUDE_CODE_ENTRYPOINT", "cli")]);
    // (what a kfk in the background was told about its own binary is that kfk's, and no agent's)
    std::env::set_var(STARTED_AS, "1:2:3:4:5");
    let e = clean_env(Some(&given("tok")), &[("X", "1".into())]);
    std::env::remove_var(STARTED_AS);
    assert_eq!(e.iter().filter(|(k, _)| k == "CLAUDE_CODE_OAUTH_TOKEN").map(|(_, v)| v.as_str()).collect::<Vec<_>>(), ["tok"]);
    assert!(!e.iter().any(|(k, _)| k == "KFK_SEAT" || k == STARTED_AS) && e.iter().any(|(k, v)| k == "X" && v == "1"));
    assert!(!clean_env(None, &[]).iter().any(|(k, _)| k == "CLAUDE_CODE_OAUTH_TOKEN"));
    assert!(!e.iter().any(|(k, _)| ["ANTHROPIC_API_KEY", "ANTHROPIC_AUTH_TOKEN", "CLAUDE_CODE_ENTRYPOINT"].contains(&k.as_str())));
    assert!(of_the_caller("CLAUDE_CODE_OAUTH_TOKEN") && !of_the_caller("CLAUDE_CONFIG_DIR") && !of_the_caller("ANTHROPIC_BASE_URL"));
}

/// What the shell that started the fleet holds for Claude (an API key, a gateway's token, the token and the settings
/// of a session of its own) reaches neither the agent nor the task's check. The agent runs on the account kfk chose;
/// the check, a command that an orchestrator wrote, is handed none of it, and keeps what it is promised: its task,
/// the directory it runs in and, in an attempt, the attempt's mark.
#[test]
fn what_the_caller_holds_for_claude_reaches_neither_the_agent_nor_the_check() {
    let _g = env_lock();
    let s = Store::temp();
    let r = repo(&s);
    let _w = with(&[("ANTHROPIC_API_KEY", "a-key-of-the-caller"), ("ANTHROPIC_AUTH_TOKEN", "a-token-of-the-caller"), ("CLAUDE_CODE_OAUTH_TOKEN", "the-token-of-the-caller"), ("CLAUDE_CODE_ENTRYPOINT", "of-the-caller"), ("KEPT_BY_BOTH", "1")]);
    let seen = "env | grep -c 'of-the-caller$'";
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, &format!("{seen} > agent.txt; echo \"$KEPT_BY_BOTH\" >> agent.txt\n{DONE}")));
    let kept = "echo \"${KFK_TASK:+task} ${KFK_DIR:+dir} ${KFK_ATTEMPT:+mark}\"";
    let t = task(&s, "started from a shell that holds a key", "x", &format!("{seen} > check.txt; echo \"$KEPT_BY_BOTH\" >> check.txt; {kept} >> check.txt; true"), &r);
    assert!(s.claim(t.id, me()).unwrap());
    run_task(&s, t.id).unwrap();
    let read = |file: &str| fs::read_to_string(format!("{}/{file}", wt(&s, &t))).unwrap();
    assert_eq!((read("agent.txt").as_str(), read("check.txt").as_str()), ("0\n1\n", "0\n1\ntask dir mark\n"));
    // (And the check that `kfk task done` runs by hand, outside an attempt, is handed the same, and has no mark. The
    // attempt's check left its words in the same file: that is taken away first, so that what is read next is what
    // the check by hand wrote.)
    fs::remove_file(format!("{}/check.txt", wt(&s, &t))).unwrap();
    let log = format!("{}/by-hand.log", s.kh);
    assert_eq!(check(&s, &s.task(t.id).unwrap(), &wt(&s, &t), &log).unwrap(), 0);
    assert_eq!(read("check.txt"), "0\n1\ntask dir \n");
}

/// A kfk that was started from inside a git hook has variables that point git at that repository, whatever directory
/// it runs in. Neither the agent nor the check gets them: both work in the task's own worktree.
#[test]
fn what_points_git_at_another_repository_is_not_handed_on() {
    let _g = env_lock();
    let s = Store::temp();
    let r = repo(&s);
    let hooked = format!("{}/hooked", s.kh);
    assert!(git(&s.kh, &["init", "-q", &hooked]).0);
    let _w = with(&[("GIT_DIR", &format!("{hooked}/.git")), ("GIT_WORK_TREE", &hooked), ("GIT_INDEX_FILE", &format!("{hooked}/.git/index")), ("GIT_COMMON_DIR", &format!("{hooked}/.git")), ("GIT_OBJECT_DIRECTORY", &format!("{hooked}/.git/objects"))]);
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, &format!("git rev-parse --show-toplevel > agent.txt; env | grep -c '^GIT_[DWIO]' >> agent.txt\n{DONE}")));
    let t = task(&s, "started from a hook", "x", "git rev-parse --show-toplevel > check.txt; env | grep -c '^GIT_[DWIO]' >> check.txt; true", &r);
    assert!(s.claim(t.id, me()).unwrap());
    run_task(&s, t.id).unwrap();
    let at = fs::canonicalize(wt(&s, &t)).unwrap();
    for file in ["agent.txt", "check.txt"] {
        assert_eq!(fs::read_to_string(at.join(file)).unwrap(), format!("{}\n0\n", at.display()), "{file}");
    }
}

/// What the tests rely on: while the guard is held there is no real Claude to be started, and git is pointed at nothing;
/// and when it is dropped everything is what it was, whatever a test set.
#[test]
fn the_guard_puts_everything_back() {
    let _outer = ENV.lock().unwrap_or_else(|p| p.into_inner());
    let names = ["KFK_CLAUDE", "GIT_DIR", "GIT_TEMPLATE_DIR", "KFK_SEAT", "PATH", "GIT_TRACE"];
    let now = || names.map(|n| std::env::var(n).ok());
    std::env::set_var("GIT_TEMPLATE_DIR", "/nonexistent/was");
    std::env::set_var("KFK_CLAUDE", "/nonexistent/was");
    let before = now();
    drop(_outer);
    let held = env_lock();
    assert_eq!((std::env::var("KFK_CLAUDE").unwrap().as_str(), std::env::var("GIT_CONFIG_GLOBAL").unwrap().as_str(), std::env::var("GIT_CONFIG_NOSYSTEM").unwrap().as_str()), ("/nonexistent/the-tests-have-no-claude", "/dev/null", "1"));
    assert!(std::env::var("GIT_TEMPLATE_DIR").is_err() && std::env::var("KFK_ATTEMPT_CMD").unwrap().contains("attempt_process"));
    for n in names {
        std::env::set_var(n, "/nonexistent/changed");
    }
    drop(held);
    let _outer = ENV.lock().unwrap_or_else(|p| p.into_inner());
    assert_eq!(now(), before);
    std::env::remove_var("GIT_TEMPLATE_DIR");
    std::env::remove_var("KFK_CLAUDE");
}
