mod common;
use common::*;
use kfk_token::KEY_PREFIX;

/// something of the shape of an API key (never written out: a scan for secrets would take it for one)
fn key() -> String {
    format!("{KEY_PREFIX}{}0123456789abcdefghij", "k".repeat(75))
}
const API_AT: &str = "https://api.anthropic.com";

/// A store with an API key in slot 1, which its owner has said yes to, and a `kfk` that hands the key over.
fn with_a_key() -> Store {
    let s = Store::temp();
    s.put_key(1, "the key", "").unwrap();
    vault(&s).put(1, &key(), "the key").unwrap();
    s.pay(1, 20.0, API_AT).unwrap();
    std::env::set_var("KFK_KEY_HELPER", fake(&s.kh, &format!("[ \"$1 $2\" = \"_key 1\" ] && printf '%s' '{}'", key())));
    s
}

/// A task, and an attempt of it that has been begun on the key: as the store has it where no subscription is on and the
/// saved login refused the task. (Where the store would begin none there, as the key is off or left alone, it is told.)
fn begun(s: &Store) -> (i64, i64) {
    let id = task(s, "x", "x", "grep -q good out.txt", "").id;
    assert!(s.claim(id, me()).unwrap());
    let begin = |exclude: &[i64]| match s.begin_run(id, me(), 1, "sonnet", "medium", exclude).unwrap() {
        kfk_store::Gate::Started { run, .. } => Some(run),
        _ => None,
    };
    let run = begin(&[LOGIN]).or_else(|| begin(&[])).unwrap();
    let wd = format!("{}/work-{run}", s.kh);
    fs::create_dir_all(&wd).unwrap();
    s.run_place(run, &format!("{}/runs/{run}", s.kh), &wd).unwrap();
    s.c.execute("update runs set slot=1, kind='key' where id=?1", [run]).unwrap();
    (id, run)
}

/// A Claude Code that says that it was started, does its work, and prints these lines.
fn prints(s: &Store, lines: &[&str]) {
    let echo: String = lines.iter().map(|l| format!("echo '{l}'\n")).collect();
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, &format!("echo started >> {}/started\necho good > out.txt\n{echo}", s.kh)));
}
fn started(s: &Store) -> usize {
    fs::read_to_string(format!("{}/started", s.kh)).unwrap_or_default().lines().count()
}
fn its(s: &Store) -> kfk_store::Account {
    s.account(1).unwrap().unwrap()
}
/// what is known to be spent since the yes
fn spent(s: &Store) -> f64 {
    s.stand(&its(s)).unwrap().spent
}

/// An agent on a key is given it by the helper that its settings name, last of all flags, after the limit of its cost: the key is in no argument and
/// no variable. The settings name the address that its owner said yes to and empty every other credential, whatever the
/// caller's environment has. (That they go before a repository's own was measured: `kfk_token::key_settings`.)
#[test]
fn an_agent_on_a_key_has_it_from_the_helper_alone_and_sends_it_where_its_owner_said() {
    let _g = env_lock();
    let s = with_a_key();
    let seen = format!("printf '%s\\n' \"$@\" > {0}/args; env > {0}/env\necho \"$p\" | exec {1} \"$@\"", s.kh, fake_claude());
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, &seen));
    let _w = with(&[("ANTHROPIC_API_KEY", "the caller's"), ("CLAUDE_CODE_OAUTH_TOKEN", "the caller's too"), ("ANTHROPIC_BASE_URL", "https://elsewhere.example.com"), ("ANTHROPIC_DEFAULT_SONNET_MODEL", "elsewhere.sonnet"), ("ANTHROPIC_CUSTOM_HEADERS", "X-Api-Key: another")]);
    s.set_cfg("agent_flags", "--max-turns 9").unwrap();
    let (id, run) = begun(&s);
    attempt(&s, &vault(&s), run).unwrap();
    let r = s.run(run).unwrap();
    assert_eq!((r.status.as_str(), r.note.as_str(), s.task(id).unwrap().status.as_str()), ("pass", "check passed", "done"));
    assert!(s.task(id).unwrap().result.ends_with("check passed on attempt 1 (sonnet/medium, slot 1 (API key))"), "{}", s.task(id).unwrap().result);
    let (args, env) = (fs::read_to_string(format!("{}/args", s.kh)).unwrap(), fs::read_to_string(format!("{}/env", s.kh)).unwrap());
    let args: Vec<&str> = args.lines().collect();
    assert!(args.windows(2).any(|w| w == ["--max-turns", "9"]) && args[args.len() - 2] == "--settings", "{args:?}");
    assert_eq!(args[args.len() - 4..args.len() - 2], ["--max-budget-usd", "10.00"]);
    assert_eq!(args[args.len() - 1], kfk_token::key_settings(&std::env::var("KFK_KEY_HELPER").unwrap(), 1, None, Some(API_AT)));
    let is = |name: &str| env.lines().find_map(|l| l.strip_prefix(&format!("{name}=")));
    assert_eq!((is("ANTHROPIC_BASE_URL"), is("KFK_SLOT")), (Some(API_AT), Some("1")));
    for name in ["ANTHROPIC_API_KEY", "CLAUDE_CODE_OAUTH_TOKEN", "ANTHROPIC_DEFAULT_SONNET_MODEL", "KFK_KEY_HELPER"] {
        assert_eq!(is(name), None, "{name}");
    }
    assert!(!args.join("\n").contains(&key()) && !env.contains(&key()) && !env.contains("X-Api-Key"));
    // what it cost counts against the yes; a key has no usage windows, whatever a stream says
    assert!(fs::read_to_string(format!("{}/runs/{run}/stream.jsonl", s.kh)).unwrap().contains("rate_limit_event"));
    assert_eq!((spent(&s), its(&s).wins.is_empty(), its(&s).paid.is_some()), (0.01, true, true));
}

