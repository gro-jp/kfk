mod common;
use common::*;
use kfk_usage::Said;
use std::time::Duration;

// What Claude Code 2.1.337 printed for the small call, measured on 2026-12-06. Trimmed: session ids, paths and the
// lists of tools and plugins are left out; the values are as measured.
/// on fable, on an account with room (exit 0)
const FABLE_ROOM: &str = r#"{"type":"system","subtype":"init","model":"claude-fable-5-2","tools":[],"apiKeySource":"none"}
{"type":"assistant","message":{"model":"claude-fable-5-2","id":"msg_x","role":"assistant","content":[{"type":"text","text":"OK"}],"usage":{"input_tokens":398,"cache_creation_input_tokens":0,"cache_read_input_tokens":0,"output_tokens":4}}}
{"type":"rate_limit_event","rate_limit_info":{"status":"allowed","resetsAt":1796990400,"rateLimitType":"seven_day","overageStatus":"rejected","overageDisabledReason":"org_level_disabled","isUsingOverage":false,"unifiedWindows":{"seven_day":{"utilization":0.29,"resetsAt":1796990400,"status":"allowed"},"seven_day_overage_included":{"utilization":0.32,"resetsAt":1796990400,"status":"allowed"}}}}
{"type":"result","subtype":"success","is_error":false,"num_turns":1,"total_cost_usd":0.003344,"result":"OK","usage":{"input_tokens":398,"cache_creation_input_tokens":0,"cache_read_input_tokens":0,"output_tokens":4}}
"#;
/// on fable, on an account whose window for fable is full and whose general weekly window is at 62% (exit 1)
const FABLE_FULL: &str = r#"{"type":"system","subtype":"init","model":"claude-fable-5-2","tools":[],"apiKeySource":"none"}
{"type":"rate_limit_event","rate_limit_info":{"status":"rejected","resetsAt":1797066000,"rateLimitType":"seven_day_overage_included","overageStatus":"rejected","overageDisabledReason":"org_level_disabled","isUsingOverage":false,"unifiedWindows":{"seven_day":{"utilization":0.62,"resetsAt":1797066000,"status":"allowed"},"seven_day_overage_included":{"utilization":1,"resetsAt":1797066000,"status":"rejected","surpassedThreshold":1}}}}
{"type":"assistant","message":{"model":"<synthetic>","id":"msg_x","role":"assistant","content":[{"type":"text","text":"You've hit your Fable limit · resets Dec 12 at 6pm (Asia/Tokyo). Switch to another model to continue."}],"usage":{"input_tokens":0,"cache_creation_input_tokens":0,"cache_read_input_tokens":0,"output_tokens":0}},"error":"rate_limit"}
{"type":"result","subtype":"success","is_error":true,"num_turns":1,"total_cost_usd":0,"result":"You've hit your Fable limit · resets Dec 12 at 6pm (Asia/Tokyo). Switch to another model to continue.","usage":{"input_tokens":0,"cache_creation_input_tokens":0,"cache_read_input_tokens":0,"output_tokens":0},"api_error_status":429}
"#;
/// on fable, on an account whose general weekly window is full and whose window for fable is at 2% (exit 1)
const FABLE_WEEK_FULL: &str = r#"{"type":"system","subtype":"init","model":"claude-fable-5-2","tools":[],"apiKeySource":"none"}
{"type":"rate_limit_event","rate_limit_info":{"status":"rejected","resetsAt":1796626800,"rateLimitType":"seven_day","overageStatus":"rejected","overageDisabledReason":"org_level_disabled","isUsingOverage":false,"unifiedWindows":{"seven_day":{"utilization":1,"resetsAt":1796626800,"status":"rejected","surpassedThreshold":1},"seven_day_overage_included":{"utilization":0.02,"resetsAt":1796626800,"status":"allowed"}}}}
{"type":"assistant","message":{"model":"<synthetic>","id":"msg_x","role":"assistant","content":[{"type":"text","text":"You've hit your weekly limit · resets Dec 7 at 4pm (Asia/Tokyo)"}],"usage":{"input_tokens":0,"cache_creation_input_tokens":0,"cache_read_input_tokens":0,"output_tokens":0}},"error":"rate_limit"}
{"type":"result","subtype":"success","is_error":true,"num_turns":1,"total_cost_usd":0,"result":"You've hit your weekly limit · resets Dec 7 at 4pm (Asia/Tokyo)","usage":{"input_tokens":0,"cache_creation_input_tokens":0,"cache_read_input_tokens":0,"output_tokens":0},"api_error_status":429}
"#;
/// on opus, on an account with room (exit 0): only the general window is reported
const OPUS_ROOM: &str = r#"{"type":"system","subtype":"init","model":"claude-opus-5-5","tools":[],"apiKeySource":"none"}
{"type":"assistant","message":{"model":"claude-opus-5-5","id":"msg_x","role":"assistant","content":[{"type":"text","text":"OK"}],"usage":{"input_tokens":398,"cache_creation_input_tokens":0,"cache_read_input_tokens":0,"output_tokens":4}}}
{"type":"rate_limit_event","rate_limit_info":{"status":"allowed","resetsAt":1796990400,"rateLimitType":"seven_day","overageStatus":"rejected","overageDisabledReason":"org_level_disabled","isUsingOverage":false,"unifiedWindows":{"seven_day":{"utilization":0.29,"resetsAt":1796990400,"status":"allowed"}}}}
{"type":"result","subtype":"success","is_error":false,"num_turns":1,"total_cost_usd":0.001672,"result":"OK","usage":{"input_tokens":398,"cache_creation_input_tokens":0,"cache_read_input_tokens":0,"output_tokens":4}}
"#;
/// on opus, on the account whose window for fable is full (exit 0): that window does not bind opus
const OPUS_BESIDE_FABLE_FULL: &str = r#"{"type":"system","subtype":"init","model":"claude-opus-5-5","tools":[],"apiKeySource":"none"}
{"type":"assistant","message":{"model":"claude-opus-5-5","id":"msg_x","role":"assistant","content":[{"type":"text","text":"OK"}],"usage":{"input_tokens":398,"cache_creation_input_tokens":0,"cache_read_input_tokens":0,"output_tokens":4}}}
{"type":"rate_limit_event","rate_limit_info":{"status":"allowed_warning","resetsAt":1797066000,"rateLimitType":"seven_day","utilization":0.62,"overageStatus":"rejected","overageDisabledReason":"org_level_disabled","isUsingOverage":false,"unifiedWindows":{"seven_day":{"utilization":0.62,"resetsAt":1797066000,"status":"allowed"}}}}
{"type":"result","subtype":"success","is_error":false,"num_turns":1,"total_cost_usd":0.001672,"result":"OK","usage":{"input_tokens":398,"cache_creation_input_tokens":0,"cache_read_input_tokens":0,"output_tokens":4}}
"#;
/// on haiku, on an account whose weekly window is full (exit 1)
const HAIKU_WEEK_FULL: &str = r#"{"type":"system","subtype":"init","model":"claude-haiku-5-5","tools":[],"apiKeySource":"none"}
{"type":"rate_limit_event","rate_limit_info":{"status":"rejected","resetsAt":1796626800,"rateLimitType":"seven_day","overageStatus":"rejected","overageDisabledReason":"org_level_disabled","isUsingOverage":false,"unifiedWindows":{"seven_day":{"utilization":1,"resetsAt":1796626800,"status":"rejected","surpassedThreshold":1}}}}
{"type":"assistant","message":{"model":"<synthetic>","id":"msg_x","role":"assistant","content":[{"type":"text","text":"You've hit your weekly limit · resets Dec 7 at 4pm (Asia/Tokyo)"}],"usage":{"input_tokens":0,"cache_creation_input_tokens":0,"cache_read_input_tokens":0,"output_tokens":0}},"error":"rate_limit"}
{"type":"result","subtype":"success","is_error":true,"num_turns":1,"total_cost_usd":0,"result":"You've hit your weekly limit · resets Dec 7 at 4pm (Asia/Tokyo)","usage":{"input_tokens":0,"cache_creation_input_tokens":0,"cache_read_input_tokens":0,"output_tokens":0},"api_error_status":429}
"#;

