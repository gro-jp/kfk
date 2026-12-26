//! what one `claude -p --output-format stream-json` run left behind
use kfk_usage::{Win, Wins};
use regex::Regex;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default, Debug)]
pub struct Parsed {
    pub input: i64,
    pub cw: i64,
    pub cr: i64,
    pub out: i64,
    pub cost: f64,
    pub turns: i64,
    pub text: String,
    pub error: bool,
    pub result: bool,
    pub limited: bool,
    pub auth: bool,
    pub wins: Wins,
    /// how often the session was compacted
    pub compactions: i64,
    /// what the model that did the work takes at most, in tokens, where a result said it; 0: none did
    pub window: i64,
    /// What kind of error of the API the run ended on, in Claude Code's own word for it on the message that carries
    /// the error (`authentication_failed`, `invalid_request`, ...). Empty: the run did not end on one, or a Claude
    /// Code that does not say.
    pub api_error: String,
    /// the HTTP status of that error, where one was given (a request that was never sent has none); 0: none
    pub api_status: i64,
}

fn n(v: &Value, k: &str) -> i64 {
    v.get(k).and_then(Value::as_i64).unwrap_or(0)
}

pub fn wins_from_event(info: &Value) -> Wins {
    let one = |w: &Value| Win {
        util: w.get("utilization").and_then(Value::as_f64).map(|u| (u * 1000.0).round() / 10.0),
        reset: w.get("resetsAt").and_then(Value::as_f64),
        status: w.get("status").and_then(Value::as_str).map(String::from),
    };
    match info.get("unifiedWindows").and_then(Value::as_object) {
        Some(m) if !m.is_empty() => m.iter().map(|(k, w)| (k.clone(), one(w))).collect(),
        _ => [(info.get("rateLimitType").and_then(Value::as_str).unwrap_or("unknown").to_string(), one(info))].into_iter().collect(),
    }
}

/// input, cache write, cache read, output
type Tok = [i64; 4];

fn plus(a: Tok, b: Tok) -> Tok {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2], a[3] + b[3]]
}

/// What a run used and said. A run that background work wakes again prints a result for each turn: each result's
/// `modelUsage` (and its cost) covers the whole run so far, per model, and its `usage` that turn alone; the turns add
/// up. What came after the last result (a run that was cut short) is counted from its messages, each once, at the most
/// it was seen to use: their output is a lower bound, as a message's output is printed before it is written.
pub fn parse(text: &str) -> Parsed {
    let mut o = Parsed::default();
    let mut seen: BTreeMap<String, Tok> = BTreeMap::new();
    let (mut upto, mut so_far, mut each): (BTreeSet<String>, Option<Tok>, Tok) = (BTreeSet::new(), None, [0; 4]);
    for line in text.lines() {
        let Ok(d) = serde_json::from_str::<Value>(line) else { continue };
        match d.get("type").and_then(Value::as_str) {
            Some("assistant") => {
                // (the last message decides what the run ended on: one that went on after an error of the API, and
                // said something else since, did not end on it)
                o.api_error = d.get("error").and_then(Value::as_str).unwrap_or("").to_string();
                o.api_status = n(&d, "api_error_status");
                if let Some(u) = d.pointer("/message/usage") {
                    let id = d.pointer("/message/id").and_then(Value::as_str).map(String::from).unwrap_or_else(|| format!("#{}", seen.len()));
                    let now = [n(u, "input_tokens"), n(u, "cache_creation_input_tokens"), n(u, "cache_read_input_tokens"), n(u, "output_tokens")];
                    let was = seen.entry(id).or_default();
                    *was = [0, 1, 2, 3].map(|i| was[i].max(now[i]));
                }
            }
            Some("system") if d.get("subtype").and_then(Value::as_str) == Some("compact_boundary") => o.compactions += 1,
            Some("rate_limit_event") => {
                let info = d.get("rate_limit_info").cloned().unwrap_or(Value::Null);
                o.wins.extend(wins_from_event(&info));
                if info.get("status").and_then(Value::as_str) == Some("rejected") {
                    o.limited = true;
                }
            }
            Some("result") => {
                let u = d.get("usage").cloned().unwrap_or(Value::Null);
                o.result = true;
                o.turns += n(&d, "num_turns");
                o.cost = d.get("total_cost_usd").and_then(Value::as_f64).unwrap_or(0.0);
                o.text = d.get("result").and_then(Value::as_str).unwrap_or("").to_string();
                o.error = d.get("is_error").and_then(Value::as_bool).unwrap_or(false);
                // (the result names the status too; a result that is no error ended on none)
                match (o.error, n(&d, "api_error_status")) {
                    (false, _) => (o.api_error, o.api_status) = (String::new(), 0),
                    (true, 0) => {}
                    (true, status) => o.api_status = status,
                }
                each = plus(each, [n(&u, "input_tokens"), n(&u, "cache_creation_input_tokens"), n(&u, "cache_read_input_tokens"), n(&u, "output_tokens")]);
                // (a stream of a Claude Code that gives no `modelUsage` has each turn's `usage` to add up)
                let models = d.get("modelUsage").and_then(Value::as_object).filter(|m| !m.is_empty());
                // (of several models, the one that read the most did the work: the others were asked small things)
                let read = |v: &&Value| n(v, "inputTokens") + n(v, "cacheCreationInputTokens") + n(v, "cacheReadInputTokens");
                if let Some(w) = models.and_then(|m| m.values().max_by_key(read)).map(|v| n(v, "contextWindow")).filter(|w| *w > 0) {
                    o.window = w;
                }
                let now = models.map(|m| m.values().fold([0; 4], |a, v| plus(a, [n(v, "inputTokens"), n(v, "cacheCreationInputTokens"), n(v, "cacheReadInputTokens"), n(v, "outputTokens")])));
                // (what a session has used so far never shrinks: a result of a crash that says nothing does not undo it)
                so_far = match (so_far, now) { (Some(a), Some(b)) => Some([0, 1, 2, 3].map(|i| a[i].max(b[i]))), (a, b) => b.or(a) };
                upto = seen.keys().cloned().collect();
            }
            _ => {}
        }
    }
    let after: Vec<Tok> = seen.iter().filter(|(id, _)| !upto.contains(*id)).map(|(_, u)| *u).collect();
    let [input, cw, cr, out] = after.iter().fold(if o.result { so_far.unwrap_or(each) } else { [0; 4] }, |a, u| plus(a, *u));
    (o.input, o.cw, o.cr, o.out, o.turns) = (input, cw, cr, out, o.turns + after.len() as i64);
    if !o.result {
        o.text = kfk_util::tail_lines(text, 30, 1500);
    }
    if o.error || !o.result {
        let auth = Regex::new(r"\b401\b|access token is invalid|authentication_error|Invalid bearer token").unwrap();
        let lim = Regex::new(r"(?i)usage limit|rate limit|limit reached|\b429\b").unwrap();
        // A refused credential is known by what Claude Code reports of it, whatever words it puts on it ("Invalid
        // API key", "Not logged in", "OAuth access token is invalid"); the words are still read, for a Claude Code
        // that reports no such field and for a run that was cut off before it said anything.
        o.auth = o.api_error == "authentication_failed" || auth.is_match(&o.text);
        o.limited = o.limited || lim.is_match(&o.text);
    }
    o
}
