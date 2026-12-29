mod common;
use common::*;
use std::time::{Duration, Instant};

const LONG: Duration = Duration::from_secs(60);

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
    assert_eq!(ping(Some(&given("good")), LONG).0, 0);
    assert_eq!(ping(Some(&given("bad")), LONG).0, 1);
    assert_eq!(ping(None, LONG).0, 0);
    // refused in words that name no token: known by what the lines report; an error of another kind is not auth
    let (rc, o, _) = ping(Some(&given("refused-key")), LONG);
    assert_eq!((rc, o.text.as_str(), o.api_error.as_str(), o.api_status), (1, "Not logged in · Please run /login", "authentication_failed", 401));
    assert_eq!(ping(Some(&given("no-key")), LONG).0, 2);
    // A token that Claude Code did not read was refused by nobody: no request was sent, and the call says nothing
    // of the token. The same words from the login Claude Code has, with no token given: it is not signed in.
    let (rc, o, _) = ping(Some(&given("unread")), LONG);
    assert_eq!((rc, o.auth, o.unsent, o.api_status), (2, true, true, 0));
    // nor was the token refused where the session had a key of its own, which goes before it
    let (rc, o, _) = ping(Some(&given("own-key")), LONG);
    assert_eq!((rc, o.auth, o.key_source.as_str()), (2, true, "apiKeyHelper"));
    fs::write(format!("{}/signed-out", s.kh), include_str!("../../kfk-stream/tests/recorded/not-signed-in.jsonl")).unwrap();
    let (rc, o, _) = ping(None, LONG);
    assert_eq!((rc, o.unsent, o.text.as_str()), (1, true, "Not logged in · Please run /login"));
}

#[test]
fn a_check_that_fails_says_why_and_ends_in_time() {
    let _g = env_lock();
    let s = Store::temp();
    let body = r#"case "$CLAUDE_CODE_OAUTH_TOKEN" in
silent) echo $$ > KH/pid; sleep 600 ;;
offline) echo 'API Error: Unable to connect to API (ENOTFOUND)'; exit 1 ;;
mute) exit 3 ;;
busy) echo '{"type":"result","is_error":true,"result":"API Error: 529 Overloaded","usage":{}}'; exit 1 ;;
odd) echo '{"type":"result","is_error":false,"result":"OK","usage":{}}'; exit 7 ;;
leaves) sleep 600 & echo $! > KH/pid ;;
esac
echo '{"type":"result","is_error":false,"result":"OK","usage":{}}'"#;
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, &body.replace("KH", &s.kh)));
    let said = |token: &str| { let (rc, _, why) = ping(Some(&given(token)), LONG); (rc, why) };
    assert_eq!(said("offline"), (2, "API Error: Unable to connect to API (ENOTFOUND)".into()));
    assert_eq!(said("mute"), (2, "it ended with status 3 and gave no answer".into()));
    assert_eq!(said("busy"), (2, "API Error: 529 Overloaded".into()));
    assert_eq!(said("odd"), (2, "it answered, and ended with status 7".into()));
    // one that never answers is stopped, with what it started
    let begun = Instant::now();
    let (rc, _, why) = ping(Some(&given("silent")), Duration::from_secs(1));
    assert_eq!((rc, why.as_str()), (2, "no answer in 1s"));
    assert!(begun.elapsed() < Duration::from_secs(20), "it took {:?}", begun.elapsed());
    let pid = || fs::read_to_string(format!("{}/pid", s.kh)).unwrap().trim().parse::<i64>().unwrap();
    assert!(!kfk_util::alive(pid()));
    // and what an answer leaves behind, with its output still open, is not waited for
    let begun = Instant::now();
    assert_eq!(said("leaves"), (0, String::new()));
    assert!(begun.elapsed() < Duration::from_secs(20), "it took {:?}", begun.elapsed());
    unsafe { libc::kill(pid() as i32, libc::SIGKILL) };
    // nor is there an answer where nothing can be started
    std::env::set_var("KFK_CLAUDE", "/nonexistent/claude");
    let (rc, why) = said("good");
    assert!(rc == 2 && why.starts_with("cannot start /nonexistent/claude: "), "{why}");
}