/// the windows of an answer, as (name, per cent, when it resets, it refused the request)
fn windows(a: &Answer) -> Vec<(&str, f64, f64, bool)> {
    a.wins.iter().map(|(k, w)| (k.as_str(), w.util.unwrap(), w.reset.unwrap(), w.status.as_deref() == Some("rejected"))).collect()
}

#[test]
fn an_answer_says_whether_the_account_has_room_and_reports_its_windows() {
    // fable reports two windows: the general one, and its own
    let a = answer(0, FABLE_ROOM, 0.0, true);
    assert_eq!((a.state, a.why.as_str()), (Said::Ok, ""));
    assert_eq!(windows(&a), [("seven_day", 29.0, 1796990400.0, false), ("seven_day_overage_included", 32.0, 1796990400.0, false)]);
    // refused: every window is still reported, and the full one says that it refused
    let a = answer(1, FABLE_FULL, 0.0, true);
    assert_eq!((a.state, a.why.as_str()), (Said::Full, "You've hit your Fable limit · resets Dec 12 at 6pm (Asia/Tokyo). Switch to another model to continue."));
    assert_eq!(windows(&a), [("seven_day", 62.0, 1797066000.0, false), ("seven_day_overage_included", 100.0, 1797066000.0, true)]);
    let a = answer(1, FABLE_WEEK_FULL, 0.0, true);
    assert_eq!((a.state, a.why.as_str()), (Said::Full, "You've hit your weekly limit · resets Dec 7 at 4pm (Asia/Tokyo)"));
    assert_eq!(windows(&a), [("seven_day", 100.0, 1796626800.0, true), ("seven_day_overage_included", 2.0, 1796626800.0, false)]);
    // opus and haiku report the general window alone
    let a = answer(0, OPUS_ROOM, 0.0, true);
    assert_eq!((a.state, windows(&a)), (Said::Ok, vec![("seven_day", 29.0, 1796990400.0, false)]));
    let a = answer(0, OPUS_BESIDE_FABLE_FULL, 0.0, true);
    assert_eq!((a.state, windows(&a)), (Said::Ok, vec![("seven_day", 62.0, 1797066000.0, false)]));
    let a = answer(1, HAIKU_WEEK_FULL, 0.0, true);
    assert_eq!((a.state, windows(&a)), (Said::Full, vec![("seven_day", 100.0, 1796626800.0, true)]));
    // An answer that was served says what the model takes at most on the account, where Claude Code reports it
    // with the result; one that was refused, and one of a Claude Code that does not, say nothing of it.
    let served = FABLE_ROOM.replace(r#""result":"OK","#, r#""result":"OK","modelUsage":{"claude-fable-5-2":{"inputTokens":398,"outputTokens":4,"contextWindow":1000000}},"#);
    assert!(served != FABLE_ROOM);
    assert_eq!((answer(0, &served, 0.0, true).window, answer(0, FABLE_ROOM, 0.0, true).window, answer(1, FABLE_FULL, 0.0, true).window), (1_000_000, 0, 0));
    // A refusal for a limit that names no window: the account is marked full for a quarter of an hour, as an
    // attempt marks it.
    let a = answer(1, r#"{"type":"result","is_error":true,"result":"Claude usage limit reached"}"#, 5000.0, true);
    assert_eq!((a.state, a.why.as_str(), windows(&a)), (Said::Full, "Claude usage limit reached", vec![("blocked", 100.0, 5900.0, true)]));
    for words in ["You've hit your limit · resets 3pm (Asia/Tokyo)", "You've hit your Fable limit · resets Dec 12 at 6pm (Asia/Tokyo)", "5-hour limit reached ∙ resets 3pm"] {
        let a = answer(1, &format!(r#"{{"type":"result","is_error":true,"result":"{words}"}}"#), 5000.0, true);
        assert_eq!((a.state, windows(&a)), (Said::Full, vec![("blocked", 100.0, 5900.0, true)]), "{words}");
    }
    assert!(answer(1, FABLE_FULL, 0.0, true).asked);
}

#[test]
fn an_answer_that_says_nothing_of_the_account_says_why() {
    let failed = |rc, text: &str| {
        let a = answer(rc, text, 0.0, true);
        assert!(a.wins.is_empty(), "{a:?}");
        (a.state, a.why)
    };
    // the token is refused: in plain words, or as the result of the call
    assert_eq!(failed(1, "API Error: 401 OAuth access token is invalid\n"), (Said::Auth, "API Error: 401 OAuth access token is invalid".to_string()));
    let refused = r#"{"type":"system","subtype":"init","model":"claude-fable-5-2","tools":[]}
{"type":"result","subtype":"success","is_error":true,"num_turns":1,"result":"Failed to authenticate. API Error: 401 {\"type\":\"error\",\"error\":{\"type\":\"authentication_error\",\"message\":\"Invalid bearer token\"}}","usage":{}}"#;
    let a = failed(1, refused);
    assert!(a.0 == Said::Auth && a.1.starts_with("Failed to authenticate. API Error: 401"), "{a:?}");
    // or in words that name no token at all (Claude Code 2.1.358, a credential under the token's name that the
    // server refuses): what the lines report of the request says it
    assert_eq!(failed(1, include_str!("../../kfk-stream/tests/recorded/key-under-the-tokens-name.jsonl")), (Said::Auth, "Not logged in · Please run /login".to_string()));
    // A token that was handed over and not read was refused by nobody: no request was sent, and nothing is known
    // of the account. The same words from the login Claude Code has, which is handed nothing, say that it is not
    // signed in.
    let unread = include_str!("../../kfk-stream/tests/recorded/bare-token-not-read.jsonl");
    assert_eq!(failed(1, unread), (Said::Failed, "Claude Code sent no request: it did not read the token it was given (Not logged in · Please run /login)".to_string()));
    let a = answer(1, include_str!("../../kfk-stream/tests/recorded/not-signed-in.jsonl"), 0.0, false);
    assert_eq!((a.state, a.why.as_str()), (Said::Auth, "Not logged in · Please run /login"));
    // Nor is it the token's refusal where the session had a key of its own, which goes before a token. With no
    // token handed over that key is what Claude Code is set up with, and its refusal is that set-up's.
    let own_key = include_str!("../../kfk-stream/tests/recorded/key-by-helper-refused.jsonl");
    assert_eq!(failed(1, own_key), (Said::Failed, "Claude Code used a key of its own in place of the token it was given (apiKeyHelper), and that key was refused (Invalid API key · Fix external API key)".to_string()));
    let a = answer(1, own_key, 0.0, false);
    assert_eq!((a.state, a.why.as_str()), (Said::Auth, "the key from apiKeyHelper: Invalid API key · Fix external API key"));
    // a helper that gives no key says nothing of the account
    let a = failed(1, include_str!("../../kfk-stream/tests/recorded/helper-fails.jsonl"));
    assert!(a.0 == Said::Failed && a.1.starts_with("Your apiKeyHelper script is failing"), "{a:?}");
    // a Claude Code that does not know an option of the call
    assert_eq!(failed(2, "error: unknown option '--tools'\n(Did you mean --tools?)\n"), (Said::Failed, "error: unknown option '--tools'".to_string()));
    // an error that is neither a limit nor the token
    assert_eq!(failed(1, r#"{"type":"result","is_error":true,"result":"API Error: 529 Overloaded"}"#), (Said::Failed, "API Error: 529 Overloaded".to_string()));
    // An error of the API for too many requests (429, "rate limit") that names no usage window: it says nothing of
    // how full the account is, and the account is not marked full for it.
    let busy = r#"{"type":"result","subtype":"success","is_error":true,"num_turns":1,"result":"API Error: 429 {\"type\":\"error\",\"error\":{\"type\":\"rate_limit_error\",\"message\":\"Number of concurrent connections has exceeded your rate limit. Please try again later.\"}}","usage":{},"api_error_status":429}"#;
    let a = failed(1, busy);
    assert!(a.0 == Said::Failed && a.1.starts_with("API Error: 429 {"), "{a:?}");
    assert_eq!(failed(1, "API Error: 429 rate limit\n").0, Said::Failed);
    // nothing at all, and a stream that was cut off before its result: its lines are no reason to show anyone
    assert_eq!(failed(3, ""), (Said::Failed, "it ended with status 3 and gave no answer".to_string()));
    assert_eq!(failed(-1, FABLE_ROOM.lines().next().unwrap()), (Said::Failed, "it ended with status -1 and gave no answer".to_string()));
    assert_eq!(failed(1, &format!("\n  Segmentation fault\n{}", FABLE_ROOM.lines().next().unwrap())), (Said::Failed, "Segmentation fault".to_string()));
    // a long line is cut
    let long = failed(1, &"é".repeat(500));
    assert_eq!((long.0, long.1.chars().count()), (Said::Failed, 200));
    // An answer that is fine, from a call that ended badly, is not taken at its word, and neither is one that
    // ended well without a result or with an error. Its windows are not thrown away.
    let a = answer(1, FABLE_ROOM, 0.0, true);
    assert_eq!((a.state, a.why.as_str(), a.wins.len()), (Said::Failed, "it answered, and ended with status 1", 2));
    assert_eq!(answer(0, "", 0.0, true).state, Said::Failed);
    assert_eq!(answer(0, r#"{"type":"result","is_error":true,"result":"boom"}"#, 0.0, true).why, "boom");
}

/// A `claude` that answers the small call by the token and the model it is given, with what the real one printed.
/// It notes how it was called: its arguments, one to a line, where it stood, and where it was told to keep its
/// configuration.
fn claude(s: &Store) -> String {
    let kh = &s.kh;
    for (name, said) in [("fable-room", FABLE_ROOM), ("fable-full", FABLE_FULL), ("fable-week-full", FABLE_WEEK_FULL), ("opus-room", OPUS_ROOM), ("opus-beside", OPUS_BESIDE_FABLE_FULL), ("haiku-week-full", HAIKU_WEEK_FULL)] {
        fs::write(format!("{kh}/{name}"), said).unwrap();
    }
    fake(kh, &format!(r#"printf '%s\n' "$@" > {kh}/args; pwd -P > {kh}/stood; printf '%s' "$CLAUDE_CONFIG_DIR" > {kh}/config; printf '%s' "$p" > {kh}/stdin
case "$CLAUDE_CODE_OAUTH_TOKEN:$4" in
  room:fable) cat {kh}/fable-room ;;
  room:opus) cat {kh}/opus-room ;;
  fable-full:fable) cat {kh}/fable-full; exit 1 ;;
  fable-full:opus) cat {kh}/opus-beside ;;
  week-full:fable) cat {kh}/fable-week-full; exit 1 ;;
  week-full:haiku) cat {kh}/haiku-week-full; exit 1 ;;
  bad:*) echo 'API Error: 401 OAuth access token is invalid'; exit 1 ;;
  loud:*) head -c 300000 /dev/zero | tr '\0' 'x' >&2; echo >&2; cat {kh}/fable-room ;;
  slow:*) echo $$ > {kh}/slow; sleep 600 ;;
  deaf:*) trap '' TERM; echo $$ > {kh}/deaf; while :; do sleep 1; done ;;
  :fable) cat {kh}/opus-room ;;
  *) echo "error: unknown option '--tools'" >&2; exit 2 ;;