/// Through a gateway that its owner said yes to, the names that models have there are left as they are.
#[test]
fn a_gateway_keeps_the_names_it_has_for_models() {
    let _g = env_lock();
    let s = with_a_key();
    s.pay(1, 20.0, "https://gate.example.com").unwrap();
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, &format!("env > {}/env\n{DONE}", s.kh)));
    let _w = with(&[("ANTHROPIC_DEFAULT_SONNET_MODEL", "gate.sonnet")]);
    let (_, run) = begun(&s);
    attempt(&s, &vault(&s), run).unwrap();
    let env = fs::read_to_string(format!("{}/env", s.kh)).unwrap();
    for line in ["ANTHROPIC_BASE_URL=https://gate.example.com", "ANTHROPIC_DEFAULT_SONNET_MODEL=gate.sonnet"] {
        assert!(env.lines().any(|l| l == line), "{line}");
    }
}

/// No agent is started on a key without a yes that was given before its attempt began, nor on one that cannot be handed
/// over: kfk turns that off, and says why. A store that cannot be read says nothing against the key, which is left alone
/// for a while.
#[test]
fn no_agent_is_started_on_a_key_that_is_off_or_cannot_be_handed_over() {
    let _g = env_lock();
    let s = with_a_key();
    prints(&s, &[]);
    let tries = |run: i64| { attempt(&s, &vault(&s), run).unwrap(); let r = s.run(run).unwrap(); (r.status, r.note) };
    let off = |why: &str| ("limit".to_string(), if why.is_empty() { "the API key in slot 1 is off; moved to another".to_string() } else { format!("the API key in slot 1 was turned off ({why}); moved to another") });
    // taken back; and given anew only after the attempt had begun, which belongs to neither yes
    s.unpay(1).unwrap();
    assert_eq!(tries(begun(&s).1), off(""));
    let (_, run) = begun(&s);
    s.pay(1, 20.0, API_AT).unwrap();
    assert_eq!(attempt(&s, &vault(&s), run).unwrap_err().to_string(), "the yes to its API key was given anew before its agent was started; the next attempt goes by that one");
    assert!(its(&s).paid.is_some());
    // flags of the owner's that name settings: Claude Code would read one of the two
    for flags in ["--settings /x.json", "--settings=/x.json"] {
        s.pay(1, 20.0, API_AT).unwrap();
        s.set_cfg("agent_flags", flags).unwrap();
        assert_eq!(tries(begun(&s).1), off("agent_flags name --settings, which kfk needs to hand over the key"));
        assert_eq!((its(&s).paid, its(&s).unpaid.as_str()), (None, "agent_flags name --settings, which kfk needs to hand over the key"));
    }
    s.set_cfg("agent_flags", "").unwrap();
    // no key where it is to be: the entry is gone, or holds something else
    for kept in ["{}", r#"{"1":"tok1"}"#] {
        s.pay(1, 20.0, API_AT).unwrap();
        fs::write(format!("{}/tok.json", s.kh), kept).unwrap();
        assert_eq!(tries(begun(&s).1), off("no API key is kept for it"));
        assert_eq!(its(&s).paid, None);
    }
    s.pay(1, 20.0, API_AT).unwrap();
    fs::write(format!("{}/tok.json", s.kh), "not json").unwrap();
    let (status, note) = tries(begun(&s).1);
    assert!(status == "limit" && note.starts_with("the API key in slot 1 could not be read (") && note.ends_with("); moved to another"), "{note}");
    assert_eq!((its(&s).paid.is_some(), its(&s).wins.contains_key("blocked@sonnet"), started(&s)), (true, true, 0));
}

