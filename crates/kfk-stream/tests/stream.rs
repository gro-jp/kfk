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
    // cut short after its second result: what followed is counted from its message, once
    let cut: Vec<&str> = s.lines().take(7).collect();
    let o = parse(&cut.join("\n"));
    assert_eq!((o.input, o.cw, o.cr, o.out, o.turns, o.text.as_str()), (16 + 6, 18484 + 721, 184135 + 61322, 1742 + 1, 7 + 1, "still waiting"));
    // cut short before its first result: a message counts at the most it was seen to use, not at its last line
    let o = parse(&s.lines().take(3).collect::<Vec<_>>().join("\n"));
    assert_eq!((o.input, o.cw, o.out, o.turns, o.result), (8, 16980, 9, 1, false));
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
    assert_eq!(o.wins.iter().map(|(k, w)| (k.as_str(), w.util, w.reset, w.status.as_deref())).collect::<Vec<_>>(), [("seven_day", Some(62.0), Some(1797066000.0), Some("allowed")), ("seven_day_overage_included", Some(100.0), Some(1797066000.0), Some("rejected"))]);
    // a request that was served, on fable: the same two windows, none of them full
    let served = r#"{"type":"rate_limit_event","rate_limit_info":{"status":"allowed","resetsAt":1796990400,"rateLimitType":"seven_day","overageStatus":"rejected","overageDisabledReason":"org_level_disabled","isUsingOverage":false,"unifiedWindows":{"seven_day":{"utilization":0.29,"resetsAt":1796990400,"status":"allowed"},"seven_day_overage_included":{"utilization":0.32,"resetsAt":1796990400,"status":"allowed"}}}}
{"type":"result","subtype":"success","is_error":false,"num_turns":1,"total_cost_usd":0.003344,"result":"OK","usage":{"input_tokens":398,"cache_creation_input_tokens":0,"cache_read_input_tokens":0,"output_tokens":4}}"#;
    let o = parse(served);
    assert!(o.result && !o.error && !o.limited && !o.auth);
    assert_eq!((o.input, o.out, o.wins["seven_day"].util, o.wins["seven_day_overage_included"].util), (398, 4, Some(29.0), Some(32.0)));
}