esac"#))
}
fn read(s: &Store, name: &str) -> String {
    fs::read_to_string(format!("{}/{name}", s.kh)).unwrap()
}
/// long enough for a fake to start and answer on a busy machine
const LONG: Duration = Duration::from_secs(120);

#[test]
fn the_question_is_one_small_call_in_a_place_of_its_own() {
    let _g = env_lock();
    let s = Store::temp();
    std::env::set_var("KFK_CLAUDE", claude(&s));
    let a = probe(Some(&given("room")), "fable", LONG);
    assert_eq!((a.state, a.why.as_str()), (Said::Ok, ""));
    assert_eq!(windows(&a), [("seven_day", 29.0, 1796990400.0, false), ("seven_day_overage_included", 32.0, 1796990400.0, false)]);
    // the call as it was measured: no tools, a system prompt of four words, nothing kept of the session
    assert_eq!(read(&s, "args").lines().collect::<Vec<_>>(), ["-p", "Reply with the single word OK.", "--model", "fable", "--output-format", "stream-json", "--verbose", "--system-prompt", "Reply with one word.", "--tools", "", "--no-session-persistence"]);
    // nothing on its standard input; it stands in a directory made for it, where its configuration is kept too,
    // and that directory is gone afterwards
    let stood = read(&s, "stood").trim().to_string();
    assert_eq!(read(&s, "stdin"), "");
    assert!(stood.contains("/kfk-ask-") && !std::path::Path::new(&stood).exists(), "{stood}");
    assert_eq!(fs::canonicalize(std::path::Path::new(&read(&s, "config")).parent().unwrap()).unwrap(), std::path::Path::new(&stood).parent().unwrap());
    assert_eq!(std::path::Path::new(&read(&s, "config")).file_name(), std::path::Path::new(&stood).file_name());
    // the saved login is asked where its configuration is: that is left as the environment has it
    let a = probe(None, "fable", LONG);
    assert_eq!((a.state, windows(&a).len()), (Said::Ok, 1));
    assert_eq!(read(&s, "config"), std::env::var("CLAUDE_CONFIG_DIR").unwrap_or_default());
    assert!(read(&s, "stood").contains("/kfk-ask-"));
    // each answer as the real one gave it
    let a = probe(Some(&given("fable-full")), "fable", LONG);
    assert_eq!((a.state, a.why.starts_with("You've hit your Fable limit"), windows(&a)[1]), (Said::Full, true, ("seven_day_overage_included", 100.0, 1797066000.0, true)));
    assert_eq!(probe(Some(&given("fable-full")), "opus", LONG).state, Said::Ok);
    assert_eq!(probe(Some(&given("week-full")), "haiku", LONG).state, Said::Full);
    let a = probe(Some(&given("bad")), "fable", LONG);
    assert_eq!((a.state, a.why.as_str()), (Said::Auth, "API Error: 401 OAuth access token is invalid"));
    // a Claude Code that does not know the call, and one that cannot be started
    let a = probe(Some(&given("old")), "fable", LONG);
    assert_eq!((a.state, a.why.as_str()), (Said::Failed, "error: unknown option '--tools'"));
    // a call that prints more than a pipe holds is not held up by it
    assert_eq!(probe(Some(&given("loud")), "fable", LONG).state, Said::Ok);
    std::env::set_var("KFK_CLAUDE", "/nonexistent/claude");
    let a = probe(Some(&given("room")), "fable", LONG);
    assert!(a.state == Said::Failed && a.why.starts_with("cannot start /nonexistent/claude: ") && a.wins.is_empty(), "{a:?}");
    // `ping` is as it was: on haiku, with the arguments it always had
    std::env::set_var("KFK_CLAUDE", claude(&s));
    assert_eq!(ping(Some(&given("week-full")), LONG).0, 2);
    assert_eq!(read(&s, "args").lines().collect::<Vec<_>>(), ["-p", "Reply with the single word OK.", "--model", "haiku", "--output-format", "stream-json", "--verbose"]);
    assert_eq!(ping(Some(&given("bad")), LONG).0, 1);
}