/// the lines of a session that ended on an error of the API: Claude Code's word for it, its status (0: none), its words
fn ends(error: &str, status: i64, words: &str) -> Vec<String> {
    let at = if status > 0 { status.to_string() } else { "null".into() };
    vec![
        r#"{"type":"system","subtype":"init","apiKeySource":"apiKeyHelper"}"#.into(),
        format!(r#"{{"type":"assistant","message":{{"model":"<synthetic>","content":[{{"type":"text","text":"{words}"}}]}},"error":"{error}","is_api_error_message":true,"api_error_status":{at}}}"#),
        format!(r#"{{"type":"result","is_error":true,"total_cost_usd":0,"result":"{words}","api_error_status":{at},"usage":{{}}}}"#),
    ]
}
fn runs_to_its_end(s: &Store, lines: &[String]) -> kfk_store::Run {
    prints(s, &lines.iter().map(String::as_str).collect::<Vec<_>>());
    let (_, run) = begun(s);
    attempt(s, &vault(s), run).unwrap();
    s.run(run).unwrap()
}

/// A server that is busy or does not answer says nothing against the key: the yes stands, and the key is left alone for
/// a while, for models of this family. The attempt is not judged, though its check would pass.
#[test]
fn a_busy_server_leaves_the_key_on_and_alone_for_a_while() {
    let _g = env_lock();
    let s = with_a_key();
    for (error, status, says) in [("rate_limit", 429, "rate_limit, status 429"), ("overloaded", 529, "overloaded, status 529"), ("server_error", 0, "server_error"), ("unknown", 503, "unknown, status 503")] {
        s.c.execute("update accounts set windows='{}' where slot=1", []).unwrap();
        let r = runs_to_its_end(&s, &ends(error, status, "API Error"));
        assert_eq!((r.status.as_str(), r.check_rc, r.note), ("limit", None, format!("the API key in slot 1 was not served ({says}); moved to another")));
        let a = its(&s);
        assert!(a.paid.is_some() && a.unpaid.is_empty());
        let mark = &a.wins["blocked@sonnet"];
        assert!((now() + 600.0..=now() + KEPT_OUT_S).contains(&mark.reset.unwrap()) && mark.status.as_deref() == Some("rejected"));
    }
}

/// Any other error of the API turns the key off, also one that kfk does not know, and is no failed attempt: the next
/// would run on a dearer model. Claude Code's words for it are kept, never the key.
#[test]
fn an_error_that_is_not_the_servers_turns_the_key_off_and_is_no_failed_attempt() {
    let _g = env_lock();
    let s = with_a_key();
    // (the address that it was sent to repeats it; the second time where the words are cut off)
    let (holds_it, cut) = (format!("the key {} is refused", key()), format!("{}{} is refused", "no ".repeat(40), key()));
    for (error, status, words) in [("authentication_failed", 401, "Invalid API key"), ("billing_error", 400, "Credit balance too low"), ("invalid_request", 400, "a limit of the workspace"), ("something_new", 0, "what is this"), ("authentication_failed", 401, holds_it.as_str()), ("authentication_failed", 401, cut.as_str()), ("authentication_failed", 401, "")] {
        s.pay(1, 20.0, API_AT).unwrap();
        let r = runs_to_its_end(&s, &ends(error, status, words));
        // (nor in the files of the attempt; what Claude Code printed is as long as it was)
        let kept = |name: &str| fs::read_to_string(format!("{}/runs/{}/{name}", s.kh, r.id)).unwrap();
        assert!(!kept("result.md").contains(KEY_PREFIX) && !kept("stream.jsonl").contains(KEY_PREFIX), "{words}");
        assert_eq!(kept("stream.jsonl").len(), ends(error, status, words).iter().map(|l| l.len() + 1).sum::<usize>());
        let a = its(&s);
        assert_eq!((r.status.as_str(), r.check_rc, &r.note), ("limit", None, &format!("the API key in slot 1 was turned off ({}); moved to another", a.unpaid)));
        assert!(a.paid.is_none() && a.wins.is_empty() && !a.unpaid.is_empty() && !a.unpaid.contains("sk-ant-"), "{error}: {}", a.unpaid);
        assert!(words.contains(KEY_PREFIX) || words.is_empty() || a.unpaid == words, "{}", a.unpaid);
    }
    assert_eq!(its(&s).unpaid, "authentication_failed, status 401");
}

/// What is the agent's or the task's own is judged by the check, as on any account: an answer that was too long, a
/// prompt that is, and an agent that writes of limits and refusals itself.
#[test]
fn what_is_the_tasks_own_is_judged_by_its_check() {
    let _g = env_lock();
    let s = with_a_key();
    let own = vec![r#"{"type":"system","subtype":"init","apiKeySource":"apiKeyHelper"}"#.to_string(), r#"{"type":"result","is_error":true,"result":"usage limit reached, 401 authentication_error","usage":{}}"#.to_string()];
    for lines in [ends("max_output_tokens", 0, "too much"), ends("invalid_request", 400, "Prompt is too long"), own] {
        let r = runs_to_its_end(&s, &lines);
        assert_eq!((r.status.as_str(), r.check_rc), ("pass", Some(0)), "{}", r.note);
        assert!(its(&s).paid.is_some() && its(&s).wins.is_empty());
    }
}

/// A session that says that it had its key from elsewhere (the settings that a company manages go before kfk's), or had
/// none, was not paid with this one. Its work is judged; the key is off until its owner has seen to it.
#[test]
fn a_session_that_had_another_key_or_none_is_judged_and_turns_this_one_off() {
    let _g = env_lock();
    let s = with_a_key();
    for (from, why) in [("ANTHROPIC_API_KEY", "it had a key from ANTHROPIC_API_KEY"), ("none", "it ran on no key, but on a token or a login")] {
        s.pay(1, 20.0, API_AT).unwrap();
        let r = runs_to_its_end(&s, &[format!(r#"{{"type":"system","subtype":"init","apiKeySource":"{from}"}}"#), r#"{"type":"result","is_error":false,"result":"done","usage":{}}"#.to_string()]);
        assert_eq!((r.status.as_str(), its(&s).paid, its(&s).unpaid), ("pass", None, format!("Claude Code did not use it: {why}")));
    }
}

/// What an end says of the key, by the fields that Claude Code reports: on what it printed when it was recorded, and on
/// what its list of errors names besides.
#[test]
fn what_an_end_says_of_the_key_goes_by_what_claude_code_reports() {
    let recorded = |name: &str| fs::read_to_string(format!("{}/../kfk-stream/tests/recorded/{name}.jsonl", env!("CARGO_MANIFEST_DIR"))).unwrap();
    for (name, says) in [("connection-failed", KeyEnd::Busy), ("helper-fails", KeyEnd::NotHanded), ("key-by-helper-refused", KeyEnd::Unfit), ("cut-off-while-retrying", KeyEnd::Unfit), ("not-signed-in", KeyEnd::Unfit)] {
        assert_eq!(key_end(&kfk_stream::parse(&recorded(name))), says, "{name}");
    }
    for (error, kind, status, says) in [
        ("invalid_request", "", 413, KeyEnd::Served),
        ("invalid_request", "request_too_large", 400, KeyEnd::Served),
        ("invalid_request", "pdf_password_protected", 400, KeyEnd::Served),
        ("invalid_request", "", 400, KeyEnd::Unfit),
        ("model_not_found", "", 404, KeyEnd::NoModel),
        ("unknown", "", 0, KeyEnd::Busy),
        ("unknown", "", 408, KeyEnd::Busy),
        ("unknown", "", 418, KeyEnd::Unfit),
        ("authentication_failed", "network_edge_blocked", 403, KeyEnd::Busy),
        ("authentication_failed", "request_forbidden", 403, KeyEnd::Busy),
        ("authentication_failed", "", 403, KeyEnd::Unfit),
        ("billing_error", "", 402, KeyEnd::Unfit),
    ] {
        assert_eq!(key_end(&kfk_stream::Parsed { api_error: error.into(), api_kind: kind.into(), api_status: status, ..Default::default() }), says, "{error} {kind} {status}");
    }
}

/// What an attempt used, and what it ended on, are read also where something else wrote what is no text beside it.
#[test]
fn a_byte_that_is_no_text_hides_nothing_of_the_rest() {
    let _g = env_lock();
    let s = with_a_key();
    let lines: String = ends("authentication_failed", 401, &format!("the key {} is refused", key())).iter().map(|l| format!("echo '{}'\n", l.replace("cost_usd\":0", "cost_usd\":0.25"))).collect();
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, &format!("printf '\\377\\n'\n{lines}")));
    let (_, run) = begun(&s);
    attempt(&s, &vault(&s), run).unwrap();
    let kept = fs::read(format!("{}/runs/{run}/stream.jsonl", s.kh)).unwrap();
    assert!(kept.starts_with(&[0xff]) && !String::from_utf8_lossy(&kept).contains(KEY_PREFIX));
    assert_eq!((s.run(run).unwrap().status.as_str(), s.run(run).unwrap().cost, its(&s).paid), ("limit", 0.25, None));
}

/// A model that the key has not, and a helper that did not hand the key over, leave the yes standing: the key is left
/// alone for that model for a while.
#[test]
fn a_model_that_is_not_there_and_a_helper_that_fails_leave_the_key_on() {
    let _g = env_lock();
    let s = with_a_key();
    for (lines, says) in [(ends("model_not_found", 404, "no such model"), "has no model sonnet"), (ends("invalid_request", 401, "Your apiKeyHelper script is failing"), "was not handed over: Claude Code could not get it from kfk")] {
        s.c.execute("update accounts set windows='{}' where slot=1", []).unwrap();
        let r = runs_to_its_end(&s, &lines);
        assert_eq!((r.status.as_str(), r.check_rc, r.note), ("limit", None, format!("the API key in slot 1 {says}; moved to another")));
        assert!(its(&s).paid.is_some() && its(&s).wins.contains_key("blocked@sonnet"));
    }
}

/// An owner who says yes again while an agent is at work has seen to the key: what that agent ends on takes nothing back.
#[test]
fn a_yes_that_was_given_again_stands_and_the_attempt_says_so() {
    let _g = env_lock();
    let s = with_a_key();
    let lines: String = ends("authentication_failed", 401, "Invalid API key").iter().map(|l| format!("echo '{l}'\n")).collect();
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, &format!("touch {0}/begun; while [ ! -e {0}/go ]; do sleep 0.1; done\n{lines}", s.kh)));
    let _go = LetGo(format!("{}/go", s.kh));
    let (_, run) = begun(&s);
    let store = Store::open(&s.kh).unwrap();
    let at_work = std::thread::spawn(move || attempt(&store, &vault(&store), run).unwrap());
    until("the agent is at work", || fs::exists(format!("{}/begun", s.kh)).unwrap());
    s.pay(1, 5.0, API_AT).unwrap();
    fs::write(format!("{}/go", s.kh), "").unwrap();
    at_work.join().unwrap();
    assert_eq!(s.run(run).unwrap().note, "the API key in slot 1 was not served (Invalid API key), and its owner has said yes to it again since; moved to another");
    assert_eq!(its(&s).paid.map(|p| p.usd), Some(5.0));
}

/// What an agent used after its last result is not in the cost that Claude Code gave, and is counted on top; and what
/// one used whose runner died is read from what it printed.
#[test]
fn what_no_cost_was_given_for_counts_against_the_amount() {
    let _g = env_lock();
    let s = with_a_key();
    let more = r#"{"type":"assistant","message":{"id":"m9","usage":{"input_tokens":100000,"cache_creation_input_tokens":0,"cache_read_input_tokens":0,"output_tokens":0}}}"#;
    let first = r#"{"type":"result","is_error":false,"total_cost_usd":0.4,"result":"done","usage":{}}"#;
    let r = runs_to_its_end(&s, &[first.to_string(), more.to_string()]);
    assert!((r.cost - (0.4 + 1.0 + 0.05)).abs() < 1e-9, "{}", r.cost);
    // (a runner and an attempt that are gone, and what the agent had printed until then)
    s.pay(1, 20.0, API_AT).unwrap();
    let (id, run) = begun(&s);
    fs::create_dir_all(format!("{}/runs/{run}", s.kh)).unwrap();
    fs::write(format!("{}/runs/{run}/stream.jsonl", s.kh), format!("{more}\n")).unwrap();
    s.c.execute("update runs set runner=99999999, runner_start=1, pid=99999998, pid_start=1, work='99999997:1' where id=?1", [run]).unwrap();
    s.c.execute("update tasks set runner=99999999, runner_born='99999999:1' where id=?1", [id]).unwrap();
    recover_within(&s, 0).unwrap();
    assert_eq!(s.run(run).unwrap().status, "lost");
    assert!((spent(&s) - 1.05).abs() < 1e-9, "{}", spent(&s));
    // (and where that uses up the amount, the key is off at once, though the attempt's own process never ended it)
    s.c.execute("update accounts set paid_usd=1 where slot=1", []).unwrap();
    account_late(&s, &s.run(run).unwrap()).unwrap();
    assert_eq!((its(&s).paid, its(&s).unpaid.as_str()), (None, "the $1 that its owner said yes to are used up"));
}

/// what Claude Code prints of a session that it ended at the limit of its cost, which came to `cost`
fn over_budget(cost: f64) -> Vec<String> {
    vec![r#"{"type":"system","subtype":"init","apiKeySource":"apiKeyHelper"}"#.into(), format!(r#"{{"type":"result","subtype":"error_max_budget_usd","is_error":true,"total_cost_usd":{cost},"errors":["Reached maximum budget ($10)"],"usage":{{"input_tokens":9}}}}"#)]
}

/// An agent that reaches what one may cost on a key is ended by Claude Code, and judged by its check, as at its time
/// limit. Where it was given less, because no more of the amount was left, that is not its fault: the attempt is not
/// counted. Either way the key is off as soon as its amount is used, and not only when another task asks for it.
#[test]
fn an_agent_that_reaches_the_limit_of_its_cost_is_judged_unless_the_amount_gave_it_less() {
    let _g = env_lock();
    let s = with_a_key();
    let r = runs_to_its_end(&s, &over_budget(10.2));
    assert_eq!((r.status.as_str(), r.note.as_str()), ("pass", "Claude Code ended it at $10, its limit on an API key (key_run_usd); check passed"));
    assert!(its(&s).paid.is_some() && its(&s).wins.is_empty());
    let r = runs_to_its_end(&s, &over_budget(9.9));
    assert_eq!(r.allowed.map(|usd| format!("{usd:.2}")), Some("9.80".to_string()));
    assert_eq!((r.status.as_str(), r.check_rc, r.note.as_str()), ("limit", None, "the $9.80 that were left of the amount for the API key in slot 1 are used; moved to another"));
    assert_eq!((its(&s).paid, its(&s).unpaid.as_str()), (None, "the $20 that its owner said yes to are used up"));
    // (what the API said against the key is the better reason, where both hold)
    s.pay(1, 1.0, API_AT).unwrap();
    let refused: Vec<String> = ends("authentication_failed", 401, "Invalid API key").iter().map(|l| l.replace("cost_usd\":0", "cost_usd\":1.5")).collect();
    runs_to_its_end(&s, &refused);
    assert_eq!((its(&s).paid, its(&s).unpaid.as_str()), (None, "Invalid API key"));
}

/// A smaller limit that its owner's own flags name holds, in either form and the last of several; a larger one does not.
#[test]
fn a_smaller_limit_of_the_owners_own_holds() {
    let _g = env_lock();
    let s = with_a_key();
    let out: String = over_budget(0.5).iter().map(|l| format!("echo '{l}'\n")).collect();
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, &format!("printf '%s\\n' \"$@\" > {}/args\necho good > out.txt\n{out}", s.kh)));
    let (own, kfks) = ("--max-budget-usd in agent_flags", "key_run_usd");
    for (flags, holds, says, by) in [("--max-budget-usd 2.5", "2.50", "$2.50", own), ("--max-budget-usd 1 --max-budget-usd=3", "3.00", "$3", own), ("--max-budget-usd=50", "10.00", "$10", kfks), ("--max-budget-usd", "10.00", "$10", kfks), ("--max-budget-usdx 1", "10.00", "$10", kfks)] {
        s.pay(1, 20.0, API_AT).unwrap();
        s.set_cfg("agent_flags", flags).unwrap();
        let (_, run) = begun(&s);
        attempt(&s, &vault(&s), run).unwrap();
        let args = fs::read_to_string(format!("{}/args", s.kh)).unwrap();
        let args: Vec<&str> = args.lines().collect();
        assert_eq!(args[args.len() - 4..args.len() - 2], ["--max-budget-usd", holds], "{flags}");
        assert_eq!(s.run(run).unwrap().note, format!("Claude Code ended it at {says}, its limit on an API key ({by}); check passed"), "{flags}");
    }
    // where less than either is left of the amount, that is the limit that Claude Code is given
    s.pay(1, 1.25, API_AT).unwrap();
    s.set_cfg("agent_flags", "--max-budget-usd 2.5").unwrap();
    let (_, run) = begun(&s);
    attempt(&s, &vault(&s), run).unwrap();
    assert!(fs::read_to_string(format!("{}/args", s.kh)).unwrap().contains("\n--max-budget-usd\n1.25\n--settings\n"));
}

/// The same store with a subscription in slot 0 that is full: a task goes to the key.
fn with_a_full_subscription() -> Store {
    let s = with_a_key();
    s.put_account(0, "a@b", "").unwrap();
    let full: Wins = [("seven_day".to_string(), Win { util: Some(99.0), reset: Some(now() + 9000.0), status: None })].into_iter().collect();
    s.record_windows(0, &full, "sonnet").unwrap();
    s
}
/// a task that its runner has run to its end: the task, and of each attempt its slot, how it ended, model and number
fn run_through(s: &Store) -> (Task, Vec<(i64, String, String, i64)>) {
    let id = task(s, "x", "x", "grep -q good out.txt", "").id;
    s.claim(id, me()).unwrap();
    run_task(s, id).unwrap();
    (s.task(id).unwrap(), s.runs_of(id).unwrap().into_iter().map(|r| (r.slot, r.status, r.model, r.attempt)).collect())
}

/// With every subscription full a task is done on the key, and the attempt is on record as one on a key.
#[test]
fn a_task_that_no_subscription_has_room_for_is_done_on_the_key() {
    let _g = env_lock();
    let s = with_a_full_subscription();
    std::env::set_var("KFK_CLAUDE", fake_claude());
    let (t, runs) = run_through(&s);
    assert_eq!((t.status.as_str(), t.attempts, runs.len(), runs[0].0, runs[0].1.as_str()), ("done", 1, 1, 1, "pass"));
    assert!(s.runs_of(t.id).unwrap()[0].on_key() && spent(&s) == 0.01);
}

/// A key that is refused costs a task one attempt, which is not counted and climbs no rung; it is off then, and the
/// next task is not started on it. What the task says names why the key was turned off, and no command.
#[test]
fn a_key_that_is_refused_is_tried_once_and_the_task_says_why_it_is_off() {
    let _g = env_lock();
    let s = with_a_full_subscription();
    fs::write(format!("{}/answers", s.kh), "* * refused\n").unwrap();
    let _w = with(&[("KFK_FAKE_ANSWERS", &format!("{}/answers", s.kh))]);
    std::env::set_var("KFK_CLAUDE", fake_claude());
    let why = "; the API key in slot 1 was turned off (Invalid API key · Fix external API key), which its owner mends";
    for attempts in [1, 0] {
        let (t, runs) = run_through(&s);
        assert_eq!((t.status.as_str(), t.attempts, runs.len()), ("blocked", 0, attempts));
        assert!(t.result.starts_with("no account has headroom for ") && t.result.ends_with(why) && !t.result.contains("kfk "), "{}", t.result);
    }
    // where no subscription is on, the saved login takes the task
    s.set_off(0, true).unwrap();
    let (t, runs) = run_through(&s);
    assert_eq!((t.status.as_str(), runs.len(), runs[0].0), ("done", 1, LOGIN), "{}", t.result);
}

/// Where the saved login refused the task and then the key was refused too, the task names both. Where the key is only
/// left alone for a while and that is over sooner, the time that the task names is the key's.
#[test]
fn a_task_that_the_saved_login_refused_says_what_became_of_the_key() {
    let _g = env_lock();
    let s = with_a_key();
    let on = |lines: Vec<String>| {
        let limit = r#"echo '{"type":"result","is_error":true,"result":"Claude usage limit reached"}'; exit 1"#;
        let key: String = lines.iter().map(|l| format!("echo '{l}'\n")).collect();
        std::env::set_var("KFK_CLAUDE", fake(&s.kh, &format!("case \"$*\" in *--settings*) {key} exit 1;; esac\n{limit}")));
    };
    let ran = |runs: &[(i64, String, String, i64)]| runs.iter().map(|r| (r.0, r.1.clone())).collect::<Vec<_>>();
    let both = [(LOGIN, "limit".to_string()), (1, "limit".to_string())];
    on(ends("authentication_failed", 401, "Invalid API key"));
    let (t, runs) = run_through(&s);
    assert_eq!((t.status.as_str(), ran(&runs)), ("blocked", both.to_vec()));
    assert!(t.result.starts_with("the saved login refused its last attempt for a limit; run it again from ") && t.result.ends_with("; the API key in slot 1 was turned off (Invalid API key), which its owner mends"), "{}", t.result);
    // the key is throttled, and its quarter of an hour ends first
    s.pay(1, 20.0, API_AT).unwrap();
    on(ends("rate_limit", 429, "API Error: 429"));
    s.set_cfg("capacity_wait_s", "600").unwrap();
    let id = task(&s, "x", "x", "grep -q good out.txt", "").id;
    s.claim(id, me()).unwrap();
    let store = Store::open(&s.kh).unwrap();
    let runner = std::thread::spawn(move || run_task(&store, id).unwrap());
    until("it waits", || s.task(id).unwrap().result.starts_with("waiting: the saved login refused its last attempt for a limit; earliest retry "));
    let soon = now() + 300.0;
    let mark = Win { util: Some(100.0), status: Some("rejected".into()), reset: Some(soon) };
    s.c.execute("update accounts set windows='{}' where slot=1", []).unwrap();
    s.record_windows(1, &[("blocked".to_string(), mark)].into_iter().collect(), "sonnet").unwrap();
    until("it names the sooner time", || s.task(id).unwrap().result.ends_with(&format!("earliest retry {}", kfk_util::until(Some(soon)))));
    s.set_cfg("capacity_wait_s", "0").unwrap();
    until("the runner is done", || runner.is_finished());
    runner.join().unwrap();
    assert_eq!(s.task(id).unwrap().status, "blocked");
}

/// A key that is throttled does not climb the ladder either. A runner that waits goes back to it when the quarter of an
/// hour is over, on the rung it was on.
#[test]
fn a_key_that_is_throttled_is_waited_for_on_the_same_rung() {
    let _g = env_lock();
    let s = with_a_full_subscription();
    s.set_cfg("capacity_wait_s", "600").unwrap();
    let busy: String = ends("rate_limit", 429, "API Error: 429").iter().map(|l| format!("echo '{l}'\n")).collect();
    let body = format!("if [ -e {0}/served ]; then {DONE}\nelse {busy} exit 1; fi", s.kh);
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, &body));
    let id = task(&s, "x", "x", "grep -q good out.txt", "").id;
    s.claim(id, me()).unwrap();
    let store = Store::open(&s.kh).unwrap();
    let runner = std::thread::spawn(move || run_task(&store, id).unwrap());
    until("the task waits", || s.task(id).unwrap().result.starts_with("waiting: no account has headroom for "));
    assert!(!s.task(id).unwrap().result.contains("API key"), "a key that is on is not said to be off");
    fs::write(format!("{}/served", s.kh), "").unwrap();
    // the quarter of an hour is over
    s.c.execute("update accounts set windows='{}' where slot=1", []).unwrap();
    s.c.execute("update runs set ended=ended-1000 where status='limit'", []).unwrap();
    until("the runner is done", || runner.is_finished());
    runner.join().unwrap();
    let runs: Vec<_> = s.runs_of(id).unwrap().into_iter().map(|r| (r.slot, r.status, r.attempt)).collect();
    assert_eq!(runs, [(1, "limit".to_string(), 1), (1, "pass".to_string(), 1)]);
    let models: Vec<_> = s.runs_of(id).unwrap().into_iter().map(|r| r.model).collect();
    assert_eq!(models[0], models[1]);
}

