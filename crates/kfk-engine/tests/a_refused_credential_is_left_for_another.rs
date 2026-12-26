mod common;
use common::*;

/// What an agent prints when its session was given nothing it can sign in with (Claude Code 2.1.358): no word of a
/// token or of a status in what it says, only in what its lines report of the request.
const NOT_SIGNED_IN: &str = include_str!("../../kfk-stream/tests/recorded/key-under-the-tokens-name.jsonl");

/// An account whose credential is refused is left for another, in whatever words Claude Code says it: the attempt
/// does not count, and the account is kept out of the choice for an hour. Before, only the words of a refused
/// token were known: any other refusal was a failed attempt of the task, on the task's count, and the next one went
/// a rung up the task's ladder.
#[test]
fn an_account_whose_credential_is_refused_is_left_for_another() {
    let _g = env_lock();
    let s = Store::temp();
    fs::write(format!("{}/refused.jsonl", s.kh), NOT_SIGNED_IN).unwrap();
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
