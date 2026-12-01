mod common;
use common::*;

#[test]
fn env_is_scrubbed() {
    let _g = env_lock();
    std::env::set_var("CLAUDE_CODE_OAUTH_TOKEN", "leak");
    std::env::set_var("KFK_SEAT", "cos");
    let e = clean_env(Some("tok"), &[("X", "1".into())]);
    std::env::remove_var("CLAUDE_CODE_OAUTH_TOKEN");
    std::env::remove_var("KFK_SEAT");
    assert_eq!(e.iter().filter(|(k, _)| k == "CLAUDE_CODE_OAUTH_TOKEN").map(|(_, v)| v.as_str()).collect::<Vec<_>>(), ["tok"]);
    assert!(!e.iter().any(|(k, _)| k == "KFK_SEAT") && e.iter().any(|(k, v)| k == "X" && v == "1"));
    assert!(!clean_env(None, &[]).iter().any(|(k, _)| k == "CLAUDE_CODE_OAUTH_TOKEN"));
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
