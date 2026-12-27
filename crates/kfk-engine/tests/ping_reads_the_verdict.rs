mod common;
use common::*;

#[test]
fn ping_reads_the_verdict() {
    let _g = env_lock();
    let s = Store::temp();
    // (what Claude Code 2.1.358 prints for a key under the token's name, which it sends and the server refuses;
    // for a helper that gives no key; for a token that it does not read; and with no login at all)
    fs::write(format!("{}/refused-key", s.kh), include_str!("../../kfk-stream/tests/recorded/key-under-the-tokens-name.jsonl")).unwrap();
    fs::write(format!("{}/no-key", s.kh), include_str!("../../kfk-stream/tests/recorded/helper-fails.jsonl")).unwrap();
    fs::write(format!("{}/unread", s.kh), include_str!("../../kfk-stream/tests/recorded/bare-token-not-read.jsonl")).unwrap();
    fs::write(format!("{}/own-key", s.kh), include_str!("../../kfk-stream/tests/recorded/key-by-helper-refused.jsonl")).unwrap();
    let body = r#"if [ "$CLAUDE_CODE_OAUTH_TOKEN" = bad ]; then echo 'API Error: 401 OAuth access token is invalid'; exit 1; fi
case "$CLAUDE_CODE_OAUTH_TOKEN" in refused-key|no-key|unread|own-key) cat "KH/$CLAUDE_CODE_OAUTH_TOKEN"; exit 1 ;; esac
[ -z "$CLAUDE_CODE_OAUTH_TOKEN" ] && [ -e KH/signed-out ] && { cat KH/signed-out; exit 1; }
[ -n "$CLAUDE_CODE_OAUTH_TOKEN" ] && [ -z "$CLAUDE_CONFIG_DIR" ] && exit 9
echo '{"type":"result","is_error":false,"result":"OK","usage":{}}'"#;
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, &body.replace("KH", &s.kh)));
    assert_eq!(ping(Some(&given("good"))).0, 0);
    assert_eq!(ping(Some(&given("bad"))).0, 1);
    assert_eq!(ping(None).0, 0);
    // refused in words that name no token: known by what the lines report; an error of another kind is not auth
    let (rc, o) = ping(Some(&given("refused-key")));
    assert_eq!((rc, o.text.as_str(), o.api_error.as_str(), o.api_status), (1, "Not logged in · Please run /login", "authentication_failed", 401));
    assert_eq!(ping(Some(&given("no-key"))).0, 2);
    // A token that Claude Code did not read was refused by nobody: no request was sent, and the call says nothing
    // of the token. The same words from the login Claude Code has, with no token given: it is not signed in.
    let (rc, o) = ping(Some(&given("unread")));
    assert_eq!((rc, o.auth, o.unsent, o.api_status), (2, true, true, 0));
    // nor was the token refused where the session had a key of its own, which goes before it
    let (rc, o) = ping(Some(&given("own-key")));
    assert_eq!((rc, o.auth, o.key_source.as_str()), (2, true, "apiKeyHelper"));
    fs::write(format!("{}/signed-out", s.kh), include_str!("../../kfk-stream/tests/recorded/not-signed-in.jsonl")).unwrap();
    let (rc, o) = ping(None);
    assert_eq!((rc, o.unsent, o.text.as_str()), (1, true, "Not logged in · Please run /login"));
}
