mod common;
use common::*;
use kfk_token::{Key, IN_SESSION, KEY_PREFIX};
use kfk_usage::Said;
use std::time::Duration;

/// something of the shape of an API key (never written out: a scan for secrets would take it for one)
fn key() -> Key {
    Key::of(&format!("{KEY_PREFIX}{}0123456789abcdefghij", "k".repeat(75))).unwrap()
}
/// long enough for a fake to start and answer on a busy machine
const LONG: Duration = Duration::from_secs(120);

fn read(s: &Store, name: &str) -> String {
    fs::read_to_string(format!("{}/{name}", s.kh)).unwrap()
}

/// the call as it was measured: the small question of a token, and no MCP server
const CALL: [&str; 13] = ["-p", "Reply with the single word OK.", "--model", "haiku", "--output-format", "stream-json", "--verbose", "--system-prompt", "Reply with one word.", "--tools", "", "--no-session-persistence", "--strict-mcp-config"];
/// a Claude Code that writes down how it was started and serves the request
const SERVES: &str = r#"printf '%s\n' "$@" > KH/args; env > KH/env; pwd -P > KH/stood; ls -A "$CLAUDE_CONFIG_DIR" > KH/config
echo '{"type":"system","subtype":"init","apiKeySource":"SOURCE"}'
echo '{"type":"result","subtype":"success","is_error":false,"result":"OK","usage":{}}'"#;

/// A key that is kept nowhere yet is in the environment of the one process that is asked, and in no argument list. That
/// process has an empty configuration of its own, hands its commands no secret, and tries a refused key only once.
#[test]
fn a_key_that_is_kept_nowhere_yet_is_handed_over_in_the_environment_of_one_call() {
    let _g = env_lock();
    let s = Store::temp();
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, &SERVES.replace("KH", &s.kh).replace("SOURCE", "ANTHROPIC_API_KEY")));
    let _w = with(&[("ANTHROPIC_API_KEY", "the caller's"), ("CLAUDE_CODE_OAUTH_TOKEN", "the caller's too"), ("ANTHROPIC_DEFAULT_HAIKU_MODEL", "elsewhere.haiku"), ("ANTHROPIC_SMALL_FAST_MODEL", "elsewhere.small"), ("ANTHROPIC_CUSTOM_HEADERS", "X-Team: one\n X-Api-Key: another"), (IN_SESSION, "1")]);
    assert_eq!(ask_key(&key(), None, LONG), (Said::Ok, String::new()));
    assert_eq!(read(&s, "args").lines().collect::<Vec<_>>(), CALL);
    let env = read(&s, "env");
    let is = |name: &str| env.lines().find_map(|l| l.strip_prefix(&format!("{name}=")).map(String::from));
    assert_eq!(is("ANTHROPIC_API_KEY").as_deref(), Some(key().secret()));
    assert_eq!((is("CLAUDE_CODE_OAUTH_TOKEN"), is("CLAUDE_CODE_SUBPROCESS_ENV_SCRUB").as_deref(), is("CLAUDE_CODE_MAX_RETRIES").as_deref()), (None, Some("1"), Some("0")));
    // Nothing of the caller's puts another key or another provider's model in its place; through a gateway, which may
    // name its models itself, only the key is seen to.
    assert_eq!((is("ANTHROPIC_DEFAULT_HAIKU_MODEL"), is("ANTHROPIC_SMALL_FAST_MODEL"), is("ANTHROPIC_CUSTOM_HEADERS").as_deref(), is(IN_SESSION)), (None, None, Some("X-Team: one"), None));
    // (all that is in the directory of its configuration is what it prints itself, and it is gone afterwards)
    assert_eq!(read(&s, "config"), "kfk-answer\n");
    let stood = read(&s, "stood").trim().to_string();
    assert!(stood.contains("/kfk-ask-") && !std::path::Path::new(&stood).exists(), "{stood}");
    let _through = with(&[("ANTHROPIC_BASE_URL", "https://gate.example.com")]);
    assert_eq!(ask_key(&key(), None, LONG).0, Said::Ok);
    let env = read(&s, "env");
    for line in ["ANTHROPIC_DEFAULT_HAIKU_MODEL=elsewhere.haiku", "ANTHROPIC_SMALL_FAST_MODEL=elsewhere.small", "ANTHROPIC_CUSTOM_HEADERS=X-Team: one"] {
        assert!(env.lines().any(|l| l == line), "{line}");
    }
    assert!(!env.to_lowercase().contains("x-api-key"));
}