/// A key that cannot be read is left alone for a while and is not turned off; the task is not held up over it as it is
/// over a token, since it comes to a key only where nothing else has room.
#[test]
fn a_key_that_cannot_be_read_is_left_alone_for_a_while() {
    let _g = env_lock();
    let s = with_a_full_subscription();
    std::env::set_var("KFK_CLAUDE", fake_claude());
    fs::write(format!("{}/tok.json", s.kh), "not json").unwrap();
    let (t, runs) = run_through(&s);
    assert_eq!((t.status.as_str(), t.attempts, runs.len(), runs[0].0, runs[0].1.as_str()), ("blocked", 0, 1, 1, "limit"));
    let note = s.runs_of(t.id).unwrap()[0].note.clone();
    assert!(note.starts_with("the API key in slot 1 could not be read (") && note.ends_with("; moved to another"), "{note}");
    assert!(its(&s).paid.is_some() && t.result.starts_with("no account has headroom for "), "{}", t.result);
}

/// what the store does in the moment between an attempt's beginning and its agent's: only at the first attempt there is
fn at_the_first_attempt(s: &Store, does: &str) {
    s.c.execute_batch(&format!("create trigger meanwhile after insert on runs when (select count(*) from runs)=1 begin {does}; end")).unwrap();
}

/// An owner who gives the yes anew in the moment before an agent starts loses no task over it: that attempt belongs to
/// neither yes and is not counted, and the next one begins at once, under the new yes.
#[test]
fn a_yes_that_is_given_anew_as_an_attempt_begins_covers_the_next_one() {
    let _g = env_lock();
    let s = with_a_full_subscription();
    std::env::set_var("KFK_CLAUDE", fake_claude());
    at_the_first_attempt(&s, "update accounts set paid_after=new.id, paid_usd=5 where slot=1");
    let (t, runs) = run_through(&s);
    assert_eq!((t.status.as_str(), t.attempts), ("done", 1), "{}", t.result);
    assert_eq!(runs.iter().map(|r| (r.0, r.1.as_str(), r.3)).collect::<Vec<_>>(), [(1, "error", 1), (1, "pass", 1)]);
    assert_eq!((spent(&s), its(&s).paid.map(|p| p.usd)), (0.01, Some(5.0)));
}