/// Sets `TMPDIR` while it is held; then it is what it was, also after a test that failed (`env_lock` does not
/// look after it).
struct Tmp(Option<std::ffi::OsString>);
impl Drop for Tmp {
    fn drop(&mut self) {
        match self.0.take() {
            Some(was) => std::env::set_var("TMPDIR", was),
            None => std::env::remove_var("TMPDIR"),
        }
    }
}

#[test]
fn a_question_whose_answer_cannot_be_written_down_is_not_asked() {
    let _g = env_lock();
    let s = Store::temp();
    std::env::set_var("KFK_CLAUDE", claude(&s));
    // the place for throwaway files is below a file: nothing can be made there
    fs::write(format!("{}/plain", s.kh), "").unwrap();
    let a = {
        let _t = Tmp(std::env::var_os("TMPDIR"));
        std::env::set_var("TMPDIR", format!("{}/plain/below", s.kh));
        probe(Some(&given("room")), "fable", LONG)
    };
    assert!(a.state == Said::Failed && a.why.starts_with("cannot start ") && a.why.contains("/plain/below/kfk-ask-") && a.why.contains("cannot be written") && a.wins.is_empty(), "{a:?}");
    assert!(!std::path::Path::new(&format!("{}/args", s.kh)).exists(), "it was called");
}