/// A key that is kept is asked for by Claude Code itself, through the helper: it is in no argument and no variable. An
/// answer counts only where it was this helper that was asked, as Claude Code says the same of any other.
#[test]
fn a_key_that_is_kept_is_handed_over_by_the_helper_alone() {
    let _g = env_lock();
    let s = Store::temp();
    // a kfk that hands over the key as `kfk _key` does, and Claude Code, which has it from there
    let kfk = fake(&s.kh, &format!("[ \"$1 $2\" = \"_key 3\" ] && : > \"$3\" && printf '%s' '{}'", key().secret()));
    let kfk = { let its = format!("{}/it's kfk", s.kh); fs::rename(kfk, &its).unwrap(); its };
    let claude = |then: &str| std::env::set_var("KFK_CLAUDE", fake(&s.kh, &format!("printf '%s\\n' \"$@\" > {0}/args; env > {0}/env\n{then}", s.kh)));
    let real = |answers: &str| { fs::write(format!("{}/answers", s.kh), answers).unwrap(); claude(&format!("KFK_FAKE_ANSWERS={}/answers exec {} \"$@\"", s.kh, fake_claude())) };
    let _w = with(&[("ANTHROPIC_API_KEY", "the caller's"), ("CLAUDE_CODE_OAUTH_TOKEN", "the caller's too")]);
    let asks = || ask_key(&key(), Some((kfk.as_str(), 3)), LONG);
    real(&format!("{} haiku room\n* * signed-out\n", key().secret()));
    assert_eq!(asks(), (Said::Ok, String::new()));
    let (args, env) = (read(&s, "args"), read(&s, "env"));
    let args: Vec<&str> = args.lines().collect();
    let own = &args[CALL.len()..];
    assert_eq!((&args[..CALL.len()], &own[..3], own.len()), (CALL.as_slice(), ["--max-budget-usd", "1", "--settings"].as_slice(), 4));
    assert!(own[3].starts_with("{\"apiKeyHelper\":\"'") && own[3].contains(" _key 3 '"), "{args:?}");
    assert!(!env.lines().any(|l| l.starts_with("ANTHROPIC_API_KEY=") || l.starts_with("CLAUDE_CODE_OAUTH_TOKEN=")) && env.contains("CLAUDE_CODE_MAX_RETRIES=0"));
    assert!(!args.concat().contains(key().secret()) && !env.contains(key().secret()));
    real(&format!("{} haiku refused\n* * signed-out\n", key().secret()));
    assert_eq!(asks(), (Said::Auth, "Invalid API key · Fix external API key".to_string()));
    // Served, or refused, on the key of another helper: that says nothing of this one.
    let other = (Said::Failed, "Claude Code did not ask kfk for the key: another apiKeyHelper goes first, such as one of managed settings".to_string());
    claude(&SERVES.replace("KH", &s.kh).replace("SOURCE", "apiKeyHelper"));
    assert_eq!(asks(), other);
    fs::write(format!("{}/refused", s.kh), include_str!("../../kfk-stream/tests/recorded/key-by-helper-refused.jsonl")).unwrap();
    claude(&format!("cat {}/refused; exit 1", s.kh));
    assert_eq!(asks(), other);
    // (what went wrong otherwise is said as it is)
    claude("echo no such model; exit 1");
    assert_eq!(asks(), (Said::Failed, "no such model".to_string()));
}

