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
    /// What kind of error of the API the run ended on, in Claude Code's own word for it (`authentication_failed`,
    /// `invalid_request`, ...): on the message that carries the error, or on the last try of a request that it was
    /// still trying again when the run was cut off. Empty: the run did not end on one, or a Claude Code that does
    /// not say.
    pub api_error: String,
    /// Claude Code's closer word for that error, where it has one (`api_error`: `no_credential`, `token_revoked`,
    /// `request_forbidden`, ...). Empty: it said none.
    pub api_kind: String,
    /// the HTTP status of that error, where one was given (a request that was never sent has none); 0: none
    pub api_status: i64,
    /// The run ended on `authentication_failed`, and no request was sent: Claude Code found nothing that it could
    /// sign in with. It says so (`no_credential`); one that does not say it names no status, as a field or in its
    /// words, which a request that was answered has.
    pub unsent: bool,
    /// Where the session's API key came from, as Claude Code says on its first line (`apiKeySource`): `none` when it
    /// has no key, and signs in with a token or with its login; else what gave it one (`apiKeyHelper`,
    /// `ANTHROPIC_API_KEY`, ...). Empty: a Claude Code that does not say.
    pub key_source: String,
    /// Claude Code ended the session at the limit that it was given for its cost (`--max-budget-usd`).
    pub over_budget: bool,
    /// What came after the last result, in a run that was cut short after it had given one: its input-token equivalents,
    /// and in how many messages. `cost` does not cover it (the token counts do).
    pub tail: (i64, i64),
}

impl Parsed {
    /// Whether the run says that the credential of its account was refused. `given`: kfk handed the session the
    /// account's token. The refusal is the token's only if the token is what was refused:
    /// - not one that was never sent (`unsent`): the session did not read it (Claude Code in a mode that takes no
    ///   token from its environment);
    /// - not where the session had a key of its own (`key_source`): a helper or a key that the owner's settings or
    ///   the repository's give Claude Code goes before the token, so it was that key the server refused.
    ///
    /// Neither says anything of the account. (A bearer token that the settings give the session goes before kfk's
    /// too, and Claude Code does not name it: its refusal reads like the token's.) With no token given, the session ran on what Claude Code itself is
    /// set up with, the login it has or a key of its owner's, and any refusal is that one's.
    pub fn refused(&self, given: bool) -> bool {
        self.auth && !(given && (self.unsent || self.own_key()))
    }

    /// The session had a key of its own, which goes before a token. (Not the key that `/login` keeps for a Console
    /// account: that one is part of the saved login, and a token goes before it.)
    fn own_key(&self) -> bool {
        matches!(self.key_source.as_str(), "apiKeyHelper" | "ANTHROPIC_API_KEY")
    }

    /// Whether what Claude Code reports of the last request is a refused credential. `named`: the words of the
    /// error name a token or OAuth.
    ///
    /// It gives a 403 the same kind as a 401 (`authentication_failed`), also one that is no answer to the
    /// credential: a firewall's or a proxy's page, a policy, a network location that is not served. No sign-in
    /// changes those, and every account would meet them alike. So a 403 is a refusal only where Claude Code says
    /// that the token was revoked, or the words name it.
    fn refusal_reported(&self, named: bool) -> bool {
        match (self.api_error.as_str(), self.api_kind.as_str(), self.api_status) {
            (_, "request_forbidden" | "network_edge_blocked", _) => false,
            // (the account's plan or organization does not allow its sign-in: another one to it changes nothing)
            ("oauth_org_not_allowed", _, _) | (_, "oauth_org_not_allowed", _) => true,
            ("authentication_failed", kind, 403) => kind == "token_revoked" || named,
            (error, _, _) => error == "authentication_failed",
        }
    }

    /// What is known of a refused credential, in words: what Claude Code said, and before it what its words do not
    /// always tell and its fields do, that a key of its settings was refused, or that the account may not sign in
    /// this way. (By that it is known who mends it: `kfk_usage::OWN_KEY`, `NOT_ALLOWED`.) Empty: nothing.
    pub fn refusal(&self) -> String {
        let what = if self.api_error == "oauth_org_not_allowed" || self.api_kind == "oauth_org_not_allowed" {
            kfk_usage::NOT_ALLOWED.to_string()
        } else if self.own_key() {
            format!("{}{}", kfk_usage::OWN_KEY, self.key_source)
        } else {
            String::new()
        };
        [what.as_str(), self.said()].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(": ")
    }

    /// what Claude Code said at the end of the run, in its first line; empty where there is no result
    pub fn said(&self) -> &str {
        if self.result { self.text.lines().next().unwrap_or_default().trim() } else { "" }
    }