fn q(slot: i64, tok: &str, model: &str) -> Question {
    Question { slot, tok: Some(given(tok)), model: model.to_string() }
}

#[test]
fn many_accounts_are_asked_at_once_and_each_answer_is_its_own() {
    let _g = env_lock();
    let s = Store::temp();
    std::env::set_var("KFK_CLAUDE", claude(&s));
    let asks = [q(0, "room", "fable"), q(1, "fable-full", "fable"), q(2, "bad", "fable"), q(3, "old", "fable"), q(4, "fable-full", "opus"), q(5, "week-full", "fable"), q(6, "room", "opus"), Question { slot: LOGIN, tok: None, model: "fable".into() }];
    let got = probe_many(&asks, 8, LONG, LONG);
    assert_eq!(got.iter().map(|a| a.state).collect::<Vec<_>>(), [Said::Ok, Said::Full, Said::Auth, Said::Failed, Said::Ok, Said::Full, Said::Ok, Said::Ok]);
    assert_eq!(got.iter().map(|a| a.wins.len()).collect::<Vec<_>>(), [2, 2, 0, 0, 1, 2, 1, 1]);
    assert!(got[1].wins["seven_day_overage_included"].status.as_deref() == Some("rejected") && got[5].wins["seven_day"].status.as_deref() == Some("rejected"));
    // one at a time gives the same, and "none at a time" is taken for one
    for at_once in [1, 0] {
        assert_eq!(probe_many(&asks[..3], at_once, LONG, LONG), got[..3]);
    }
    assert!(probe_many(&[], 8, LONG, LONG).is_empty());
}

