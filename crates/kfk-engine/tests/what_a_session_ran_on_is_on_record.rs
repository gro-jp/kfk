mod common;
use common::*;
use std::process::{Command, Stdio};

/// something of the shape of an API key (never written out: a scan for secrets would take it for one)
fn key() -> String {
    format!("{}{}", kfk_token::KEY_PREFIX, "k".repeat(95))
}

/// of what kind the account of a task's only attempt was, and where its session said it had its key from
fn on_record(s: &Store, t: &Task) -> (Option<String>, Option<String>) {
    s.c.query_row("select kind, src from runs where task=?1", [t.id], |r| Ok((r.get(0)?, r.get(1)?))).unwrap()
}

/// a task on account 0, which its runner has run
fn ran(s: &Store, title: &str) -> Task {
    s.put_account(0, "a@b", "").unwrap();
    vault(s).put(0, "tok0", "a@b").unwrap();
    let t = task(s, title, "x", "grep -q good out.txt", "");
    assert!(s.claim(t.id, me()).unwrap());
    run_task(s, t.id).unwrap();
    assert_eq!(s.task(t.id).unwrap().status, "done", "{}", s.task(t.id).unwrap().result);
    t
}

/// a program that writes down its arguments and prints a key, under a path that a shell has to be given in quotes
fn helper(s: &Store) -> String {
    let dir = format!("{}/it's a place", s.kh);
    fs::create_dir_all(&dir).unwrap();
    let p = format!("{dir}/helper");
    fs::write(&p, format!("#!/bin/sh\nprintf '%s\\n' \"$@\" > '{}/args.txt'\necho '{}'\n", s.kh, key())).unwrap();
    fs::set_permissions(&p, fs::Permissions::from_mode(0o755)).unwrap();
    format!("'{}' _key 7", p.replace('\'', "'\\''"))
}

fn settings(s: &Store, name: &str, helper: &str) -> String {
    let p = format!("{}/{name}.json", s.kh);
    fs::write(&p, format!("{{\"apiKeyHelper\":\"{}\"}}", helper.replace('\\', "\\\\"))).unwrap();
    p
}

#[test]
fn an_agent_on_an_accounts_token_ran_on_no_key() {
    let _g = env_lock();
    let s = Store::temp();
    std::env::set_var("KFK_CLAUDE", fake_claude());
    assert_eq!(on_record(&s, &ran(&s, "x")), (Some("sub".into()), Some("none".into())));
    // a Claude Code that does not say: nothing is concluded from it
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, DONE));
    assert_eq!(on_record(&s, &ran(&s, "y")), (Some("sub".into()), None));
}

/// The settings that the owner's flags give an agent can name a helper for a key of theirs, and Claude Code then takes
/// that key before the token it was handed. That it did is on record, and the key itself nowhere.
#[test]
fn an_agent_that_ran_on_a_key_of_its_owners_settings_says_so_on_record() {
    let _g = env_lock();
    let s = Store::temp();
    std::env::set_var("KFK_CLAUDE", fake_claude());
    s.set_cfg("agent_flags", &format!("--settings {}", settings(&s, "key", &helper(&s)))).unwrap();
    let t = ran(&s, "x");
    assert_eq!(on_record(&s, &t), (Some("sub".into()), Some("apiKeyHelper".into())));
    assert_eq!(fs::read_to_string(format!("{}/args.txt", s.kh)).unwrap(), "_key\n7\n");
    assert!(!s.account(0).unwrap().unwrap().wins.values().any(|w| w.status.as_deref() == Some("rejected")));
    let dir = format!("{}/runs/{}", s.kh, s.runs_of(t.id).unwrap()[0].id);
    let files: Vec<_> = fs::read_dir(&dir).unwrap().map(|f| f.unwrap().path()).collect();
    assert!(files.len() >= 2 && files.iter().all(|f| !String::from_utf8_lossy(&fs::read(f).unwrap()).contains(&key())), "{files:?}");
}

/// What the stand-in prints where a key is refused or its helper fails is read as what Claude Code printed there
/// (recorded with made-up keys, Claude Code 2.1.358).
#[test]
fn the_stand_in_ends_on_a_key_as_claude_code_does() {
    let _g = env_lock();
    let s = Store::temp();
    fs::write(format!("{}/answers", s.kh), format!("{} * refused\n", key())).unwrap();
    let _w = with(&[("KFK_FAKE_ANSWERS", &format!("{}/answers", s.kh))]);
    let says = |settings: Option<String>, given: Option<String>| {
        let mut c = Command::new(fake_claude());
        c.args(["-p", "x", "--model", "haiku"]).args(settings.iter().flat_map(|f| ["--settings", f.as_str()])).env_remove("ANTHROPIC_API_KEY").envs(given.map(|k| ("ANTHROPIC_API_KEY", k))).stdin(Stdio::null());
        let out = c.output().unwrap();
        assert!(!out.status.success());
        let (text, beside) = (String::from_utf8(out.stdout).unwrap(), String::from_utf8(out.stderr).unwrap());
        assert!(!text.contains(&key()) && !beside.contains(&key()));
        (text, beside)
    };
    let read = |text: &str| {
        let p = kfk_stream::parse(text);
        (p.key_source.clone(), p.api_error.clone(), p.api_status, p.auth, p.unsent, p.error, p.text.clone())
    };
    let good = helper(&s);
    let (thrice, helper_fails) = (|why: &str| format!("apiKeyHelper failed: {why}\n").repeat(3), include_str!("../../kfk-stream/tests/recorded/helper-fails.jsonl"));
    for ((said, beside), recorded, tells) in [
        (says(Some(settings(&s, "refused", &good)), None), include_str!("../../kfk-stream/tests/recorded/key-by-helper-refused.jsonl"), String::new()),
        (says(None, Some(key())), include_str!("../../kfk-stream/tests/recorded/key-in-environment-refused.jsonl"), String::new()),
        // (beside the stream Claude Code says three times what the helper said)
        (says(Some(settings(&s, "fails", "echo no key >&2; exit 3")), None), helper_fails, thrice("exited 3: no key")),
        (says(Some(settings(&s, "empty", "true")), None), helper_fails, thrice("did not return a value")),
    ] {
        assert_eq!((read(&said), beside), (read(recorded), tells), "{said}");
    }
}