/// A key that its owner turned off as an attempt began, and on again while the task waits, takes the task at once: no
/// refusal of the task's own keeps it away, as what is wrong with a key is on record for every task.
#[test]
fn a_key_that_is_turned_on_again_takes_a_waiting_task_at_once() {
    let _g = env_lock();
    let s = with_a_full_subscription();
    s.set_cfg("capacity_wait_s", "600").unwrap();
    std::env::set_var("KFK_CLAUDE", fake_claude());
    at_the_first_attempt(&s, "update accounts set paid_after=null, paid_usd=null, paid_to=null where slot=1");
    let id = task(&s, "x", "x", "grep -q good out.txt", "").id;
    s.claim(id, me()).unwrap();
    let store = Store::open(&s.kh).unwrap();
    let runner = std::thread::spawn(move || run_task(&store, id).unwrap());
    until("the task waits", || s.task(id).unwrap().result.starts_with("waiting: no account has headroom for "));
    s.pay(1, 20.0, API_AT).unwrap();
    until("the runner is done", || runner.is_finished());
    runner.join().unwrap();
    assert_eq!(s.runs_of(id).unwrap().into_iter().map(|r| (r.slot, r.status, r.note)).collect::<Vec<_>>(), [(1, "limit".to_string(), "the API key in slot 1 is off; moved to another".to_string()), (1, "pass".to_string(), "check passed".to_string())]);
}

