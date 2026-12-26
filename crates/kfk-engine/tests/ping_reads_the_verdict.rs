mod common;
use common::*;

#[test]
fn ping_reads_the_verdict() {
    let _g = env_lock();
    let s = Store::temp();
    // (what Claude Code 2.1.358 prints for a session that was given nothing it can sign in with, and for a helper
    // that gives no key)
    fs::write(format!("{}/not-signed-in", s.kh), include_str!("../../kfk-stream/tests/recorded/key-under-the-tokens-name.jsonl")).unwrap();
    fs::write(format!("{}/no-key", s.kh), include_str!("../../kfk-stream/tests/recorded/helper-fails.jsonl")).unwrap();
    let body = r#"if [ "$CLAUDE_CODE_OAUTH_TOKEN" = bad ]; then echo 'API Error: 401 OAuth access token is invalid'; exit 1; fi
case "$CLAUDE_CODE_OAUTH_TOKEN" in not-signed-in|no-key) cat "KH/$CLAUDE_CODE_OAUTH_TOKEN"; exit 1 ;; esac
[ -n "$CLAUDE_CODE_OAUTH_TOKEN" ] && [ -z "$CLAUDE_CONFIG_DIR" ] && exit 9
echo '{"type":"result","is_error":false,"result":"OK","usage":{}}'"#;
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, &body.replace("KH", &s.kh)));
    assert_eq!(ping(Some("good")).0, 0);
    assert_eq!(ping(Some("bad")).0, 1);
    assert_eq!(ping(None).0, 0);
    // refused in words that name no token: known by what the lines report; an error of another kind is not auth
    let (rc, o) = ping(Some("not-signed-in"));
    assert_eq!((rc, o.text.as_str(), o.api_error.as_str(), o.api_status), (1, "Not logged in · Please run /login", "authentication_failed", 401));
    assert_eq!(ping(Some("no-key")).0, 2);
}
