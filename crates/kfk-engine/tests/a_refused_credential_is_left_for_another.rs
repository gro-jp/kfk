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
    assert_eq!(runs[0].note, "auth rejected on this account; moved to another");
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

/// With no pool, the one account is the login Claude Code has, which kfk hands no token. A session that finds
/// nothing there to sign in with says that the login is missing: the attempt does not count, the task is not
/// started on the login again at once, and it says what puts it right.
#[test]
fn with_no_pool_a_login_that_is_not_signed_in_is_tried_once() {
    let _g = env_lock();
    let s = Store::temp();
    fs::write(format!("{}/out.jsonl", s.kh), include_str!("../../kfk-stream/tests/recorded/not-signed-in.jsonl")).unwrap();
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, &format!("cat {}/out.jsonl; exit 1", s.kh)));
    let t = task(&s, "x", "x", "true", "");
    s.claim(t.id, me()).unwrap();
    run_task(&s, t.id).unwrap();
    let runs = s.runs_of(t.id).unwrap();
    assert_eq!(runs.iter().map(|r| (r.slot, r.status.as_str())).collect::<Vec<_>>(), [(LOGIN, "limit")]);
    let set_aside = s.task(t.id).unwrap();
    assert_eq!((set_aside.status.as_str(), set_aside.attempts), ("blocked", 0));
    assert!(set_aside.result.starts_with("the saved login refused its last attempt at sign-in; its owner signs in (claude, then /login), then run it again"), "{}", set_aside.result);
}