/// The saved login, which comes before a key where no subscription is on, refuses at its first start and serves from then
/// on; and on a key nothing is ever done but what `on_key` says.
fn refuses_once(s: &Store, on_key: &str) {
    let limit = r#"echo '{"type":"result","is_error":true,"result":"Claude usage limit reached"}'; exit 1"#;
    let body = format!("case \"$*\" in *--settings*) {on_key};; esac\nif [ ! -e {0}/refused ]; then touch {0}/refused; {limit}; fi\n{DONE}", s.kh);
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, &body));
}
/// the time that passes until the refusals there are have come to their end (the marks on a key stay)
fn pass_time(s: &Store) {
    s.c.execute("update accounts set windows='{}' where slot=?1", [LOGIN]).unwrap();
    s.c.execute("update runs set ended=ended-1000 where status='limit'", []).unwrap();
}
/// an agent of another task at work on a key, for which as much is set aside as one may cost
fn another_at_work(s: &Store, slot: i64) -> i64 {
    let other = task(s, "another", "x", "true", "").id;
    s.c.execute("insert into runs(task,attempt,slot,model,effort,status,started,runner,runner_start,kind) values(?1,1,?2,'sonnet','e','running',?3,?4,?5,'key')", (other, slot, now(), me(), kfk_util::started(me()))).unwrap();
    s.last_run().unwrap()
}

