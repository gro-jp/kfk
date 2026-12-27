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

/// A task, and an attempt of it that has been begun on the key. (Nothing chooses a key yet: the store is told.)
fn begun(s: &Store) -> (i64, i64) {
    let id = task(s, "x", "x", "grep -q good out.txt", "").id;
    assert!(s.claim(id, me()).unwrap());
    let kfk_store::Gate::Started { run, .. } = s.begin_run(id, me(), 1, "sonnet", "medium", &[]).unwrap() else { panic!() };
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

/// An agent on a key is given it by the helper that its settings name, last of all flags: the key is in no argument and
/// no variable. It goes to the address that its owner said yes to, and neither the caller's environment nor the settings
/// of a repository put another address or another credential in its place.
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
    assert_eq!(args[args.len() - 1], kfk_token::key_settings(&std::env::var("KFK_KEY_HELPER").unwrap(), 1, None, Some(API_AT)));
    let is = |name: &str| env.lines().find_map(|l| l.strip_prefix(&format!("{name}=")));
    assert_eq!((is("ANTHROPIC_BASE_URL"), is("KFK_SLOT")), (Some(API_AT), Some("1")));
    for name in ["ANTHROPIC_API_KEY", "CLAUDE_CODE_OAUTH_TOKEN", "ANTHROPIC_DEFAULT_SONNET_MODEL", "KFK_KEY_HELPER"] {
        assert_eq!(is(name), None, "{name}");
    }
    assert!(!args.join("\n").contains(&key()) && !env.contains(&key()) && !env.contains("X-Api-Key"));
    // what it cost counts against the yes; a key has no usage windows, whatever a stream says
    assert!(fs::read_to_string(format!("{}/runs/{run}/stream.jsonl", s.kh)).unwrap().contains("rate_limit_event"));
    assert_eq!((s.spent(1).unwrap(), its(&s).wins.is_empty(), its(&s).paid.is_some()), (0.01, true, true));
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
/// over: kfk turns that off, and says why. A store that cannot be read says nothing of the key: the runner waits.
#[test]
fn no_agent_is_started_on_a_key_that_is_off_or_cannot_be_handed_over() {
    let _g = env_lock();
    let s = with_a_key();
    prints(&s, &[]);
    let tries = |run: i64| { attempt(&s, &vault(&s), run).unwrap(); let r = s.run(run).unwrap(); (r.status, r.note) };
    let off = |why: &str| ("limit".to_string(), if why.is_empty() { "the API key in slot 1 is off; moved to another".to_string() } else { format!("the API key in slot 1 was turned off ({why}); moved to another") });
    // taken back; and given again only after the attempt had begun, which is no yes to this one
    s.unpay(1).unwrap();
    assert_eq!(tries(begun(&s).1), off(""));
    let (_, run) = begun(&s);
    s.pay(1, 20.0, API_AT).unwrap();
    assert_eq!(tries(run), off(""));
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
    let unread = attempt(&s, &vault(&s), begun(&s).1).unwrap_err().to_string();
    assert!(unread.starts_with("the token store cannot be read ("), "{unread}");
    assert_eq!((its(&s).paid.is_some(), its(&s).wins.is_empty(), started(&s)), (true, true, 0));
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
        assert!(mark.reset.unwrap() > now() + 600.0 && mark.status.as_deref() == Some("rejected"));
    }
}

/// Any other error of the API turns the key off, also one that kfk does not know, and is no failed attempt: the next
/// would run on a dearer model. Claude Code's words for it are kept, never the key.
#[test]
fn an_error_that_is_not_the_servers_turns_the_key_off_and_is_no_failed_attempt() {
    let _g = env_lock();
    let s = with_a_key();
    let holds_it = format!("the key {} is refused", key());
    for (error, status, words) in [("authentication_failed", 401, "Invalid API key"), ("billing_error", 400, "Credit balance too low"), ("invalid_request", 400, "a limit of the workspace"), ("model_not_found", 404, "no such model"), ("something_new", 0, "what is this"), ("authentication_failed", 401, holds_it.as_str()), ("authentication_failed", 401, "")] {
        s.pay(1, 20.0, API_AT).unwrap();
        let r = runs_to_its_end(&s, &ends(error, status, words));
        let a = its(&s);
        assert_eq!((r.status.as_str(), r.check_rc, &r.note), ("limit", None, &format!("the API key in slot 1 was turned off ({}); moved to another", a.unpaid)));
        assert!(a.paid.is_none() && a.wins.is_empty() && !a.unpaid.is_empty() && !a.unpaid.contains(&key()), "{error}: {}", a.unpaid);
        assert!(words == holds_it || words.is_empty() || a.unpaid == words, "{}", a.unpaid);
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

/// A session that says that it had its key from elsewhere (the settings that a company manages go before kfk's) was not
/// paid with this one. Its work is judged; the key is off until its owner has seen to it.
#[test]
fn a_session_that_had_another_key_is_judged_and_turns_this_one_off() {
    let _g = env_lock();
    let s = with_a_key();
    let r = runs_to_its_end(&s, &[r#"{"type":"system","subtype":"init","apiKeySource":"ANTHROPIC_API_KEY"}"#.to_string(), r#"{"type":"result","is_error":false,"result":"done","usage":{}}"#.to_string()]);
    assert_eq!((r.status.as_str(), its(&s).paid, its(&s).unpaid.as_str()), ("pass", None, "Claude Code did not use it: it had a key from ANTHROPIC_API_KEY"));
}
