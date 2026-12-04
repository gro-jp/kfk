mod common;
use common::*;

/// What looks wrong with a spec or a check is said when it is written; what is fine is not; nothing is run.
#[test]
fn doubts_about_a_check_are_said_and_nothing_is_run() {
    let has = |spec: &str, chk: &str, what: &str| doubts(spec, chk).iter().any(|d| d.contains(what));
    assert!(has("TBD", "true", "placeholder") && has("x", " todo ", "placeholder") && has("x", "...", "placeholder"));
    assert!(has("x", "false", "always fails") && has("x", "exit 1", "always fails"));
    assert!(has("x", "gh pr checks 7 --watch", "a check looks once and ends") && has("x", "gh run watch 9", "a check looks once and ends"));
    assert!(has("x", "gh pr merge 7 --squash --delete-branch", "deletes the branch") && has("x", "gh pr merge 7 -d", "deletes the branch"));
    assert!(has("x", "if then fi", "bash cannot parse its check (") && has("x", "if then fi", "shopt"));
    // fine: words in a check, a local server, extended patterns bash reads only once they are on, an empty draft
    assert!(has("x", "npm test -- --watch", "a check looks once and ends") && has("x", "make && gh pr merge 7 --squash -d; true", "deletes the branch"));
    for chk in ["npm test -- --watchAll=false", "gh pr merge --auto --squash; test -d dist", "! grep -rq TODO src", "cargo test todo_filter", "curl -fsS http://127.0.0.1:8080/ready", "true", "", "gh pr view 7 --json state -q .state | grep -qx MERGED"] {
        assert!(doubts("the change, in full", chk).is_empty(), "{chk}: {:?}", doubts("x", chk));
    }
    let s = Store::temp();
    let ran = format!("{}/ran", s.kh);
    doubts("x", &format!("touch {ran}"));
    assert!(!std::path::Path::new(&ran).exists());
}
