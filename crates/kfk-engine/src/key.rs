//! one small question on an API key, which is paid by use: is it one that works
use crate::paid::BUDGET;
use crate::ping::{call, first_words, own_dir, small};
use crate::prelude::*;
use kfk_token::{host_of, key_settings, Key};
use kfk_usage::Said;

/// where Claude Code says that it has a key from (`apiKeySource`), for each of the two ways in which kfk hands one over
const IN_ENV: &str = "ANTHROPIC_API_KEY";
pub(crate) const BY_HELPER: &str = "apiKeyHelper";

/// where a key is sent if its owner names no other address
pub const API: &str = "https://api.anthropic.com";

/// Ask on an API key whether it works: one small request on haiku (about 400 input tokens), and what came back. Without
/// `helper` the key is handed over in the environment, for one that is kept nowhere yet. With it (the path of kfk, and
/// the slot of the key), Claude Code asks kfk for the key, as every session on it will (`key_settings`); the key given
/// here is then only taken out of what is said. It is asked as an agent is, at the address that the caller's environment
/// names and with no header of the caller's own; only an address that must not stand in an argument list is left out.
///
/// The call has a configuration directory of its own, no tools, no MCP server and no commands of a session's to run. A
/// refused key is not tried again (Claude Code would go on for minutes), and `limit` ends it at the latest.
pub fn ask_key(key: &Key, helper: Option<(&str, i64)>, limit: Duration) -> (Said, String) {
    let d = own_dir();
    let asked = d.join("asked");
    let to = std::env::var("ANTHROPIC_BASE_URL").ok().filter(|u| !u.is_empty()).unwrap_or_else(|| API.into());
    let settings = helper.map(|(kfk, slot)| key_settings(kfk, slot, Some(&asked.to_string_lossy()), kfk_store::is_plain(&to).then_some(&to)));
    let mut args = small("haiku").to_vec();
    args.push("--strict-mcp-config");
    let mut extra = vec![("CLAUDE_CONFIG_DIR", d.to_string_lossy().into_owned()), ("CLAUDE_CODE_MAX_RETRIES", "0".to_string())];
    match &settings {
        // (with a limit too, as an agent's session has one: a Claude Code that does not know the flag says so here)
        Some(settings) => args.extend([BUDGET, "1", "--settings", settings]),
        None => extra.extend([(IN_ENV, key.secret().to_string()), ("CLAUDE_CODE_SUBPROCESS_ENV_SCRUB", "1".to_string())]),
    }
    let got = match call(&d, &args, for_a_key(clean_env(None, &extra), None), Instant::now() + limit) {
        Ok((Some(rc), text)) => key_answer(if helper.is_some() { BY_HELPER } else { IN_ENV }, rc, &key.out_of(&text)),
        Ok((None, _)) => (Said::Failed, format!("no answer in {}s", limit.as_secs())),
        Err(why) => (Said::Failed, why),
    };
    // (an answer on a key that Claude Code had from elsewhere is none on this one)
    let elsewhere = helper.is_some() && got.0 != Said::Failed && !asked.exists();
    let _ = fs::remove_dir_all(&d);
    match elsewhere {
        true => (Said::Failed, "Claude Code did not ask kfk for the key: another apiKeyHelper goes first, such as one of managed settings".into()),
        false => got,
    }
}

/// The environment of a call on a key, without what the caller's own Claude Code has for another way to its model: a
/// header that would be sent in place of the key, and, where no gateway is named, the names that a model has on another
/// provider, under which the API of Anthropic knows none. `to`: the address that the key goes to, whatever the caller's
/// environment names.
pub(crate) fn for_a_key(mut env: Vec<(String, String)>, to: Option<&str>) -> Vec<(String, String)> {
    if let Some(to) = to {
        env.retain(|(k, _)| k != "ANTHROPIC_BASE_URL");
        env.push(("ANTHROPIC_BASE_URL".into(), to.into()));
    }
    let gateway = env.iter().any(|(k, v)| k == "ANTHROPIC_BASE_URL" && !v.is_empty() && host_of(v) != host_of(API));
    let pins = |k: &str| k == "ANTHROPIC_SMALL_FAST_MODEL" || k.starts_with("ANTHROPIC_DEFAULT_");
    let no_key = |v: &str| v.lines().filter(|l| !l.trim_start().to_ascii_lowercase().starts_with("x-api-key")).collect::<Vec<_>>().join("\n");
    env.into_iter().filter(|(k, _)| gateway || !pins(k)).map(|(k, v)| if k == "ANTHROPIC_CUSTOM_HEADERS" { (k, no_key(&v)) } else { (k, v) }).collect()
}

/// What the exit status and the output of a call on a key say of the key. `source` is where Claude Code has to say that
/// it had the key from; a Claude Code that says nothing of it is taken at its word. (It does not name a bearer token that
/// managed settings give it, nor whose helper it asked: for that see `ask_key`.)
///
/// `ok`: the request was served. `auth`: the key was refused. `failed`: anything else, and nothing is concluded of the
/// key: also what Claude Code says of an organization without credit or at the limit it has set, or of too many
/// requests at once. (Never `full`: a key has no usage window.)
pub fn key_answer(source: &str, rc: i32, text: &str) -> (Said, String) {
    let p = stream::parse(text);
    // In words: what the helper said, which Claude Code repeats beside the stream; what Claude Code said itself; or what
    // a call that did not get as far printed first.
    let helper = text.lines().find_map(|l| l.split_once("apiKeyHelper failed: ")).map(|x| x.1.trim().chars().take(200).collect());
    let said = helper.or_else(|| first_words(if p.result { &p.text } else { text })).unwrap_or_else(|| format!("it ended with status {rc} and gave no answer"));
    let used = p.key_source.is_empty() || p.key_source == source;
    match (used, rc == 0 && p.result && !p.error, p.auth && !p.unsent) {
        (true, true, _) => (Said::Ok, String::new()),
        (true, false, true) => (Said::Auth, said),
        (true, false, false) => (Said::Failed, said),
        (false, _, _) => (Said::Failed, format!("Claude Code did not use the key: {said}")),
    }
}
