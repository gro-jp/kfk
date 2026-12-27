mod common;
use common::*;

/// What an agent prints whose credential the server refuses in words that name no token (Claude Code 2.1.358, a key
/// under the token's name: "Not logged in"): no word of a token or of a status in what it says, only in what its
/// lines report of the request.
const REFUSED: &str = include_str!("../../kfk-stream/tests/recorded/key-under-the-tokens-name.jsonl");

/// An account whose credential is refused is left for another, in whatever words Claude Code says it: the attempt
/// does not count, and the account is kept out of the choice for an hour. Before, only the words of a refused
/// token were known: any other refusal was a failed attempt of the task, on the task's count, and the next one went
/// a rung up the task's ladder.
#[test]
fn an_account_whose_credential_is_refused_is_left_for_another() {
    let _g = env_lock();
    let s = Store::temp();
    fs::write(format!("{}/refused.jsonl", s.kh), REFUSED).unwrap();
    let on_slot_0 = format!("if [ \"$CLAUDE_CODE_OAUTH_TOKEN\" = tok0 ]; then cat {}/refused.jsonl; exit 1; fi", s.kh);
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, &format!("{on_slot_0}\necho good > out.txt; echo '{{\"type\":\"result\",\"is_error\":false,\"result\":\"ok\",\"usage\":{{}}}}'")));
    let v = vault(&s);
    for (slot, tok) in [(0, "tok0"), (1, "tok1")] {
        v.put(slot, tok, "a@b").unwrap();
        s.put_account(slot, "a@b", "").unwrap();
    }
    let w: Wins = [("seven_day".to_string(), Win { util: Some(50.0), ..Default::default() })].into_iter().collect();
    s.record_windows(1, &w, "sonnet").unwrap(); // slot 0 looks emptier, so it is tried first
    let t = task(&s, "x", "x", "grep -q good out.txt", "");
    s.claim(t.id, me()).unwrap();
    let began = now();
    run_task(&s, t.id).unwrap();
    let runs = s.runs_of(t.id).unwrap();
    assert_eq!(runs.iter().map(|r| (r.slot, r.status.as_str())).collect::<Vec<_>>(), [(0, "limit"), (1, "pass")]);
    assert_eq!(runs[0].note, "auth rejected on this account (Not logged in · Please run /login); moved to another");
    let done = s.task(t.id).unwrap();
    assert_eq!((done.status.as_str(), done.attempts), ("done", 1)); // the refused try did not count
    let mark = &s.account(0).unwrap().unwrap().wins["blocked@sonnet"];
    let hour = mark.reset.unwrap() - began;
    assert!(mark.status.as_deref() == Some("rejected") && (3600.0..3700.0).contains(&hour), "{mark:?}");
}

/// A refusal that is not the token's says nothing of the account: a token that the agent's session did not read
/// (no request was sent: Claude Code in a mode that takes no token from its environment), and a session that had a
/// key of its own, which goes before the token (a helper in the settings it reads). The account is not marked and
/// not left for another: the attempt is judged by the task's check as any other, counts, and says what happened.
#[test]
fn a_refusal_that_is_not_the_tokens_is_not_held_against_the_account() {
    let _g = env_lock();
    let unread = (include_str!("../../kfk-stream/tests/recorded/bare-token-not-read.jsonl"), "Claude Code sent no request: it did not read the token it was given; check exit 1");
    let own_key = (include_str!("../../kfk-stream/tests/recorded/key-by-helper-refused.jsonl"), "Claude Code used a key of its own in place of the token it was given (apiKeyHelper), and that key was refused; check exit 1");
    for (said, note) in [unread, own_key] {
        let s = Store::temp();
        fs::write(format!("{}/said.jsonl", s.kh), said).unwrap();
        std::env::set_var("KFK_CLAUDE", fake(&s.kh, &format!("cat {}/said.jsonl; exit 1", s.kh)));
        let v = vault(&s);
        for (slot, tok) in [(0, "tok0"), (1, "tok1")] {
            v.put(slot, tok, "a@b").unwrap();
            s.put_account(slot, "a@b", "").unwrap();
        }
        let t = task(&s, "x", "x", "test -e out.txt", "");
        s.claim(t.id, me()).unwrap();
        run_task(&s, t.id).unwrap();
        let runs = s.runs_of(t.id).unwrap();
        assert!(runs.len() == 3 && runs.iter().all(|r| r.status == "fail"), "{:?}", runs.iter().map(|r| (r.slot, r.status.as_str())).collect::<Vec<_>>());
        assert!(runs[0].note.starts_with(note), "{}", runs[0].note);
        let failed = s.task(t.id).unwrap();
        assert_eq!((failed.status.as_str(), failed.attempts), ("failed", 3));
        for slot in [0, 1] {
            assert!(s.account(slot).unwrap().unwrap().wins.is_empty(), "slot {slot}");
        }
    }
}

