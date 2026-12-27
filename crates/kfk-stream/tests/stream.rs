use kfk_stream::*;


    #[test]
    fn clean_result() {
        let s = r#"{"type":"system","subtype":"init"}
garbage line
{"type":"assistant","message":{"id":"m1","usage":{"input_tokens":1,"output_tokens":2}}}
{"type":"rate_limit_event","rate_limit_info":{"status":"allowed_warning","rateLimitType":"seven_day","utilization":0.96,"resetsAt":1795442400,"unifiedWindows":{"seven_day":{"utilization":0.96,"resetsAt":1795442400,"status":"allowed_warning"}}}}
{"type":"result","is_error":false,"num_turns":3,"total_cost_usd":0.5,"result":"done","usage":{"input_tokens":10,"cache_creation_input_tokens":100,"cache_read_input_tokens":1000,"output_tokens":50}}"#;
        let o = parse(s);
        assert!(o.result && !o.error && !o.limited && !o.auth);
        assert_eq!((o.input, o.cw, o.cr, o.out, o.turns), (10, 100, 1000, 50, 3));
        assert_eq!(o.text, "done");
        assert_eq!(o.wins["seven_day"].util, Some(96.0));
        assert_eq!(o.wins["seven_day"].reset, Some(1795442400.0));
        assert_eq!(o.compactions, 0);
    }

    #[test]
    fn the_compactions_of_a_session_are_counted() {
        let s = r#"{"type":"system","subtype":"init"}
{"type":"system","subtype":"status","status":"compacting"}
{"type":"system","subtype":"compact_boundary","compact_metadata":{"trigger":"auto","pre_tokens":118000}}
{"type":"assistant","message":{"id":"m1","usage":{"input_tokens":1,"output_tokens":2}}}
{"type":"system","subtype":"compact_boundary","compact_metadata":{"trigger":"auto","pre_tokens":119000}}
{"type":"result","is_error":false,"num_turns":3,"result":"done"}"#;
        assert_eq!(parse(s).compactions, 2);
    }

    #[test]
    fn killed_run_sums_distinct_messages() {
        let s = r#"{"type":"assistant","message":{"id":"m1","usage":{"input_tokens":1,"output_tokens":2}}}
{"type":"assistant","message":{"id":"m1","usage":{"input_tokens":1,"output_tokens":5}}}
{"type":"assistant","message":{"usage":{"input_tokens":3,"cache_read_input_tokens":7,"cache_creation_input_tokens":2,"output_tokens":1}}}"#;
        let o = parse(s);
        assert!(!o.result);
        assert_eq!((o.input, o.cw, o.cr, o.out), (4, 2, 7, 6));
    }

    #[test]
    fn limit_and_auth() {
        let o = parse(r#"{"type":"rate_limit_event","rate_limit_info":{"status":"rejected","rateLimitType":"five_hour","utilization":1.0}}
{"type":"result","is_error":true,"result":"Claude usage limit reached"}"#);
        assert!(o.limited && o.error && !o.auth);
        assert_eq!(o.wins["five_hour"].status.as_deref(), Some("rejected"));
        let a = parse(r#"{"type":"result","is_error":true,"result":"API Error: 401 OAuth access token is invalid"}"#);
        assert!(a.auth && !a.limited);
        let raw = parse("Invalid bearer token\n");
        assert!(raw.auth && !raw.result);
        assert!(parse("").text.is_empty());
        assert_eq!(wins_from_event(&serde_json::json!({})).keys().next().unwrap(), "unknown");
    }

#[test]
fn an_assistant_line_without_usage_is_skipped() {
    let o = kfk_stream::parse("{\"type\":\"assistant\",\"message\":{\"id\":\"m\"}}\n{\"type\":\"assistant\",\"message\":{\"usage\":{\"output_tokens\":3}}}");
    assert_eq!((o.out, o.result), (3, false));
}

/// an assistant line, as `claude -p` prints one per content block of a message
fn said(id: &str, u: [i64; 4]) -> String {
    format!(r#"{{"type":"assistant","message":{{"id":"{id}","usage":{{"input_tokens":{},"cache_creation_input_tokens":{},"cache_read_input_tokens":{},"output_tokens":{}}}}}}}"#, u[0], u[1], u[2], u[3])
}

/// a result line: this turn's usage, and the run's usage so far per model
fn result(turns: i64, cost: f64, turn: [i64; 4], models: &[(&str, [i64; 4])], text: &str) -> String {
    let m: Vec<String> = models.iter().map(|(name, u)| format!(r#""{name}":{{"inputTokens":{},"cacheCreationInputTokens":{},"cacheReadInputTokens":{},"outputTokens":{},"costUSD":0.001}}"#, u[0], u[1], u[2], u[3])).collect();
    format!(r#"{{"type":"result","is_error":false,"num_turns":{turns},"total_cost_usd":{cost},"result":"{text}","usage":{{"input_tokens":{},"cache_creation_input_tokens":{},"cache_read_input_tokens":{},"output_tokens":{}}},"modelUsage":{{{}}}}}"#, turn[0], turn[1], turn[2], turn[3], m.join(","))
}

/// A run that background work woke twice prints three results (the shape of a real run of Claude Code 2.1.334): the
/// last one's `modelUsage` holds the whole run, and the turns add up. Only the last result's own usage was counted
/// before: a quarter of the tokens and two of nine turns.
#[test]
fn a_run_woken_again_is_counted_whole() {
    let h = "claude-haiku-5-5";
    let s = [
        said("m1", [8, 16980, 0, 3]),
        said("m1", [8, 16980, 0, 9]),
        said("m1", [8, 16980, 0, 2]),
        result(4, 0.0048, [8, 16980, 95807, 972], &[(h, [8, 16980, 95807, 972])], "waiting for the build"),
        said("m2", [8, 1504, 88328, 2]),
        result(3, 0.0064, [8, 1504, 88328, 770], &[(h, [16, 18484, 184135, 1742])], "still waiting"),
        said("m3", [6, 721, 61322, 1]),
        result(2, 0.0073, [6, 721, 61322, 304], &[(h, [22, 19205, 245457, 2046])], "done"),
    ].join("\n");
    let o = parse(&s);
    assert_eq!((o.input, o.cw, o.cr, o.out, o.turns, o.cost, o.text.as_str()), (22, 19205, 245457, 2046, 9, 0.0073, "done"));
    assert_eq!(o.tail, (0, 0));
    // cut short after its second result: what followed is counted from its message, once
    let cut: Vec<&str> = s.lines().take(7).collect();
    let o = parse(&cut.join("\n"));
    assert_eq!((o.input, o.cw, o.cr, o.out, o.turns, o.text.as_str()), (16 + 6, 18484 + 721, 184135 + 61322, 1742 + 1, 7 + 1, "still waiting"));
    // (and is told apart, as the cost of the last result does not cover it)
    assert_eq!((o.cost, o.tail), (0.0064, (kfk_util::weighted(6, 721, 61322, 1), 1)));
    // cut short before its first result: a message counts at the most it was seen to use, not at its last line
    let o = parse(&s.lines().take(3).collect::<Vec<_>>().join("\n"));
    assert_eq!((o.input, o.cw, o.out, o.turns, o.result, o.tail), (8, 16980, 9, 1, false, (0, 0)));
}

/// Usage of several models (a subagent on another model) is all counted; a stream with no `modelUsage` (an older
/// Claude Code, kfk's own test agent) adds up each result's usage.
#[test]
fn every_model_counts_and_an_older_stream_adds_up_its_turns() {
    let s = result(5, 0.5, [1, 1, 1, 1], &[("claude-opus-5-5", [10, 100, 1000, 50]), ("claude-haiku-5-5", [1, 2, 3, 4])], "ok");
    let o = parse(&s);
    assert_eq!((o.input, o.cw, o.cr, o.out, o.turns), (11, 102, 1003, 54, 5));
    let old = r#"{"type":"result","num_turns":2,"result":"a","usage":{"input_tokens":1,"cache_creation_input_tokens":2,"cache_read_input_tokens":3,"output_tokens":4}}
{"type":"result","num_turns":1,"result":"b","usage":{"input_tokens":10,"cache_creation_input_tokens":20,"cache_read_input_tokens":30,"output_tokens":40},"modelUsage":{}}"#;
    let o = parse(old);
    assert_eq!((o.input, o.cw, o.cr, o.out, o.turns, o.text.as_str()), (11, 22, 33, 44, 3, "b"));
    // a later result with `modelUsage` holds all that came before it
    let mixed = format!("{}\n{}", old.lines().next().unwrap(), result(3, 0.1, [9, 9, 9, 9], &[("m", [7, 7, 7, 7])], "c"));
    assert_eq!(parse(&mixed).out, 7);
    // none of them says what its model takes at most
    assert_eq!((o.window, parse(&s).window, parse(&mixed).window), (0, 0, 0));
}

/// A result says what each model takes at most. The one that read the most did the work: that is what the session
/// can hold. A later result that does not say it leaves what was said.
#[test]
fn a_result_says_what_the_model_that_did_the_work_takes() {
    let says = |models: &str| format!(r#"{{"type":"result","is_error":false,"num_turns":1,"result":"OK","usage":{{}},"modelUsage":{{{models}}}}}"#);
    let one = says(r#""claude-opus-5-6":{"inputTokens":398,"outputTokens":4,"contextWindow":1000000,"maxOutputTokens":128000}"#);
    assert_eq!(parse(&one).window, 1_000_000);
    let two = says(r#""claude-haiku-5-5":{"inputTokens":20,"outputTokens":4,"contextWindow":200000},"claude-opus-5-6":{"inputTokens":3,"cacheReadInputTokens":90000,"cacheCreationInputTokens":500,"outputTokens":4,"contextWindow":1000000}"#);
    assert_eq!(parse(&two).window, 1_000_000);
    let small = says(r#""claude-haiku-5-5":{"inputTokens":398,"outputTokens":4,"contextWindow":200000}"#);
    assert_eq!(parse(&small).window, 200_000);
    assert_eq!(parse(&format!("{small}\n{}", says(r#""claude-haiku-5-5":{"inputTokens":400,"outputTokens":4}"#))).window, 200_000);
    assert_eq!(parse(&says(r#""m":{"inputTokens":1,"contextWindow":0}"#)).window, 0);
}

/// What a session has used so far never shrinks: a later result that says nothing (a crash) does not undo it.
#[test]
fn a_result_that_says_nothing_undoes_nothing() {
    let s = [result(3, 0.2, [1, 1, 1, 1], &[("m", [10, 20, 30, 40])], "a"), result(1, 0.0, [0, 0, 0, 0], &[("m", [0, 0, 0, 0])], "crashed")].join("\n");
    let o = parse(&s);
    assert_eq!((o.input, o.cw, o.cr, o.out, o.turns, o.text.as_str()), (10, 20, 30, 40, 4, "crashed"));
}

#[test]
fn a_refused_request_still_reports_every_window() {
    // Claude Code 2.1.337, a request on fable on an account whose window for fable is full (exit 1): the result is
    // an error with the words of the refusal, and the windows are all there, the full one marked
    let s = r#"{"type":"system","subtype":"init","model":"claude-fable-5-2","tools":[],"apiKeySource":"none"}
{"type":"rate_limit_event","rate_limit_info":{"status":"rejected","resetsAt":1797066000,"rateLimitType":"seven_day_overage_included","overageStatus":"rejected","overageDisabledReason":"org_level_disabled","isUsingOverage":false,"unifiedWindows":{"seven_day":{"utilization":0.62,"resetsAt":1797066000,"status":"allowed"},"seven_day_overage_included":{"utilization":1,"resetsAt":1797066000,"status":"rejected","surpassedThreshold":1}}}}
{"type":"assistant","message":{"model":"<synthetic>","id":"msg_x","role":"assistant","content":[{"type":"text","text":"You've hit your Fable limit · resets Dec 12 at 6pm (Asia/Tokyo). Switch to another model to continue."}],"usage":{"input_tokens":0,"cache_creation_input_tokens":0,"cache_read_input_tokens":0,"output_tokens":0}},"error":"rate_limit"}
{"type":"result","subtype":"success","is_error":true,"num_turns":1,"total_cost_usd":0,"result":"You've hit your Fable limit · resets Dec 12 at 6pm (Asia/Tokyo). Switch to another model to continue.","usage":{"input_tokens":0,"cache_creation_input_tokens":0,"cache_read_input_tokens":0,"output_tokens":0},"api_error_status":429}"#;
    let o = parse(s);
    assert!(o.result && o.error && o.limited && !o.auth);
    assert_eq!((o.input, o.out, o.cost), (0, 0, 0.0));
    assert!(o.text.starts_with("You've hit your Fable limit"));
    assert_eq!(o.api_error, "rate_limit");
    assert_eq!(o.wins.iter().map(|(k, w)| (k.as_str(), w.util, w.reset, w.status.as_deref())).collect::<Vec<_>>(), [("seven_day", Some(62.0), Some(1797066000.0), Some("allowed")), ("seven_day_overage_included", Some(100.0), Some(1797066000.0), Some("rejected"))]);
    // a request that was served, on fable: the same two windows, none of them full
    let served = r#"{"type":"rate_limit_event","rate_limit_info":{"status":"allowed","resetsAt":1796990400,"rateLimitType":"seven_day","overageStatus":"rejected","overageDisabledReason":"org_level_disabled","isUsingOverage":false,"unifiedWindows":{"seven_day":{"utilization":0.29,"resetsAt":1796990400,"status":"allowed"},"seven_day_overage_included":{"utilization":0.32,"resetsAt":1796990400,"status":"allowed"}}}}
{"type":"result","subtype":"success","is_error":false,"num_turns":1,"total_cost_usd":0.003344,"result":"OK","usage":{"input_tokens":398,"cache_creation_input_tokens":0,"cache_read_input_tokens":0,"output_tokens":4}}"#;
    let o = parse(served);
    assert!(o.result && !o.error && !o.limited && !o.auth);
    assert_eq!((o.input, o.out, o.wins["seven_day"].util, o.wins["seven_day_overage_included"].util), (398, 4, Some(29.0), Some(32.0)));
}

/// Recordings of Claude Code 2.1.358, each of one small request with a made-up credential, cut down to the lines and
/// the fields that say something here; ids are replaced.
const REFUSED: [(&str, &str, &str, i64, &str); 7] = [
    ("a key in the environment", include_str!("recorded/key-in-environment-refused.jsonl"), "Invalid API key · Fix external API key", 401, "ANTHROPIC_API_KEY"),
    ("a key by a helper, tried again first", include_str!("recorded/key-by-helper-refused.jsonl"), "Invalid API key · Fix external API key", 401, "apiKeyHelper"),
    ("a key, after the lines of a hook", include_str!("recorded/hooks-before-init.jsonl"), "Invalid API key · Fix external API key", 401, "ANTHROPIC_API_KEY"),
    ("a token", include_str!("recorded/token-refused.jsonl"), "Failed to authenticate. API Error: 401 OAuth access token is invalid.", 401, "none"),
    ("a key under the token's name", include_str!("recorded/key-under-the-tokens-name.jsonl"), "Not logged in · Please run /login", 401, "none"),
    ("a token in bare mode, which is not read", include_str!("recorded/bare-token-not-read.jsonl"), "Not logged in · Please run /login", 0, "none"),
    ("no login, no token and no key", include_str!("recorded/not-signed-in.jsonl"), "Not logged in · Please run /login", 0, "none"),
];

/// A refused credential is known by what Claude Code reports of it, in whatever words: a key or a token that the API
/// refuses, and a session that has nothing it can sign in with. Of these words only the token's were known before.
///
/// A session with nothing to sign in with sends no request: there is no status, and Claude Code says
/// `no_credential`. Where kfk gave it a token, that token was not read, and nobody refused it. Nor was the token
/// refused where the session had a key of its own, which goes before a token: Claude Code says on its first line
/// where a key came from.
#[test]
fn a_refused_credential_is_known_by_what_claude_code_reports() {
    for (what, stream, words, status, source) in REFUSED {
        let o = parse(stream);
        assert!(o.result && o.error && o.auth && !o.limited, "{what}");
        assert_eq!((o.text.as_str(), o.api_error.as_str(), o.api_status), (words, "authentication_failed", status), "{what}");
        assert_eq!((o.input, o.out, o.turns, o.cost), (0, 0, 1, 0.0), "{what}");
        // The token that kfk handed over was refused only where a request was sent and the session had no key of
        // its own. With none handed over, any of these is the refusal of what Claude Code itself is set up with.
        assert_eq!((o.unsent, o.key_source.as_str()), (status == 0, source), "{what}");
        assert_eq!((o.refused(true), o.refused(false)), (status != 0 && source == "none", true), "{what}");
    }
    // what is known of a refusal: that a key was refused is said where Claude Code's words are missing too
    assert_eq!((parse(REFUSED[1].1).refusal().as_str(), parse(REFUSED[6].1).refusal().as_str()), ("the key from apiKeyHelper: Invalid API key · Fix external API key", "Not logged in · Please run /login"));
    let cut: Vec<&str> = REFUSED[1].1.lines().filter(|l| !l.contains(r#""type":"result""#)).collect();
    assert_eq!(parse(&cut.join("\n")).refusal(), "the key from apiKeyHelper");
    // what a refusal that is not the token's says of itself
    assert_eq!(parse(REFUSED[5].1).not_the_token(), "Claude Code sent no request: it did not read the token it was given");
    assert_eq!(parse(REFUSED[1].1).not_the_token(), "Claude Code used a key of its own in place of the token it was given (apiKeyHelper), and that key was refused");
    // a Claude Code that does not say where a key came from: a refusal is taken for the token's, as it was
    let unsaid = r#"{"type":"assistant","message":{"id":"m","usage":{}},"error":"authentication_failed","api_error_status":401}
{"type":"result","is_error":true,"result":"no","api_error_status":401}"#;
    assert!(parse(unsaid).key_source.is_empty() && parse(unsaid).refused(true));
    // The key that `/login` keeps for a Console account is part of the saved login: a token goes before it, so the
    // token is what was refused.
    let console = include_str!("recorded/token-refused.jsonl").replace(r#""apiKeySource":"none""#, r#""apiKeySource":"/login managed key""#);
    assert!(parse(&console).key_source == "/login managed key" && parse(&console).refused(true));
    // a Claude Code that names no status and does not say `no_credential` either: no request was answered
    let older = include_str!("recorded/not-signed-in.jsonl").replace(r#","api_error":"no_credential""#, "");
    assert!(!older.contains("no_credential") && parse(&older).unsent);
    // and one that names no status, but whose words do: that request was answered, and the token refused
    let worded = include_str!("recorded/token-refused.jsonl").lines().filter(|l| !l.contains("api_retry")).collect::<Vec<_>>().join("\n").replace(r#""api_error_status":401,"#, "");
    let o = parse(&worded);
    assert_eq!((o.api_error.as_str(), o.api_status, o.unsent, o.refused(true)), ("authentication_failed", 0, false, true));
    // one that says it on the result alone
    let on_the_result = r#"{"type":"assistant","message":{"id":"m","usage":{}},"error":"authentication_failed","api_error_status":401}
{"type":"result","is_error":true,"result":"Not logged in","api_error":"no_credential"}"#;
    assert!(parse(on_the_result).unsent);
    // nothing but a refused credential is "not sent": an error of another kind with no status is not
    let other = r#"{"type":"assistant","message":{"id":"m","usage":{}},"error":"server_error"}
{"type":"result","is_error":true,"result":"no"}"#;
    assert!(!parse(other).unsent && !parse(other).auth);
    // a refusal for a usage limit is an error of the API of another kind
    let full = r#"{"type":"assistant","message":{"id":"m","usage":{}},"error":"rate_limit"}
{"type":"result","is_error":true,"result":"You've hit your weekly limit"}"#;
    let o = parse(full);
    assert_eq!((o.api_error.as_str(), o.api_status, o.auth), ("rate_limit", 0, false));
}

/// A helper that fails gives Claude Code no key at all. The status is 401 again, but the error is of another kind:
/// no credential was refused, and nothing is known of the account.
#[test]
fn a_helper_that_fails_is_no_refused_credential() {
    let o = parse(include_str!("recorded/helper-fails.jsonl"));
    assert!(o.result && o.error && !o.auth && !o.limited);
    assert_eq!((o.api_error.as_str(), o.api_status), ("invalid_request", 401));
    assert!(o.text.starts_with("Your apiKeyHelper script is failing"), "{}", o.text);
}

/// What a run ended on is what its last message and its result say. One that was refused and then served did not end
/// on the refusal; and where the message and the result both name a status, the result's stands.
#[test]
fn only_the_end_of_a_run_says_what_it_ended_on() {
    let refused = r#"{"type":"assistant","message":{"id":"m1","usage":{}},"error":"authentication_failed","api_error_status":401}"#;
    let ended = |lines: &[&str]| {
        let o = parse(&lines.join("\n"));
        (o.api_error, o.api_status, o.auth)
    };
    let served = said("m2", [3, 0, 0, 2]);
    // refused, and that was the end
    assert_eq!(ended(&[refused, r#"{"type":"result","is_error":true,"result":"no"}"#]), ("authentication_failed".to_string(), 401, true));
    // refused, then served: a result that is no error ended on none
    assert_eq!(ended(&[refused, &served, r#"{"type":"result","is_error":false,"result":"OK"}"#]), (String::new(), 0, false));
    assert_eq!(ended(&[refused, r#"{"type":"result","is_error":false,"result":"OK","api_error_status":401}"#]), (String::new(), 0, false));
    // refused, then served, then an error that is none of the API: the refusal is not what it ended on
    assert_eq!(ended(&[refused, &served, r#"{"type":"result","is_error":true,"result":"the turn limit was reached"}"#]), (String::new(), 0, false));
    // the result's status stands where it names one
    assert_eq!(ended(&[refused, r#"{"type":"result","is_error":true,"result":"no","api_error":"token_revoked","api_error_status":403}"#]), ("authentication_failed".to_string(), 403, true));
    assert_eq!(ended(&[r#"{"type":"assistant","message":{"id":"m1","usage":{}},"error":"server_error"}"#, r#"{"type":"result","is_error":true,"result":"no","api_error_status":529}"#]), ("server_error".to_string(), 529, false));
}

/// Claude Code gives a 403 the kind of a refused credential whatever answered it. A firewall's page, a policy or a
/// network location that is not served says nothing of the account, no sign-in changes it, and every account would
/// meet it alike: it is a refusal only where Claude Code says that the token was revoked, or its words name the
/// token or OAuth.
#[test]
fn a_403_that_is_no_answer_to_the_credential_is_no_refusal() {
    let ends = |error: &str, kind: &str, status: i64, words: &str| {
        let line = |t: &str, rest: &str| format!(r#"{{"type":"{t}"{rest},"api_error":"{kind}","api_error_status":{status}}}"#);
        let o = parse(&[line("assistant", &format!(r#","message":{{"id":"m","usage":{{}}}},"error":"{error}""#)), line("result", &format!(r#","is_error":true,"result":"{words}""#))].join("\n"));
        assert_eq!((o.api_error.as_str(), o.api_kind.as_str(), o.api_status, o.said()), (error, kind, status, words));
        assert_eq!(o.auth, o.refused(true), "{words}");
        assert_eq!(o.refusal(), if [error, kind].contains(&"oauth_org_not_allowed") { format!("its plan or organization does not allow this sign-in: {words}") } else { words.to_string() });
        o.auth
    };
    assert!(!ends("authentication_failed", "request_forbidden", 403, "API Error: 403 Blocked by your network. Token of the page: 1"));
    assert!(!ends("authentication_failed", "network_edge_blocked", 403, "API Error: 403 Request not allowed"));
    assert!(!ends("authentication_failed", "", 403, "API Error: 403 <html>Forbidden</html>"));
    assert!(ends("authentication_failed", "token_revoked", 403, "Please run /login"));
    assert!(ends("authentication_failed", "", 403, "API Error: 403 OAuth token has been revoked"));
    // an account whose plan or organization does not allow its sign-in is refused, by either field
    assert!(ends("oauth_org_not_allowed", "", 403, "Your organization does not have access"));
    assert!(ends("authentication_failed", "oauth_org_not_allowed", 403, "Your organization does not have access"));
}

/// The words are read only where Claude Code reports no kind of error, and not those of a run that was cut off at its
/// work: a "401" in them is what the agent read or wrote.
#[test]
fn a_401_in_what_an_agent_wrote_is_no_refused_credential() {
    let at_work = said("m1", [3, 0, 0, 2]) + "\nthe page answers 401 to everyone";
    assert!(!parse(&at_work).result && !parse(&at_work).auth);
    let other = r#"{"type":"assistant","message":{"id":"m","usage":{}},"error":"invalid_request"}
{"type":"result","is_error":true,"result":"messages.401.content: text is empty"}"#;
    assert!(!parse(other).auth);
    // with nothing but the words to go by, they are read
    assert!(parse("API Error: 401 OAuth access token is invalid").auth);
    assert!(parse(r#"{"type":"result","is_error":true,"result":"API Error: 401 OAuth access token is invalid"}"#).auth);
    assert_eq!(parse("API Error: 401 OAuth access token is invalid").said(), "");
}

/// A run that was cut off while Claude Code tried a refused credential again and again has no message and no result.
/// Its tries name the kind and the status, and it ended on the last of them.
#[test]
fn a_run_cut_off_while_a_refused_credential_is_tried_again() {
    let o = parse(include_str!("recorded/cut-off-while-retrying.jsonl"));
    assert!(!o.result && !o.error && o.auth && !o.unsent && !o.limited);
    assert_eq!((o.api_error.as_str(), o.api_status), ("authentication_failed", 401));
    // a try that was then served: the run did not end on it
    let served = format!("{}\n{}", include_str!("recorded/cut-off-while-retrying.jsonl").trim_end(), said("m1", [3, 0, 0, 2]));
    let o = parse(&served);
    assert_eq!((o.api_error.as_str(), o.api_status, o.unsent, o.auth), ("", 0, false, false));
}

/// A run that was cut off after the message that names the kind, and before its result: the message has said it,
/// also where no known word is in what was printed.
#[test]
fn a_run_cut_off_before_its_result_ended_on_what_its_last_message_says() {
    let cut: Vec<&str> = include_str!("recorded/not-signed-in.jsonl").lines().take(2).collect();
    let o = parse(&cut.join("\n"));
    assert!(!o.result && !o.error && o.auth && o.unsent);
    assert_eq!((o.api_error.as_str(), o.api_status), ("authentication_failed", 0));
}

/// A session that Claude Code ended at the limit that it was given for its cost says so in a field of its own. (Printed
/// by 2.1.358 for a stand-in of the API that named large numbers of tokens.)
#[test]
fn a_session_that_reached_the_limit_of_its_cost_is_known_by_that() {
    let o = parse(include_str!("recorded/budget-reached.jsonl"));
    assert_eq!((o.over_budget, o.result, o.error, o.auth, o.limited, o.cost, o.text.as_str()), (true, true, true, false, false, 0.68175, "Reached maximum budget ($0.5)"));
    assert!(!parse(r#"{"type":"result","is_error":false,"result":"done"}"#).over_budget);
    // (an amount that reads like an error of the API is none)
    let o = parse(r#"{"type":"result","subtype":"error_max_budget_usd","is_error":true,"errors":["Reached maximum budget ($429)"]}"#);
    assert_eq!((o.over_budget, o.auth, o.limited), (true, false, false));
}

/// What went wrong in a session that ended on another error is no word of the server on the account: a page that answered
/// 401 or 429 to a tool stands there too.
#[test]
fn the_errors_that_a_session_met_on_its_way_are_not_read_as_a_refusal() {
    let o = parse(r#"{"type":"result","subtype":"error_during_execution","is_error":true,"errors":["Request failed with status code 401","429 Too Many Requests"]}"#);
    assert_eq!((o.error, o.auth, o.limited, o.text.as_str()), (true, false, false, ""));
}