    /// What happened where a session that was handed a token ended on a refusal that is not the token's
    /// (`auth`, and not `refused(true)`), in words.
    pub fn not_the_token(&self) -> String {
        match self.unsent {
            true => "Claude Code sent no request: it did not read the token it was given".to_string(),
            false => format!("Claude Code used a key of its own in place of the token it was given ({}), and that key was refused", self.key_source),
        }
    }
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
    let word = |d: &Value, k: &str| d.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    // whether the last request was served: the last message is no error
    let mut served = false;
    for line in text.lines() {
        let Ok(d) = serde_json::from_str::<Value>(line) else { continue };
        match d.get("type").and_then(Value::as_str) {
            Some("assistant") => {
                // (the last message decides what the run ended on: one that went on after an error of the API, and
                // said something else since, did not end on it)
                (o.api_error, o.api_kind, o.api_status) = (word(&d, "error"), word(&d, "api_error"), n(&d, "api_error_status"));
                served = o.api_error.is_empty();
                if let Some(u) = d.pointer("/message/usage") {
                    let id = d.pointer("/message/id").and_then(Value::as_str).map(String::from).unwrap_or_else(|| format!("#{}", seen.len()));
                    let now = [n(u, "input_tokens"), n(u, "cache_creation_input_tokens"), n(u, "cache_read_input_tokens"), n(u, "output_tokens")];
                    let was = seen.entry(id).or_default();
                    *was = [0, 1, 2, 3].map(|i| was[i].max(now[i]));
                }
            }
            Some("system") if d.get("subtype").and_then(Value::as_str) == Some("compact_boundary") => o.compactions += 1,
            Some("system") if d.get("subtype").and_then(Value::as_str) == Some("init") => o.key_source = word(&d, "apiKeySource"),
            // (A request that is tried again says why. A run that was cut off while it waited for the next try
            // ended on that: no message will say it.)
            Some("system") if d.get("subtype").and_then(Value::as_str) == Some("api_retry") => {
                (o.api_error, o.api_kind, o.api_status) = (word(&d, "error"), word(&d, "api_error"), n(&d, "error_status"));
                served = false;
            }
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
                o.over_budget = d.get("subtype").and_then(Value::as_str) == Some("error_max_budget_usd");
                // (A session that was ended at its limit has no last words, and names the limit elsewhere. Of any other end
                // that stands there too, but with whatever went wrong on the way, such as a page that answered 401.)
                let named = || d.get("errors").filter(|_| o.over_budget).and_then(Value::as_array).map(|all| all.iter().filter_map(Value::as_str).collect::<Vec<_>>().join("; "));
                o.text = d.get("result").and_then(Value::as_str).map(String::from).or_else(named).unwrap_or_default();
                o.error = d.get("is_error").and_then(Value::as_bool).unwrap_or(false);
                // (the result names the status and the closer word too; a result that is no error ended on none)
                let (kind, status) = (word(&d, "api_error"), n(&d, "api_error_status"));
                if !o.error {
                    (o.api_error, o.api_kind, o.api_status) = (String::new(), String::new(), 0);
                }
                if o.error && !kind.is_empty() {
                    o.api_kind = kind;
                }
                if o.error && status != 0 {
                    o.api_status = status;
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
    if o.result {
        o.tail = (after.iter().map(|u| kfk_util::weighted(u[0], u[1], u[2], u[3])).sum(), after.len() as i64);
    }
    if !o.result {
        o.text = kfk_util::tail_lines(text, 30, 1500);
    }
    // (one that was ended at the limit of its cost was refused nothing, whatever amount it names)
    if o.error && !o.over_budget || !o.result {
        let auth = Regex::new(r"\b401\b|access token is invalid|authentication_error|Invalid bearer token").unwrap();
        let lim = Regex::new(r"(?i)usage limit|rate limit|limit reached|\b429\b").unwrap();
        let names = Regex::new(r"(?i)\boauth\b|\btoken\b").unwrap();
        // A refused credential is known by what Claude Code reports of it, whatever words it puts on it ("Invalid
        // API key", "Not logged in", "OAuth access token is invalid"). The words are read only where it reports no
        // kind of error: a Claude Code that has no such field, and a run that was cut off before it said anything.
        // Not those of a run that was cut off at its work: a "401" in them is what the agent read or wrote.
        let worded = auth.is_match(&o.text);
        let at_work = served && !o.result;
        o.auth = if o.api_error.is_empty() { worded && !at_work } else { o.refusal_reported(names.is_match(&o.text)) };
        o.unsent = o.api_error == "authentication_failed" && (o.api_kind == "no_credential" || o.api_status == 0 && !worded);
        o.limited = o.limited || lim.is_match(&o.text);
    }
    o
}