/// a Claude that prints `said` and fails, at every start
fn always(s: &Store, said: &str) {
    fs::write(format!("{}/said.jsonl", s.kh), said).unwrap();
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, &format!("cat {}/said.jsonl; exit 1", s.kh)));
}

/// an account whose plan or organization does not allow its sign-in, as Claude Code 2.1.358 describes its fields
const NOT_ALLOWED: &str = r#"{"type":"assistant","message":{"id":"m","usage":{}},"error":"oauth_org_not_allowed","api_error_status":403}
{"type":"result","is_error":true,"result":"no access","api_error_status":403}"#;

const SIGNED_OUT: &str = include_str!("../../kfk-stream/tests/recorded/not-signed-in.jsonl");

/// With no pool, the one account is the login Claude Code has, which kfk hands no token. A session that finds
/// nothing there to sign in with says that the login is missing: the attempt does not count, the task is not
/// started on the login again at once, and it says what puts it right. Where the login is a key that a helper
/// gives, it is the key that its owner mends, and where the account may not sign in this way, another account is
/// what helps: no sign-in would.
#[test]
fn with_no_pool_a_login_that_is_not_signed_in_is_tried_once() {
    let _g = env_lock();
    let key = include_str!("../../kfk-stream/tests/recorded/key-by-helper-refused.jsonl");
    for (said, says) in [
        (SIGNED_OUT, "the saved login refused its last attempt at sign-in (Not logged in · Please run /login); its owner signs in (claude, then /login), then run it again"),
        (key, "the saved login refused its last attempt at sign-in (the key from apiKeyHelper: Invalid API key · Fix external API key); its owner mends that key, then run it again"),
        (NOT_ALLOWED, "the saved login refused its last attempt at sign-in (its plan or organization does not allow this sign-in: no access); its owner puts another account in its place, then run it again"),
        (r#"{"type":"assistant","message":{"id":"m","usage":{}},"error":"authentication_failed","api_error_status":401}"#, "the saved login refused its last attempt at sign-in; its owner signs in (claude, then /login), then run it again"),
    ] {
        let s = Store::temp();
        always(&s, said);
        let t = task(&s, "x", "x", "true", "");
        s.claim(t.id, me()).unwrap();
        run_task(&s, t.id).unwrap();
        let runs = s.runs_of(t.id).unwrap();
        assert_eq!(runs.iter().map(|r| (r.slot, r.status.as_str())).collect::<Vec<_>>(), [(LOGIN, "limit")]);
        let set_aside = s.task(t.id).unwrap();
        assert_eq!((set_aside.status.as_str(), set_aside.attempts, set_aside.result.as_str()), ("blocked", 0, says));
    }
}

/// A task that waits for the saved login says the same of it, and when its runner tries again.
#[test]
fn a_task_that_waits_for_a_refused_login_says_what_mends_it() {
    let _g = env_lock();
    let s = Store::temp();
    always(&s, SIGNED_OUT);
    s.set_cfg("capacity_wait_s", "2").unwrap();
    let t = task(&s, "x", "x", "true", "");
    s.claim(t.id, me()).unwrap();
    let (kh, id) = (s.kh.clone(), t.id);
    let seen = std::thread::spawn(move || {
        let s = Store::open(&kh).unwrap();
        until("the task waits for the login", || s.task(id).unwrap().result.starts_with("waiting: the saved login refused its last attempt at sign-in (Not logged in · Please run /login); its owner signs in (claude, then /login); earliest retry "));
    });
    run_task(&s, t.id).unwrap();
    seen.join().unwrap();
}

/// An account of the pool that refused its sign-in is out of the choice for an hour, and the task that finds no other
/// names it: its owner mends that, no reset does. No command of kfk's is named: an orchestrator would run it.
#[test]
fn a_task_names_the_account_of_the_pool_that_was_refused_at_sign_in() {
    let _g = env_lock();
    let s = Store::temp();
    always(&s, REFUSED);
    vault(&s).put(0, "tok0", "a@b").unwrap();
    s.put_account(0, "a@b", "").unwrap();
    let t = task(&s, "x", "x", "true", "");
    s.claim(t.id, me()).unwrap();
    run_task(&s, t.id).unwrap();
    let says = || s.task(t.id).unwrap().result;
    assert!(says().starts_with("no account has headroom for sonnet; earliest reset ") && says().ends_with("; slot 0 was refused at sign-in, which its owner mends"), "{}", says());
    // so does a task that finds the account kept out already, and never met the refusal itself
    let after = || {
        let t = task(&s, "y", "x", "true", "");
        s.claim(t.id, me()).unwrap();
        run_task(&s, t.id).unwrap();
        assert!(s.runs_of(t.id).unwrap().is_empty());
        s.task(t.id).unwrap().result
    };
    assert!(after().ends_with("; slot 0 was refused at sign-in, which its owner mends"), "{}", after());
    // The owner has signed it in, and it has met a limit since: that is no work for its owner.
    s.c.execute(&format!("insert into runs(task,attempt,slot,model,effort,status,started,ended,note) values({},1,0,'sonnet','e','limit',0,{},'usage limit on this account; moved to another')", t.id, now()), []).unwrap();
    assert!(after().starts_with("no account has headroom for sonnet; earliest reset ") && !after().contains("sign-in"), "{}", after());
}

/// The mark of a refused sign-in keeps the account from one family of models, and the task's next rung may be of
/// another: then the account would have room, and only the task's own refusal keeps its runner away. While the
/// mark stands, the task says who mends it; once the owner has signed the account in, that it can be run again.
#[test]
fn a_refused_account_with_room_for_another_model_is_named_for_as_long_as_it_needs_its_owner() {
    let _g = env_lock();
    for (mended, says) in [
        (false, "slot 0 refused its last attempt at sign-in (Not logged in · Please run /login); its owner signs it in again, then run it again"),
        (true, "slot 0 refused its last attempt at sign-in (Not logged in · Please run /login); run it again"),
    ] {
        let s = Store::temp();
        fs::write(format!("{}/refused.jsonl", s.kh), REFUSED).unwrap();
        // (the agent on slot 1 does no work, so that the next attempt is a rung up; and while it runs, the owner
        // signs slot 0 in again, or does not)
        let mends = if mended { r#"sqlite3 -cmd '.timeout 5000' KH/kfk.db "update accounts set windows='{}' where slot=0""# } else { ":" };
        let body = r#"if [ "$CLAUDE_CODE_OAUTH_TOKEN" = tok0 ]; then cat KH/refused.jsonl; exit 1; fi
MENDS
echo '{"type":"result","is_error":false,"result":"ok","usage":{}}'"#.replace("MENDS", mends).replace("KH", &s.kh);
        std::env::set_var("KFK_CLAUDE", fake(&s.kh, &body));
        let v = vault(&s);
        for (slot, tok) in [(0, "tok0"), (1, "tok1")] {
            v.put(slot, tok, "a@b").unwrap();
            s.put_account(slot, "a@b", "").unwrap();
        }
        let win = |util: f64, status: Option<&str>| Win { util: Some(util), reset: Some(now() + 5000.0), status: status.map(str::to_string) };
        s.record_windows(1, &[("seven_day".to_string(), win(50.0, None))].into_iter().collect(), "sonnet").unwrap(); // slot 0 is tried first
        s.record_windows(1, &[("blocked".to_string(), win(100.0, Some("rejected")))].into_iter().collect(), "opus").unwrap();
        let t = task(&s, "x", "x", "false", "");
        s.claim(t.id, me()).unwrap();
        run_task(&s, t.id).unwrap();
        let runs = s.runs_of(t.id).unwrap();
        assert_eq!(runs.iter().map(|r| (r.slot, r.model.as_str(), r.status.as_str())).collect::<Vec<_>>(), [(0, "sonnet", "limit"), (1, "sonnet", "fail")]);
        assert_eq!(s.task(t.id).unwrap().result, says);
    }
}

/// An agent on an account of the pool whose token cannot be read runs on the login Claude Code has. A refusal there is
/// that login's: it is not held against the account, and the attempt's note says what happened.
#[test]
fn a_refusal_of_the_saved_login_is_not_held_against_an_account_whose_token_cannot_be_read() {
    let _g = env_lock();
    let s = Store::temp();
    always(&s, SIGNED_OUT);
    fs::write(format!("{}/tok.json", s.kh), "not json").unwrap();
    s.put_account(0, "a@b", "").unwrap();
    let t = task(&s, "x", "x", "false", "");
    s.claim(t.id, me()).unwrap();
    run_task(&s, t.id).unwrap();
    let runs = s.runs_of(t.id).unwrap();
    assert!(!runs.is_empty() && runs.iter().all(|r| (r.slot, r.status.as_str()) == (0, "fail")), "{:?}", runs.iter().map(|r| (r.slot, r.status.as_str())).collect::<Vec<_>>());
    assert!(runs[0].note.starts_with("the token of slot 0 could not be read: the agent ran on the login Claude Code has, which was refused; "), "{}", runs[0].note);
    assert!(s.account(0).unwrap().unwrap().wins.is_empty());
}