#[test]
fn no_more_are_asked_at_the_same_time_than_was_said() {
    let _g = env_lock();
    let s = Store::temp();
    let kh = &s.kh;
    fs::write(format!("{kh}/said"), FABLE_ROOM).unwrap();
    fs::create_dir_all(format!("{kh}/at-work")).unwrap();
    // Each call notes itself while it runs, and writes down how many are noted when it starts. The first ones
    // wait until they see another: so that two were at work at once is seen, not hoped for.
    std::env::set_var("KFK_CLAUDE", fake(kh, &format!(r#"touch {kh}/at-work/$$
i=0; while [ ! -e {kh}/met ] && [ $i -lt 1200 ]; do [ "$(ls {kh}/at-work | wc -l)" -ge 2 ] && touch {kh}/met; sleep 0.1; i=$((i+1)); done
echo $(ls {kh}/at-work | wc -l) >> {kh}/seen
sleep 0.3; rm {kh}/at-work/$$; cat {kh}/said"#)));
    let asks: Vec<Question> = (0..7).map(|slot| q(slot, "tok", "fable")).collect();
    let got = probe_many(&asks, 2, LONG, Duration::from_secs(600));
    assert!(got.iter().all(|a| a.state == Said::Ok), "{got:?}");
    let seen: Vec<usize> = read(&s, "seen").lines().map(|n| n.trim().parse().unwrap()).collect();
    assert_eq!(seen.len(), 7);
    assert!(seen.iter().all(|n| (1..=2).contains(n)) && seen.contains(&2), "{seen:?}");
    assert!(std::path::Path::new(&format!("{kh}/met")).exists());
}

#[test]
fn a_call_that_does_not_answer_in_time_is_stopped_with_all_it_started() {
    let _g = env_lock();
    let s = Store::temp();
    std::env::set_var("KFK_CLAUDE", claude(&s));
    // one that sleeps, and one that does not heed a request to stop (eight seconds: long enough for both to have
    // started on a busy machine)
    let got = probe_many(&[q(0, "slow", "fable"), q(1, "deaf", "fable"), q(2, "room", "fable")], 3, Duration::from_secs(8), LONG);
    assert_eq!(got.iter().map(|a| (a.state, a.why.as_str())).collect::<Vec<_>>(), [(Said::Failed, "no answer in 8s"), (Said::Failed, "no answer in 8s"), (Said::Ok, "")]);
    assert!(got[0].wins.is_empty() && got[1].wins.is_empty());
    // Nothing of either is left: each led a process group, and no process is in it any more. (What was killed is
    // gone a moment after the signal, not with it; it is waited for, as below.)
    for name in ["slow", "deaf"] {
        let pid: i64 = read(&s, name).trim().parse().unwrap();
        until(&format!("nothing of {name} ({pid}) is left"), || !kfk_util::alive(pid) && kfk_util::grouped(pid).is_empty());
    }
}

#[test]
fn the_time_for_all_the_questions_together_cuts_off_what_is_left() {
    let _g = env_lock();
    let s = Store::temp();
    std::env::set_var("KFK_CLAUDE", claude(&s));
    // one at a time, and the first does not answer: it is stopped when the time for all is over, long before its
    // own; the others are not asked any more
    let began = std::time::Instant::now();
    let got = probe_many(&[q(0, "slow", "fable"), q(1, "room", "fable"), q(2, "room", "fable")], 1, Duration::from_secs(300), Duration::from_secs(2));
    assert_eq!(got.iter().map(|a| (a.state, a.why.as_str())).collect::<Vec<_>>(), [(Said::Failed, "no answer before the 2s for all the questions together were over"), (Said::Failed, "not asked: the 2s for all the questions together were over"), (Said::Failed, "not asked: the 2s for all the questions together were over")]);
    // the first was asked and gave no answer; the others were not asked at all
    assert_eq!(got.iter().map(|a| a.asked).collect::<Vec<_>>(), [true, false, false]);
    assert!(began.elapsed() < Duration::from_secs(200), "{:?}", began.elapsed());
    // a call's own time, where that is the shorter
    let got = probe_many(&[q(0, "slow", "fable")], 1, Duration::from_secs(1), LONG);
    assert_eq!((got[0].state, got[0].why.as_str()), (Said::Failed, "no answer in 1s"));
    assert_eq!(probe(Some(&given("slow")), "fable", Duration::from_secs(1)).why, "no answer in 1s");
}

#[test]
fn the_questions_being_asked_are_stopped_with_kfk() {
    let _g = env_lock();
    let s = Store::temp();
    std::env::set_var("KFK_CLAUDE", claude(&s));
    // (nothing is being asked: nothing to stop)
    stop_questions();
    // a question that would take ten minutes, as kfk is stopped: it is stopped at once, with what it started
    let began = std::time::Instant::now();
    let asking = std::thread::spawn(|| probe(Some(&given("slow")), "fable", Duration::from_secs(600)));
    let slow = format!("{}/slow", s.kh);
    while fs::read_to_string(&slow).map_or(true, |x| x.trim().is_empty()) && began.elapsed() < LONG {
        std::thread::sleep(Duration::from_millis(50));
    }
    let pid: i64 = read(&s, "slow").trim().parse().unwrap();
    stop_questions();
    let a = asking.join().unwrap();
    assert!(a.state == Said::Failed && a.asked && began.elapsed() < LONG, "{a:?} {:?}", began.elapsed());
    // (What was killed is gone a moment after the signal, not with it: on a busy machine the group was still seen
    // here now and then. It is looked at until it is empty, for no longer than the test may take.)
    let gone = || !kfk_util::alive(pid) && kfk_util::grouped(pid).is_empty();
    while !gone() && began.elapsed() < LONG {
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(gone(), "{pid}: {:?}", kfk_util::grouped(pid));
    // a question that has ended is not on the list any more: what is asked after it is not stopped by this
    stop_questions();
    assert_eq!(probe(Some(&given("room")), "fable", LONG).state, Said::Ok);
}
