//! A `claude` that answers the small call of `kfk_engine::probe` by the token and the model it is given, with what
//! the real one printed, and what a test needs around it.
#![allow(dead_code)]
use kfk_store::Store;
use kfk_token::{FileVault, Vault};
use std::os::unix::fs::PermissionsExt;
use std::sync::{Mutex, MutexGuard};

// What Claude Code 2.1.337 printed for the small call, measured on 2026-12-06. Trimmed: session ids, paths and the
// lists of tools and plugins are left out. The values are as measured, but for when the windows reset: those are
// put a few days after the test runs (`RESET`, `LATER`, `SOONER`), so that no window is over before it is read.
// (What each model takes at most is as a later Claude Code reports it with a result, `modelUsage`; the opus here
// takes 200000, so that the two can be told apart.)
/// on fable, on an account with room (exit 0): the general window and fable's own
pub const FABLE_ROOM: &str = r#"{"type":"system","subtype":"init","model":"claude-fable-5-2","tools":[],"apiKeySource":"none"}
{"type":"assistant","message":{"model":"claude-fable-5-2","id":"msg_x","role":"assistant","content":[{"type":"text","text":"OK"}],"usage":{"input_tokens":398,"cache_creation_input_tokens":0,"cache_read_input_tokens":0,"output_tokens":4}}}
{"type":"rate_limit_event","rate_limit_info":{"status":"allowed","resetsAt":RESET,"rateLimitType":"seven_day","overageStatus":"rejected","overageDisabledReason":"org_level_disabled","isUsingOverage":false,"unifiedWindows":{"seven_day":{"utilization":GENERAL,"resetsAt":RESET,"status":"allowed"},"seven_day_overage_included":{"utilization":FABLE,"resetsAt":RESET,"status":"allowed"}}}}
{"type":"result","subtype":"success","is_error":false,"num_turns":1,"total_cost_usd":0.003344,"result":"OK","usage":{"input_tokens":398,"cache_creation_input_tokens":0,"cache_read_input_tokens":0,"output_tokens":4},"modelUsage":{"claude-fable-5-2":{"inputTokens":398,"outputTokens":4,"cacheReadInputTokens":0,"cacheCreationInputTokens":0,"contextWindow":1000000,"maxOutputTokens":128000}}}
"#;
/// on fable, on an account whose window for fable is full and whose general weekly window is at 62% (exit 1)
pub const FABLE_FULL: &str = r#"{"type":"system","subtype":"init","model":"claude-fable-5-2","tools":[],"apiKeySource":"none"}
{"type":"rate_limit_event","rate_limit_info":{"status":"rejected","resetsAt":LATER,"rateLimitType":"seven_day_overage_included","overageStatus":"rejected","overageDisabledReason":"org_level_disabled","isUsingOverage":false,"unifiedWindows":{"seven_day":{"utilization":0.62,"resetsAt":LATER,"status":"allowed"},"seven_day_overage_included":{"utilization":1,"resetsAt":LATER,"status":"rejected","surpassedThreshold":1}}}}
{"type":"assistant","message":{"model":"<synthetic>","id":"msg_x","role":"assistant","content":[{"type":"text","text":"You've hit your Fable limit · resets Dec 12 at 6pm (Asia/Tokyo). Switch to another model to continue."}],"usage":{"input_tokens":0,"cache_creation_input_tokens":0,"cache_read_input_tokens":0,"output_tokens":0}},"error":"rate_limit"}
{"type":"result","subtype":"success","is_error":true,"num_turns":1,"total_cost_usd":0,"result":"You've hit your Fable limit · resets Dec 12 at 6pm (Asia/Tokyo). Switch to another model to continue.","usage":{"input_tokens":0,"cache_creation_input_tokens":0,"cache_read_input_tokens":0,"output_tokens":0},"api_error_status":429}
"#;
/// on fable, on an account whose general weekly window is full and whose window for fable is at 2% (exit 1)
pub const FABLE_WEEK_FULL: &str = r#"{"type":"system","subtype":"init","model":"claude-fable-5-2","tools":[],"apiKeySource":"none"}
{"type":"rate_limit_event","rate_limit_info":{"status":"rejected","resetsAt":SOONER,"rateLimitType":"seven_day","overageStatus":"rejected","overageDisabledReason":"org_level_disabled","isUsingOverage":false,"unifiedWindows":{"seven_day":{"utilization":1,"resetsAt":SOONER,"status":"rejected","surpassedThreshold":1},"seven_day_overage_included":{"utilization":0.02,"resetsAt":SOONER,"status":"allowed"}}}}
{"type":"assistant","message":{"model":"<synthetic>","id":"msg_x","role":"assistant","content":[{"type":"text","text":"You've hit your weekly limit · resets Dec 7 at 4pm (Asia/Tokyo)"}],"usage":{"input_tokens":0,"cache_creation_input_tokens":0,"cache_read_input_tokens":0,"output_tokens":0}},"error":"rate_limit"}
{"type":"result","subtype":"success","is_error":true,"num_turns":1,"total_cost_usd":0,"result":"You've hit your weekly limit · resets Dec 7 at 4pm (Asia/Tokyo)","usage":{"input_tokens":0,"cache_creation_input_tokens":0,"cache_read_input_tokens":0,"output_tokens":0},"api_error_status":429}
"#;
/// on opus (or haiku, or sonnet), on an account with room (exit 0): only the general window is reported
pub const OTHER_ROOM: &str = r#"{"type":"system","subtype":"init","model":"claude-opus-5-5","tools":[],"apiKeySource":"none"}
{"type":"assistant","message":{"model":"claude-opus-5-5","id":"msg_x","role":"assistant","content":[{"type":"text","text":"OK"}],"usage":{"input_tokens":398,"cache_creation_input_tokens":0,"cache_read_input_tokens":0,"output_tokens":4}}}
{"type":"rate_limit_event","rate_limit_info":{"status":"allowed","resetsAt":RESET,"rateLimitType":"seven_day","overageStatus":"rejected","overageDisabledReason":"org_level_disabled","isUsingOverage":false,"unifiedWindows":{"seven_day":{"utilization":GENERAL,"resetsAt":RESET,"status":"allowed"}}}}
{"type":"result","subtype":"success","is_error":false,"num_turns":1,"total_cost_usd":0.001672,"result":"OK","usage":{"input_tokens":398,"cache_creation_input_tokens":0,"cache_read_input_tokens":0,"output_tokens":4},"modelUsage":{"claude-opus-5-5":{"inputTokens":398,"outputTokens":4,"cacheReadInputTokens":0,"cacheCreationInputTokens":0,"contextWindow":200000,"maxOutputTokens":128000}}}
"#;
/// on opus, haiku or sonnet, on an account whose general weekly window is full (exit 1)
pub const OTHER_WEEK_FULL: &str = r#"{"type":"system","subtype":"init","model":"claude-haiku-5-5","tools":[],"apiKeySource":"none"}
{"type":"rate_limit_event","rate_limit_info":{"status":"rejected","resetsAt":SOONER,"rateLimitType":"seven_day","overageStatus":"rejected","overageDisabledReason":"org_level_disabled","isUsingOverage":false,"unifiedWindows":{"seven_day":{"utilization":1,"resetsAt":SOONER,"status":"rejected","surpassedThreshold":1}}}}
{"type":"assistant","message":{"model":"<synthetic>","id":"msg_x","role":"assistant","content":[{"type":"text","text":"You've hit your weekly limit · resets Dec 7 at 4pm (Asia/Tokyo)"}],"usage":{"input_tokens":0,"cache_creation_input_tokens":0,"cache_read_input_tokens":0,"output_tokens":0}},"error":"rate_limit"}
{"type":"result","subtype":"success","is_error":true,"num_turns":1,"total_cost_usd":0,"result":"You've hit your weekly limit · resets Dec 7 at 4pm (Asia/Tokyo)","usage":{"input_tokens":0,"cache_creation_input_tokens":0,"cache_read_input_tokens":0,"output_tokens":0},"api_error_status":429}
"#;