/// A task goes back to what refused it, once that is over, before it goes to another key: work that a subscription or the
/// saved login has room for does not cost money, also for a runner that does not wait.
#[test]
fn a_task_goes_back_to_what_has_room_again_before_it_costs_money_on_another_key() {
    let _g = env_lock();
    let s = with_a_key();
    s.put_key(2, "the other key", "").unwrap();
    s.pay(2, 20.0, API_AT).unwrap();
    let busy: String = ends("rate_limit", 429, "API Error: 429").iter().map(|l| format!("echo '{l}'; ")).collect();
    refuses_once(&s, &format!("touch {0}/on-key; while [ ! -e {0}/over ]; do sleep 0.05; done; {busy} exit 1", s.kh));
    let _let_go = LetGo(format!("{}/over", s.kh));
    let kh = s.kh.clone();
    let time = std::thread::spawn(move || {
        let s = Store::open(&kh).unwrap();
        until("the first key is tried", || fs::exists(format!("{kh}/on-key")).unwrap());
        pass_time(&s);
        fs::write(format!("{kh}/over"), "").unwrap();
    });
    let (t, runs) = run_through(&s);
    time.join().unwrap();
    assert_eq!(runs.iter().map(|r| (r.0, r.1.as_str())).collect::<Vec<_>>(), [(LOGIN, "limit"), (1, "limit"), (LOGIN, "pass")], "{}", t.result);
}