/// what Claude Code 2.1.358 printed on made-up keys, and what of the key is concluded from it
#[test]
fn a_refused_key_is_told_apart_from_a_helper_that_fails_and_from_a_key_that_was_not_used() {
    let by_helper = include_str!("../../kfk-stream/tests/recorded/key-by-helper-refused.jsonl");
    let in_env = include_str!("../../kfk-stream/tests/recorded/key-in-environment-refused.jsonl");
    let fails = include_str!("../../kfk-stream/tests/recorded/helper-fails.jsonl");
    let refused = (Said::Auth, "Invalid API key · Fix external API key".to_string());
    assert_eq!((key_answer("apiKeyHelper", 1, by_helper), key_answer("ANTHROPIC_API_KEY", 1, in_env)), (refused.clone(), refused));
    let (said, why) = key_answer("apiKeyHelper", 1, fails);
    assert_eq!((said, why.starts_with("Your apiKeyHelper script is failing")), (Said::Failed, true), "{why}");
    let beside = "apiKeyHelper failed: exited 1: kfk: the slot holds no API key\n".repeat(3);
    assert_eq!(key_answer("apiKeyHelper", 1, &format!("{beside}{fails}")), (Said::Failed, "exited 1: kfk: the slot holds no API key".to_string()));
    // Refused or served, it was not this key: Claude Code names another source, or none.
    assert_eq!(key_answer("apiKeyHelper", 1, in_env), (Said::Failed, "Claude Code did not use the key: Invalid API key · Fix external API key".to_string()));
    let served = |source: &str| format!("{{\"type\":\"system\",\"subtype\":\"init\"{source}}}\n{{\"type\":\"result\",\"subtype\":\"success\",\"is_error\":false,\"result\":\"OK\",\"usage\":{{}}}}\n");
    assert_eq!(key_answer("apiKeyHelper", 0, &served(",\"apiKeySource\":\"none\"")), (Said::Failed, "Claude Code did not use the key: OK".to_string()));
    // One that does not say where its key is from is taken at its word; served, and ended otherwise than well, is not ok.
    assert_eq!(key_answer("apiKeyHelper", 0, &served("")), (Said::Ok, String::new()));
    assert_eq!(key_answer("apiKeyHelper", 3, &served("")).0, Said::Failed);
    assert_eq!(key_answer("apiKeyHelper", 3, ""), (Said::Failed, "it ended with status 3 and gave no answer".to_string()));
}

/// Not recorded, as it takes a key that is served: lines in the shape of the others, with the words of the
/// documentation. None of them says that the key is a bad one, and none that a usage window is full.
#[test]
fn an_organization_that_cannot_pay_or_is_at_its_own_limit_says_nothing_of_the_key() {
    for (status, words) in [(400, "Credit balance is too low"), (400, "You have reached your specified API usage limits. You will regain access on 2027-01-01 at 00:00 UTC."), (429, "API Error: Request rejected (429) · this request would exceed your organization's rate limit")] {
        let text = format!("{{\"type\":\"system\",\"subtype\":\"init\",\"apiKeySource\":\"apiKeyHelper\"}}\n{{\"type\":\"assistant\",\"message\":{{\"model\":\"<synthetic>\",\"content\":[{{\"type\":\"text\",\"text\":\"{words}\"}}]}},\"error\":\"invalid_request\",\"is_api_error_message\":true,\"api_error_status\":{status}}}\n{{\"type\":\"result\",\"subtype\":\"success\",\"is_error\":true,\"result\":\"{words}\",\"api_error_status\":{status}}}\n");
        assert_eq!(key_answer("apiKeyHelper", 1, &text), (Said::Failed, words.to_string()));
    }
}

#[test]
fn no_part_of_the_key_is_in_what_is_said_and_no_call_is_waited_for_too_long() {
    let _g = env_lock();
    let s = Store::temp();
    // (a Claude Code that prints the key it was given, which none was seen to do, and how it remembers one)
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, r#"echo "bad key $ANTHROPIC_API_KEY, kept as ${ANTHROPIC_API_KEY: -20}"; exit 1"#));
    assert_eq!(ask_key(&key(), None, LONG), (Said::Failed, "bad key (the key), kept as (the key)".to_string()));
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, &format!("sleep 600 & echo $! > {}/started; wait", s.kh)));
    let began = std::time::Instant::now();
    assert_eq!(ask_key(&key(), None, Duration::from_secs(8)), (Said::Failed, "no answer in 8s".to_string())); // (long enough to have started)
    assert!(began.elapsed() < Duration::from_secs(60));
    let left: i64 = read(&s, "started").trim().parse().unwrap();
    until("what it started is stopped with it", || !kfk_util::alive(left));
    std::env::set_var("KFK_CLAUDE", "/nonexistent/claude");
    let (said, why) = ask_key(&key(), None, LONG);
    assert!(said == Said::Failed && why.starts_with("cannot start /nonexistent/claude: "), "{why}");
}