/// when the windows of the answers reset: in three days (`RESET`), five (`LATER`, the window for fable that is
/// full) and two (`SOONER`, a general window that is full)
pub fn resets() -> (f64, f64, f64) {
    let minute = (kfk_util::now() / 60.0).floor() * 60.0;
    (minute + 3.0 * 86400.0, minute + 5.0 * 86400.0, minute + 2.0 * 86400.0)
}

/// One test at a time sets `KFK_CLAUDE`, which is process-wide.
static ENV: Mutex<()> = Mutex::new(());

/// What a test that asks accounts has: its store, a file vault in it, and a fake `claude` named by `KFK_CLAUDE`
/// for as long as it is held.
pub struct Asking {
    pub s: Store,
    pub v: FileVault,
    _held: MutexGuard<'static, ()>,
}

/// A store, a file vault, and a `claude` that answers by token and model:
/// - `room` has room: 29% of the general window, and 32% of fable's own on fable; `half` 50% and 60%; `tight`
///   50% and 85% (within 15 points of node_max_util);
/// - `fable-full` is full for fable (the general window at 62%), and has room on another model;
/// - `week-full` is full for every model: its general window refused the request;
/// - `bad` has a token that is refused; `old` is a Claude Code that does not know the options of the call;
/// - `unread` is a token that Claude Code does not read: it says that it has nothing to sign in with;
/// - `slow` does not answer for ten minutes;
/// - any other token, and the saved login, has room as `room` has; the saved login says that it is not signed in
///   once the file `signed-out` is in the store's directory.
pub fn asking() -> Asking {
    let held = ENV.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let s = Store::temp();
    let kh = s.kh.clone();
    let (reset, later, sooner) = resets();
    let put = |name: &str, said: &str, general: &str, fable: &str| {
        let said = said.replace("RESET", &format!("{reset}")).replace("LATER", &format!("{later}")).replace("SOONER", &format!("{sooner}"));
        std::fs::write(format!("{kh}/{name}"), said.replace("GENERAL", general).replace("FABLE", fable)).unwrap();
    };
    put("room-fable", FABLE_ROOM, "0.29", "0.32");
    put("room-other", OTHER_ROOM, "0.29", "");
    put("half-fable", FABLE_ROOM, "0.5", "0.6");
    put("half-other", OTHER_ROOM, "0.5", "");
    put("tight-fable", FABLE_ROOM, "0.5", "0.85");
    put("tight-other", OTHER_ROOM, "0.85", "");
    put("fable-full", FABLE_FULL, "", "");
    put("beside-fable-full", OTHER_ROOM, "0.62", "");
    put("week-full-fable", FABLE_WEEK_FULL, "", "");
    put("week-full-other", OTHER_WEEK_FULL, "", "");
    put("unread", include_str!("../../../kfk-stream/tests/recorded/bare-token-not-read.jsonl"), "", "");
    let fake = format!("{kh}/fake-claude");
    std::fs::write(
        &fake,
        format!(
            r#"#!/bin/bash
p=$(cat)
case "$4" in *fable*) m=fable ;; *) m=other ;; esac
[ -z "$CLAUDE_CODE_OAUTH_TOKEN" ] && [ -e {kh}/signed-out ] && {{ cat {kh}/signed-out; exit 1; }}
case "$CLAUDE_CODE_OAUTH_TOKEN:$m" in
  unread:*) cat {kh}/unread; exit 1 ;;
  half:*|tight:*) cat {kh}/${{CLAUDE_CODE_OAUTH_TOKEN}}-$m ;;
  fable-full:fable) cat {kh}/fable-full; exit 1 ;;
  fable-full:other) cat {kh}/beside-fable-full ;;
  week-full:*) cat {kh}/week-full-$m; exit 1 ;;
  bad:*) echo 'API Error: 401 OAuth access token is invalid'; exit 1 ;;
  old:*) echo "error: unknown option '--tools'" >&2; exit 2 ;;
  slow:*) sleep 600 ;;
  *) cat {kh}/room-$m ;;