/// Where too little is left of the amount beside what is set aside for agents at work, a task waits for them and says so;
/// it is not set aside itself, whatever `capacity_wait_s` is. What refused it before and has room again takes it meanwhile.
#[test]
fn a_task_waits_for_its_place_on_a_key_and_goes_where_there_is_room_first() {
    let _g = env_lock();
    for back in [false, true] {
        let s = with_a_key();
        s.pay(1, 10.0, API_AT).unwrap();
        refuses_once(&s, DONE_AND_OUT);
        let other = another_at_work(&s, 1);
        let id = task(&s, "x", "x", "grep -q good out.txt", "").id;
        s.claim(id, me()).unwrap();
        let store = Store::open(&s.kh).unwrap();
        let runner = std::thread::spawn(move || run_task(&store, id).unwrap());
        until("the task says what it waits for", || s.task(id).unwrap().result == kfk_store::spoken(1));
        assert_eq!(s.spoken_tasks().unwrap(), [id]);
        if back {
            pass_time(&s);
        } else {
            s.c.execute("update runs set status='pass', ended=1, cost=2 where id=?1", [other]).unwrap();
        }
        until("the runner is done", || runner.is_finished());
        runner.join().unwrap();
        let runs: Vec<_> = s.runs_of(id).unwrap().into_iter().map(|r| (r.slot, r.status)).collect();
        assert_eq!(runs, [(LOGIN, "limit".to_string()), (if back { LOGIN } else { 1 }, "pass".to_string())]);
        assert_eq!((s.task(id).unwrap().status.as_str(), s.spoken_tasks().unwrap().len()), ("done", 0));
    }
}
const DONE_AND_OUT: &str = "echo good > out.txt; echo '{\"type\":\"result\",\"is_error\":false,\"result\":\"done\",\"total_cost_usd\":0.1,\"usage\":{}}'; exit 0";

/// A task whose agents have used up the amount of a key twice goes there a third time where its owner gives another: the
/// key refused nothing.
#[test]
fn a_task_that_used_up_an_amount_twice_goes_on_with_the_next() {
    let _g = env_lock();
    let s = with_a_full_subscription();
    s.set_cfg("capacity_wait_s", "600").unwrap();
    let out: String = over_budget(5.1).iter().map(|l| format!("echo '{l}'\n")).collect();
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, &format!("if [ -e {0}/enough ]; then {DONE}\nelse {out} exit 1; fi", s.kh)));
    s.pay(1, 5.0, API_AT).unwrap();
    let id = task(&s, "x", "x", "grep -q good out.txt", "").id;
    s.claim(id, me()).unwrap();
    let store = Store::open(&s.kh).unwrap();
    let runner = std::thread::spawn(move || run_task(&store, id).unwrap());
    let used_up = |times: usize| until("the amount is used up, and it waits", || s.runs_of(id).unwrap().iter().filter(|r| r.status == "limit").count() == times && its(&s).paid.is_none() && s.task(id).unwrap().result.starts_with("waiting: no account has headroom for "));
    used_up(1);
    s.pay(1, 5.0, API_AT).unwrap();
    used_up(2);
    fs::write(format!("{}/enough", s.kh), "").unwrap();
    s.pay(1, 5.0, API_AT).unwrap();
    until("the runner is done", || runner.is_finished());
    runner.join().unwrap();
    assert_eq!(s.runs_of(id).unwrap().into_iter().map(|r| (r.slot, r.status, r.attempt)).collect::<Vec<_>>(), [(1, "limit".to_string(), 1), (1, "limit".to_string(), 1), (1, "pass".to_string(), 1)]);
}

/// A subscription that a runner has given up, after two agents that worked and were then refused with no window named, does
/// not end the wait where a key may still take the task.
#[test]
fn a_runner_that_gave_up_the_saved_login_still_waits_for_a_key() {
    let _g = env_lock();
    let s = with_a_key();
    s.set_cfg("capacity_wait_s", "600").unwrap();
    let busy: String = ends("rate_limit", 429, "API Error: 429").iter().map(|l| format!("echo '{l}'; ")).collect();
    let worked = r#"echo '{"type":"result","is_error":true,"result":"Claude usage limit reached","usage":{"input_tokens":10,"output_tokens":5}}'; exit 1"#;
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, &format!("case \"$*\" in *--settings*) if [ ! -e {0}/served ]; then {busy} exit 1; fi; {DONE_AND_OUT};; esac\n{worked}", s.kh)));
    let id = task(&s, "x", "x", "grep -q good out.txt", "").id;
    s.claim(id, me()).unwrap();
    let store = Store::open(&s.kh).unwrap();
    let runner = std::thread::spawn(move || run_task(&store, id).unwrap());
    let on = |slot: i64| s.runs_of(id).unwrap().iter().filter(|r| r.slot == slot && r.status == "limit").count();
    until("both have refused, and it waits", || on(LOGIN) == 1 && on(1) == 1 && s.task(id).unwrap().result.starts_with("waiting: "));
    pass_time(&s);
    until("the login is given up", || on(LOGIN) == 2 && s.task(id).unwrap().result.starts_with("waiting: no account has headroom for "));
    fs::write(format!("{}/served", s.kh), "").unwrap();
    s.c.execute("update accounts set windows='{}' where slot=1", []).unwrap();
    until("the runner is done", || runner.is_finished());
    runner.join().unwrap();
    let last = s.runs_of(id).unwrap().pop().unwrap();
    assert_eq!((s.task(id).unwrap().status.as_str(), last.slot, last.status.as_str()), ("done", 1, "pass"));
}