esac"#
        ),
    )
    .unwrap();
    std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::env::set_var("KFK_CLAUDE", &fake);
    let v = FileVault(format!("{kh}/tok.json"));
    Asking { s, v, _held: held }
}

impl Asking {
    /// an account in `slot` whose token is `tok` (none: it holds no token)
    pub fn account(&self, slot: i64, tok: Option<&str>) {
        self.s.put_account(slot, &format!("a{slot}@example.com"), "2026-12-06").unwrap();
        match tok {
            Some(tok) => self.v.put(slot, tok, &format!("a{slot}@example.com")).unwrap(),
            None => self.v.del(slot).unwrap(),
        }
    }
    /// a seat on a model, on a slot, up or not
    pub fn seat(&self, name: &str, model: &str, slot: Option<i64>, up: bool) {
        self.s.put_seat(name, if name == "cos" { "cos" } else { "orch" }, model, "high").unwrap();
        self.s.seat_fresh(name).unwrap();
        if let Some(slot) = slot {
            self.s.seat_slot(name, slot).unwrap();
        }
        self.s.seat_state(name, if up { "up" } else { "stopped" }).unwrap();
    }
    /// what the last question to the account in `slot` about the family of `model` said, and how long ago
    pub fn said(&self, slot: i64, model: &str) -> Option<(kfk_usage::Said, f64)> {
        self.s.account(slot).unwrap().unwrap().probed_for(model).map(|p| (p.state, kfk_util::now() - p.at))
    }
    /// makes every answer on record `secs` older than it is
    pub fn age(&self, secs: f64) {
        for a in self.s.pool().unwrap() {
            let older: kfk_usage::Probes = a.probed.into_iter().map(|(f, p)| (f, kfk_usage::Probed { at: p.at - secs, ..p })).collect();
            self.s.c.execute("update accounts set probed=?1 where slot=?2", (serde_json::to_string(&older).unwrap(), a.slot)).unwrap();
        }
    }
}
