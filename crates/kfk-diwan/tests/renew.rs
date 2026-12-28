use kfk_diwan::*;
use kfk_store::{stage, Seat, Store};
use serde_json::Value;

/// a seat whose node is up on a session that has taken its first step on the work, as the store has it
fn node(s: &Store, name: &str) -> Seat {
    s.put_seat(name, if name == "cos" { "cos" } else { "orch" }, "opus", "high").unwrap();
    s.seat_started(name, "sid-1", 1).unwrap();
    // (what a session has grown by is measured from that step: here from nothing)
    s.seat_acted(name).unwrap();
    // (in these tests a session is replaced at 120k, far below where it compacts)
    s.set_cfg("node_fresh", "120000").unwrap();
    seat(s, name)
}
/// the seat's node starts a session, which takes its first step on the work at once
fn starts(s: &Store, name: &str, sid: &str) {
    s.seat_started(name, sid, 2).unwrap();
    s.seat_acted(name).unwrap();
}
fn seat(s: &Store, name: &str) -> Seat {
    s.seat(name).unwrap().unwrap()
}
/// a line of a transcript: an answer given with this much context
fn answer(input: i64, cache_write: i64, cache_read: i64, side: bool) -> String {
    format!(r#"{{"type":"assistant","isSidechain":{side},"message":{{"id":"m","usage":{{"input_tokens":{input},"cache_creation_input_tokens":{cache_write},"cache_read_input_tokens":{cache_read},"output_tokens":9}}}}}}"#)
}

#[test]
fn a_node_is_started_with_its_status_line_and_the_hooks_that_tell_kfk_of_its_turns() {
    let v = node_settings("/opt/kfk dir/kfk");
    assert_eq!(v["statusLine"]["command"], "'/opt/kfk dir/kfk' _statusline");
    assert_eq!(v["crossSessionInbound"], "accept");
    assert_eq!(v["hooks"].as_object().unwrap().len(), 6);
    for (hook, event) in [("Stop", "stop"), ("StopFailure", "failed"), ("UserPromptSubmit", "prompt"), ("PostToolUse", "tool"), ("PreCompact", "precompact"), ("SessionStart", "compact")] {
        let h = &v["hooks"][hook][0];
        assert_eq!((h["hooks"][0]["type"].as_str(), h["hooks"][0]["command"].as_str()), (Some("command"), Some(format!("'/opt/kfk dir/kfk' _hook {event}").as_str())), "{hook}");
        // only the start of a session after a compaction is told, not every start
        assert_eq!(h.get("matcher").and_then(Value::as_str), (hook == "SessionStart").then_some("compact"), "{hook}");
    }
    let said = pickup_prompt("its context had reached 123k");
    assert!(said.starts_with("kfk: you start with a new session. The one before yours was replaced (its context had reached 123k)") && said.contains("Run `kfk brief` now"), "{said}");
}

#[test]
fn the_context_of_a_node_is_what_its_own_last_answer_was_given_with() {
    let text = [r#"{"type":"user","message":{"content":"M-1"}}"#.to_string(), answer(2, 300, 1000, false), "not json".to_string(), r#"{"type":"assistant","message":{"id":"no usage"}}"#.to_string(), answer(5, 5, 5, true), r#"{"type":"system","subtype":"turn_duration"}"#.to_string()].join("\n");
    // (the answer of an agent it started is not its own, and a line without usage says nothing)
    assert_eq!(tail_ctx(&text), Some(1302));
    assert_eq!(tail_ctx(&format!("{text}\n{}", answer(1, 0, 0, false))), Some(1));
    assert_eq!(tail_ctx("{\"type\":\"user\"}\n"), None);
    assert_eq!(tail_ctx(""), None);
}

#[test]
fn the_end_of_a_transcript_is_read_from_the_first_whole_line() {
    let dir = std::env::temp_dir().join(format!("kfk-tail-{}", uuid::Uuid::new_v4().simple()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("t.jsonl").to_string_lossy().into_owned();
    std::fs::write(&path, "first line\nsecond line\nthird\n").unwrap();
    assert_eq!(transcript_end(&path, 1000).as_deref(), Some("first line\nsecond line\nthird\n"));
    assert_eq!(transcript_end(&path, 10).as_deref(), Some("third\n")); // (the cut falls in the second line)
    assert_eq!(transcript_end(&path, 3).as_deref(), Some("")); // (no line is whole in so little)
    assert_eq!(transcript_end(&format!("{path}.gone"), 10), None);
}

#[test]
fn a_session_is_replaced_while_its_node_has_room_to_hand_over_before_it_compacts() {
    // the setting, where the session compacts far above it
    assert_eq!(fresh_at(450_000, 650_000), 450_000);
    assert_eq!(fresh_at(350_000, 500_000), 350_000);
    assert_eq!(fresh_at(120_000, 500_000), 120_000);
    // and no more than leaves three tenths of the size at which it compacts
    assert_eq!(fresh_at(350_000, 400_000), 280_000);
    assert_eq!(fresh_at(450_000, 500_000), 350_000);
    assert_eq!(fresh_at(500_000, 650_000), 455_000);
    assert_eq!(fresh_at(900_000, 1_000_000), 700_000);
    // or 80k, where that is more: a session that compacts at 200k is replaced at 120k
    assert_eq!(fresh_at(350_000, 200_000), 120_000);
    assert_eq!(fresh_at(350_000, 0), 350_000); // (nothing is known of where it compacts)
    // a size too small to leave that room: replaced as soon as it has grown, not never
    assert_eq!(fresh_at(350_000, 100_000), 20_000);
    assert_eq!(fresh_at(350_000, 60_000), 1);
    // 0: no session is replaced for what it has grown to
    assert_eq!(fresh_at(0, 500_000), 0);
    assert_eq!(fresh_at(-1, 0), 0);
    // by the settings for the seat's role, and by what its status line said its model takes: a session compacts
    // no later than there, whatever kfk asks for
    let s = Store::temp();
    let o = node(&s, "o1");
    let c = node(&s, "cos");
    // As kfk is shipped the setting stands as it is: where a node compacts by default leaves the room for it.
    // (`node` set it for these tests.)
    s.unset_cfg("node_fresh").unwrap();
    assert_eq!((s.cfgi("node_fresh"), fresh_of(&s, &o), fresh_of(&s, &c)), (450_000, 450_000, 450_000));
    s.set_cfg("node_fresh", "350000").unwrap();
    assert_eq!((fresh_of(&s, &o), fresh_of(&s, &c)), (350_000, 350_000));
    s.set_cfg("orch_compact", "400000").unwrap();
    assert_eq!((fresh_of(&s, &o), fresh_of(&s, &c)), (280_000, 350_000));
    s.seat_ctx("cos", 50_000, 200_000, 0).unwrap();
    assert_eq!(fresh_of(&s, &seat(&s, "cos")), 120_000);
    s.seat_ctx("cos", 50_000, 1_000_000, 0).unwrap();
    assert_eq!(fresh_of(&s, &seat(&s, "cos")), 350_000);
}

#[test]
fn a_session_is_due_for_a_new_one_when_it_has_grown_past_what_a_new_one_is_given_for() {
    let s = Store::temp();
    let o = node(&s, "o1");
    // its context is below what a new session is given for, or not known
    assert_eq!(due(&o, Some(119_999), 120_000), None);
    assert_eq!(due(&o, None, 120_000), None);
    // it has reached it
    assert_eq!(due(&o, Some(123_456), 120_000).as_deref(), Some("its context had reached 123k"));
    // What a session read to pick its work up is not what it has grown by: one that took its first step on the
    // work at 110k is left until it has grown since. Replaced at once, it would leave the same reading to the next.
    s.seat_started("o1", "sid-2", 2).unwrap();
    s.seat_ctx("o1", 50_000, 0, 0).unwrap();
    s.seat_ctx("o1", 110_000, 0, 0).unwrap();
    s.seat_acted("o1").unwrap();
    let o = seat(&s, "o1");
    assert_eq!((o.ctx0, o.acted_ctx), (Some(50_000), Some(110_000)));
    assert_eq!(due(&o, Some(110_000 + GROWN - 1), 120_000), None);
    assert_eq!(due(&o, Some(110_000 + GROWN), 120_000).as_deref(), Some("its context had reached 130k"));
    // (the first step only: a later one does not move it)
    s.seat_ctx("o1", 128_000, 0, 0).unwrap();
    s.seat_acted("o1").unwrap();
    assert_eq!(seat(&s, "o1").acted_ctx, Some(110_000));
    // one that has taken no step yet is left until it has read more than picking its work up takes
    s.seat_started("o1", "sid-3", 3).unwrap();
    s.seat_ctx("o1", 50_000, 0, 0).unwrap();
    let o = seat(&s, "o1");
    assert_eq!((o.ctx0, o.acted_ctx), (Some(50_000), None));
    assert_eq!(due(&o, Some(50_000 + PICKUP - 1), 120_000), None);
    assert_eq!(due(&o, Some(50_000 + PICKUP), 120_000).as_deref(), Some("its context had reached 180k"));
    // a session that was compacted in the middle of a turn is due whatever its size
    s.seat_compacted("o1", false).unwrap();
    assert_eq!(due(&seat(&s, "o1"), Some(40_000), 120_000).as_deref(), Some("it had been compacted once"));
    s.seat_compacted("o1", false).unwrap();
    assert_eq!(due(&seat(&s, "o1"), None, 120_000).as_deref(), Some("it had been compacted 2 times"));
    // with node_fresh at 0 no session is replaced for what it has grown to
    assert_eq!(due(&seat(&s, "o1"), Some(900_000), 0), None);
}

#[test]
fn a_node_that_starts_takes_its_session_up_again_unless_that_has_grown_or_handed_over() {
    let s = Store::temp();
    let o = node(&s, "o1");
    let spent_now = |s: &Store| spent(s, &seat(s, "o1"));
    assert_eq!(spent(&s, &o), None); // (its context is not known: a session that has said nothing yet)
    s.seat_ctx("o1", 100_000, 0, 0).unwrap();
    assert_eq!(spent_now(&s), None);
    // grown: not taken up
    s.seat_ctx("o1", 166_000, 0, 0).unwrap();
    assert_eq!(spent_now(&s).as_deref(), Some("its context had reached 166k"));
    s.set_cfg("node_fresh", "0").unwrap();
    assert_eq!(spent_now(&s), None);
    // its hand-off is written: not taken up, whatever the setting
    s.seat_renew("o1", stage::HANDED, None).unwrap();
    assert_eq!(spent_now(&s).as_deref(), Some("it had handed over"));
    s.seat_renew("o1", stage::READY, Some("asked for with kfk fresh")).unwrap();
    assert_eq!(spent_now(&s).as_deref(), Some("asked for with kfk fresh"));
    // asked for its hand-off, with none written yet: taken up again, to write it
    s.set_cfg("node_fresh", "120000").unwrap();
    s.seat_ctx("o1", 1000, 0, 0).unwrap();
    s.seat_renew("o1", stage::ASKED, None).unwrap();
    assert_eq!(spent_now(&s), None);
    // Not for its age: one that has run for longer than a session is kept is small enough to take up, and is asked
    // for its hand-off as its next turn ends. Given up here it would not be asked, and the hours a fleet was down
    // would count against every session it had.
    s.session_open("sid-1", "o1", "orch", 1, "opus", "high").unwrap();
    s.c.execute("update sessions set started=started-25.5*3600 where sid='sid-1'", []).unwrap();
    assert_eq!(aged(&s, &seat(&s, "o1"), kfk_util::now()).unwrap().as_deref(), Some("it had run for 25 hours"));
    assert_eq!(spent_now(&s), None);
    assert_eq!(turn_due(&s, &seat(&s, "o1"), Some(1000), kfk_util::now()).unwrap().as_deref(), Some("it had run for 25 hours"));
    // By where the session of the node that starts will compact, which the settings say, and not by what the node
    // that ran was started with: that one compacted at 200k, and was replaced at 120k.
    s.seat_renew("o1", stage::NONE, None).unwrap();
    s.set_cfg("node_fresh", "350000").unwrap();
    s.seat_ctx("o1", 150_000, 1_000_000, 200_000).unwrap();
    assert_eq!(fresh_of(&s, &seat(&s, "o1")), 120_000);
    assert_eq!(turn_due(&s, &seat(&s, "o1"), Some(150_000), 0.0).unwrap().as_deref(), Some("its context had reached 150k"));
    assert_eq!(spent_now(&s), None);
    // (and where the setting was lowered to that since, the node that starts could not hold it either)
    s.set_cfg("orch_compact", "200000").unwrap();
    assert_eq!(spent_now(&s).as_deref(), Some("its context had reached 150k"));
    // a seat without a session has none to take up
    s.seat_renewed("o1", "x").unwrap();
    s.seat_renew("o1", stage::READY, None).unwrap();
    assert_eq!(spent_now(&s), None);
}

#[test]
fn a_session_is_taken_up_only_where_it_fits_what_its_model_takes_on_the_account() {
    let s = Store::temp();
    let o = node(&s, "o1");
    // how large it is is not known: nothing says that it does not fit
    assert_eq!(too_large(&s, &o, 3).unwrap(), None);
    // No node has run opus on the account in slot 3 yet. The least a model takes is assumed of it there: a session
    // fits while it leaves room in that.
    s.seat_ctx("o1", 119_000, 0, 0).unwrap();
    assert_eq!(too_large(&s, &seat(&s, "o1"), 3).unwrap(), None);
    s.seat_ctx("o1", 300_000, 0, 0).unwrap();
    assert_eq!(too_large(&s, &seat(&s, "o1"), 3).unwrap().as_deref(), Some("its context had reached 300k, and what opus takes on its account is not known yet"));
    // one has, and said that it takes a million there: the session fits
    s.window_seen("opus", 3, 1_000_000).unwrap();
    assert_eq!(too_large(&s, &seat(&s, "o1"), 3).unwrap(), None);
    // not on an account where the model takes 200k
    s.window_seen("opus", 4, 200_000).unwrap();
    assert_eq!(too_large(&s, &seat(&s, "o1"), 4).unwrap().as_deref(), Some("its context of 300k leaves no room in the 200k that opus takes on its account"));
    // and a seat that was given another model says nothing of that one
    s.put_seat("o1", "orch", "haiku", "high").unwrap();
    assert!(too_large(&s, &seat(&s, "o1"), 3).unwrap().unwrap().ends_with("what haiku takes on its account is not known yet"));
    // Where nobody has said what the model takes on the account (a kfk that was upgraded while the fleet was down
    // has asked nobody yet), what the node of this very session said stands, if it ran this model there: the
    // session fitted. Not on another account, and not for another model.
    s.session_open("sid-1", "o1", "orch", 5, "haiku", "high").unwrap();
    s.seat_ctx("o1", 300_000, 1_000_000, 0).unwrap();
    assert_eq!(too_large(&s, &seat(&s, "o1"), 5).unwrap(), None);
    assert!(too_large(&s, &seat(&s, "o1"), 6).unwrap().unwrap().ends_with("is not known yet"));
    s.put_seat("o1", "orch", "sonnet", "high").unwrap();
    assert!(too_large(&s, &seat(&s, "o1"), 5).unwrap().unwrap().ends_with("what sonnet takes on its account is not known yet"));
    // (what was said of the model on the account goes before it)
    s.put_seat("o1", "orch", "haiku", "high").unwrap();
    s.window_seen("haiku", 5, 200_000).unwrap();
    assert!(too_large(&s, &seat(&s, "o1"), 5).unwrap().unwrap().contains("leaves no room in the 200k that haiku takes"));
    // a seat without a session has none to take up
    s.seat_renewed("o1", "x").unwrap();
    assert_eq!(too_large(&s, &seat(&s, "o1"), 4).unwrap(), None);
}

#[test]
fn a_session_that_has_run_for_longer_than_one_is_kept_is_replaced_as_a_turn_ends() {
    let s = Store::temp();
    let o = node(&s, "cos");
    let now = kfk_util::now();
    // (a session that is not on record has no age)
    assert_eq!(aged(&s, &o, now + 99.0 * 3600.0).unwrap(), None);
    s.session_open("sid-1", "cos", "cos", 1, "fable", "high").unwrap();
    assert_eq!(aged(&s, &o, now).unwrap(), None);
    assert_eq!(turn_end(&s, &o, Some(60_000), "", (0, 0), now).unwrap(), Verdict::Go);
    // after the hours of the setting node_age_h (24)
    assert_eq!(aged(&s, &o, now + 23.9 * 3600.0).unwrap(), None);
    assert_eq!(aged(&s, &o, now + 24.5 * 3600.0).unwrap().as_deref(), Some("it had run for 24 hours"));
    // not in the middle of a turn: that is for a session that runs out of room
    assert_eq!(mid_turn(&s, &o, Some(60_000)).unwrap(), None);
    // 0: a session is kept for any time
    s.set_cfg("node_age_h", "0").unwrap();
    assert_eq!(aged(&s, &o, now + 99.0 * 3600.0).unwrap(), None);
    s.set_cfg("node_age_h", "24").unwrap();
    // as a turn ends it is asked for its hand-off, small as it is
    let Verdict::Ask(asked) = turn_end(&s, &o, Some(60_000), "", (0, 0), now + 30.5 * 3600.0).unwrap() else { panic!("not asked") };
    assert!(asked.contains("(it had run for 30 hours)"), "{asked}");
    assert_eq!(seat(&s, "cos").renew, stage::ASKED);
    // a seat that has no session has none to age
    s.seat_renewed("cos", "x").unwrap();
    assert_eq!(aged(&s, &seat(&s, "cos"), now + 99.0 * 3600.0).unwrap(), None);
}

#[test]
fn diwan_gives_a_node_its_new_session_when_its_turn_has_ended_or_it_was_compacted_too_often() {
    let s = Store::temp();
    let o = node(&s, "o1");
    let fresh = 120_000;
    assert_eq!(renew_now(&o, 3, fresh), None);
    s.seat_renew("o1", stage::ASKED, Some("its context had reached 123k")).unwrap();
    assert_eq!(renew_now(&seat(&s, "o1"), 3, fresh), None); // (its turn goes on: it writes its hand-off)
    s.seat_renew("o1", stage::READY, None).unwrap();
    assert_eq!(renew_now(&seat(&s, "o1"), 3, fresh), Some(("its context had reached 123k".to_string(), false)));
    // compacted as often as node_compactions allows in one turn: in the middle of it, whoever is at its window
    for _ in 0..3 {
        s.seat_compacted("o1", false).unwrap();
    }
    assert_eq!(renew_now(&seat(&s, "o1"), 3, fresh), Some(("it had been compacted 3 times in one turn, which had not ended".to_string(), true)));
    assert_eq!(renew_now(&seat(&s, "o1"), 4, fresh), Some(("its context had reached 123k".to_string(), false)));
    // 0: never for that
    s.seat_started("o1", "sid-2", 2).unwrap();
    s.seat_compacted("o1", false).unwrap();
    assert_eq!(renew_now(&seat(&s, "o1"), 0, fresh), None);
    assert_eq!(renew_now(&seat(&s, "o1"), 1, fresh), Some(("it had been compacted once in one turn, which had not ended".to_string(), true)));
    // nor where no session is replaced for what it has grown to (node_fresh 0); one that was asked for still is
    assert_eq!(renew_now(&seat(&s, "o1"), 1, 0), None);
    s.seat_renew("o1", stage::READY, None).unwrap();
    assert_eq!(renew_now(&seat(&s, "o1"), 0, 0), Some(("a new session was asked for".to_string(), false)));
}

#[test]
fn only_the_compactions_of_the_turn_a_node_is_in_count_for_replacing_it_in_the_middle_of_that_turn() {
    let s = Store::temp();
    let o = node(&s, "o1");
    s.set_cfg("node_fresh", "0").unwrap(); // (so that no turn end asks for a hand-off here)
    // two compactions in a turn, which ends; two more in the next: four in the session, and no turn had three
    for turn in 0..2 {
        s.seat_compacted("o1", false).unwrap();
        s.seat_compacted("o1", false).unwrap();
        assert_eq!(renew_now(&seat(&s, "o1"), 3, 120_000), None, "turn {turn}");
        assert_eq!(turn_end(&s, &o, None, "", (0, 0), kfk_util::now()).unwrap(), Verdict::Go);
    }
    assert_eq!((seat(&s, "o1").compactions, seat(&s, "o1").compactions_seen), (4, 4));
    // a turn that begins counts from where the session stands, also when the one before it never ended
    s.seat_compacted("o1", false).unwrap();
    turn_begins(&s, &o, "go on").unwrap();
    s.seat_compacted("o1", false).unwrap();
    s.seat_compacted("o1", false).unwrap();
    assert_eq!(renew_now(&seat(&s, "o1"), 3, 120_000), None);
    s.seat_compacted("o1", false).unwrap();
    assert_eq!(renew_now(&seat(&s, "o1"), 3, 120_000), Some(("it had been compacted 3 times in one turn, which had not ended".to_string(), true)));
}

#[test]
fn who_typed_last_in_a_window_is_read_from_the_terminals_that_show_it() {
    assert_eq!(CLIENTS.split('\t').count(), 4);
    // a terminal on the fleet's session (kfk attach), with no group or in its own; one in the web view, which has a
    // session of its own in the fleet's group; one on a session of somebody else's that has a window of the name
    let clients = "100\t\tkfk\tcos\n150\tkfk\tkfk\to1\n180\tkfk\tkfk-web-7\tcos\n190\t\tmine\tcos\n195\tother\tother-web-1\tcos\nno-number\t\tkfk\tcos\na line of another shape\n";
    assert_eq!(typed_ago_in(clients, "kfk", "cos", 200.0), Some(20.0));
    assert_eq!(typed_ago_in(clients, "kfk", "o1", 200.0), Some(50.0));
    assert_eq!(typed_ago_in(clients, "kfk", "o2", 200.0), None);
    assert_eq!(typed_ago_in(clients, "mine", "cos", 200.0), Some(10.0));
    assert_eq!(typed_ago_in("", "kfk", "cos", 200.0), None);
}

#[test]
fn a_node_whose_session_has_grown_is_asked_for_its_hand_off_once_and_is_ready_when_its_turn_ends_again() {
    let s = Store::temp();
    let o = node(&s, "o1");
    // nothing is due: the turn ends, and what it said is kept
    assert_eq!(turn_end(&s, &o, Some(50_000), "waiting for M-1", (0, 0), kfk_util::now()).unwrap(), Verdict::Go);
    assert_eq!((seat(&s, "o1").renew, seat(&s, "o1").said), (stage::NONE, "waiting for M-1".to_string()));
    // its context has reached node_fresh: it is asked, in words that say why and what to write
    let Verdict::Ask(asked) = turn_end(&s, &o, Some(131_000), "M-1: T-4 runs", (0, 0), kfk_util::now()).unwrap() else { panic!("not asked") };
    assert!(asked.starts_with("kfk: this session is replaced by a new one now (its context had reached 131k).") && asked.contains("`kfk handoff \"<text>\"` (at most 6000 characters") && asked.ends_with("Then stop, and start nothing new."), "{asked}");
    assert!(!asked.contains("This session still has"), "{asked}");
    let o = seat(&s, "o1");
    assert_eq!((o.renew, o.renew_why.as_deref(), o.said.as_str()), (stage::ASKED, Some("its context had reached 131k"), "M-1: T-4 runs"));
    // it writes the hand-off and stops: ready for diwan, and what it said before it was asked is what is kept
    s.seat_handoff("o1", "M-1: merge kfk/T4 when it passes", Some("x")).unwrap();
    assert_eq!(turn_end(&s, &seat(&s, "o1"), Some(132_000), "Hand-off written.", (0, 0), kfk_util::now()).unwrap(), Verdict::Go);
    let o = seat(&s, "o1");
    assert_eq!((o.renew, o.said.as_str()), (stage::READY, "M-1: T-4 runs"));
    // a turn that ends while it waits for diwan changes nothing
    assert_eq!(turn_end(&s, &o, Some(133_000), "again", (0, 0), kfk_util::now()).unwrap(), Verdict::Go);
    assert_eq!((seat(&s, "o1").renew, seat(&s, "o1").said), (stage::READY, "M-1: T-4 runs".to_string()));
    // a turn begins before diwan came: it is not replaced in the middle of it, and is ready when that turn ends.
    // What it was told is kept, and so is what it answered: the hand-off holds neither.
    s.c.execute("update seats set handoff_at=handoff_at-20, said_at=said_at-30 where seat='o1'", []).unwrap();
    turn_begins(&s, &o, " cos: M-1 goes on the branch release/2 \n").unwrap();
    assert_eq!((seat(&s, "o1").renew, seat(&s, "o1").told), (stage::ASKED, "cos: M-1 goes on the branch release/2".to_string()));
    assert_eq!(turn_end(&s, &seat(&s, "o1"), None, "Noted on M-1.", (0, 0), kfk_util::now()).unwrap(), Verdict::Go);
    assert_eq!((seat(&s, "o1").renew, seat(&s, "o1").said), (stage::READY, "Noted on M-1.".to_string()));
    // diwan does not come for long (someone types, or the new session could not start), and another turn begins: the
    // hand-off is old by now, so the node is asked for one again as this turn ends, for the same reason
    s.c.execute("update seats set handoff_at=handoff_at-700 where seat='o1'", []).unwrap();
    turn_begins(&s, &seat(&s, "o1"), "and now?").unwrap();
    assert_eq!(seat(&s, "o1").renew, stage::DUE);
    let Verdict::Ask(again) = turn_end(&s, &seat(&s, "o1"), None, "T-6 is next.", (0, 0), kfk_util::now()).unwrap() else { panic!("not asked again") };
    assert!(again.starts_with("kfk: this session is replaced by a new one now ("), "{again}");
    s.seat_said("o1", "Noted on M-1.").unwrap();
    // one that was asked and stops without a hand-off is ready all the same: it is asked once in a turn
    s.seat_started("o1", "sid-2", 2).unwrap();
    s.seat_renew("o1", stage::ASKED, Some("x")).unwrap();
    assert_eq!(turn_end(&s, &seat(&s, "o1"), None, "", (0, 0), kfk_util::now()).unwrap(), Verdict::Go);
    assert_eq!((seat(&s, "o1").renew, seat(&s, "o1").said), (stage::READY, "Noted on M-1.".to_string()));
}

#[test]
fn a_node_that_was_asked_for_its_hand_off_in_a_turn_that_never_ended_is_asked_again() {
    let s = Store::temp();
    let o = node(&s, "o1");
    // asked as its turn ended; the owner interrupts it before it has written anything, and its turn does not end
    let Verdict::Ask(_) = turn_end(&s, &o, Some(131_000), "M-1: T-4 runs", (0, 0), kfk_util::now()).unwrap() else { panic!("not asked") };
    assert_eq!(seat(&s, "o1").renew, stage::ASKED);
    // the next turn begins: a new session is still due, and the node is asked again when this turn ends
    turn_begins(&s, &seat(&s, "o1"), "what is T-4 waiting for?").unwrap();
    assert_eq!(seat(&s, "o1").renew, stage::DUE);
    let Verdict::Ask(asked) = turn_end(&s, &seat(&s, "o1"), Some(132_000), "For its check.", (0, 0), kfk_util::now()).unwrap() else { panic!("not asked again") };
    assert!(asked.contains("(its context had reached 131k)"), "{asked}");
    // the same when its node was started again on that session meanwhile (moved to another account, say)
    s.seat_started("o1", "sid-1", 7).unwrap();
    assert_eq!((seat(&s, "o1").renew, seat(&s, "o1").renew_why.as_deref()), (stage::DUE, Some("its context had reached 131k")));
    // one that had written its hand-off is not asked again by a turn that begins
    s.seat_handoff("o1", "M-1: T-4 waits for its check", Some("x")).unwrap();
    turn_begins(&s, &seat(&s, "o1"), "and T-5?").unwrap();
    assert_eq!(seat(&s, "o1").renew, stage::HANDED);
}

#[test]
fn what_a_node_is_told_is_kept_unless_it_is_kfk_or_a_background_command_that_tells_it() {
    let s = Store::temp();
    let o = node(&s, "o1");
    for prompt in ["kfk: this node was restarted (kfk up); your session is kept.", "<task-notification>\n<task-id>b1</task-id>", "  \n"] {
        turn_begins(&s, &o, prompt).unwrap();
        assert_eq!((seat(&s, "o1").told, seat(&s, "o1").told_at), (String::new(), None), "{prompt}");
    }
    // a message of another node is kept as who said what, without what Claude Code wraps it in
    turn_begins(&s, &o, "<cross-session-message from=\"uds:/tmp/cc-socks/36158.sock\" from-name=\"cos\" from-mode=\"prompting\">\nM-3 is yours\n</cross-session-message>\n").unwrap();
    assert_eq!(seat(&s, "o1").told, "cos: M-3 is yours");
    assert!(seat(&s, "o1").told_at.is_some());
    assert_eq!(seat(&s, "o1").renew, stage::NONE);
    // (a wrapping of another shape is kept as it came)
    for other in ["<cross-session-message from=\"cos\">M-3 is yours</cross-session-message>", "<cross-session-message from-name=\"cos\">M-3 is yours", "<cross-session-message from-name=\"cos</cross-session-message>", "<cross-session-message M-3</cross-session-message>"] {
        assert_eq!(heard(&format!(" {other}\n")), other);
    }
    assert_eq!(heard(" which branch? "), "which branch?");
}

#[test]
fn a_node_whose_session_grows_in_the_middle_of_a_turn_is_told_once_and_asked_as_the_turn_ends() {
    let s = Store::temp();
    let o = node(&s, "o1");
    // below what a new session is given for: nothing
    assert_eq!(mid_turn(&s, &o, Some(100_000)).unwrap(), None);
    assert_eq!(seat(&s, "o1").renew, stage::NONE);
    // grown: told to finish its step and hand over, and a new session is due from then on
    let said = mid_turn(&s, &o, Some(130_000)).unwrap().unwrap();
    assert!(said.starts_with("kfk: this session is replaced by a new one when this turn ends (its context had reached 130k).") && said.contains("Finish the step you are in, and start no new one.") && said.contains("`kfk handoff") && said.ends_with("and end the turn."), "{said}");
    let o = seat(&s, "o1");
    assert_eq!((o.renew, o.renew_why.as_deref()), (stage::DUE, Some("its context had reached 130k")));
    // told once: not after the next tool call
    assert_eq!(mid_turn(&s, &o, Some(140_000)).unwrap(), None);
    // it ends its turn without a hand-off: asked then, for the same reason
    let Verdict::Ask(asked) = turn_end(&s, &o, Some(141_000), "T-4 passed", (0, 0), kfk_util::now()).unwrap() else { panic!("not asked") };
    assert!(asked.contains("(its context had reached 130k)"), "{asked}");
    // one that wrote its hand-off when it was told is not asked again
    s.seat_started("o1", "sid-2", 2).unwrap();
    s.seat_compacted("o1", false).unwrap();
    assert!(mid_turn(&s, &seat(&s, "o1"), None).unwrap().unwrap().contains("(it had been compacted once)"));
    s.seat_handoff("o1", "M-1: T-5 next", Some("x")).unwrap();
    assert_eq!(turn_end(&s, &seat(&s, "o1"), None, "", (0, 0), kfk_util::now()).unwrap(), Verdict::Go);
    assert_eq!((seat(&s, "o1").renew, seat(&s, "o1").renew_why.as_deref()), (stage::READY, Some("it had been compacted once")));
}

#[test]
fn a_new_session_that_was_asked_for_is_asked_of_the_node_at_the_end_of_its_turn_whatever_its_size() {
    let s = Store::temp();
    node(&s, "cos");
    s.seat_renew("cos", stage::DUE, Some("asked for with kfk fresh")).unwrap();
    // (with what the session still has running named, so that the hand-off says what to start again)
    let Verdict::Ask(asked) = turn_end(&s, &seat(&s, "cos"), Some(1000), "", (1, 2), kfk_util::now()).unwrap() else { panic!("not asked") };
    assert!(asked.contains("(asked for with kfk fresh)") && asked.contains("This session still has 1 background command and 2 scheduled wake-ups: they end with it"), "{asked}");
    assert_eq!(seat(&s, "cos").renew, stage::ASKED);
    // asked for without a reason on record
    s.seat_started("cos", "sid-2", 2).unwrap();
    s.seat_renew("cos", stage::DUE, None).unwrap();
    let Verdict::Ask(asked) = turn_end(&s, &seat(&s, "cos"), None, "", (2, 0), kfk_util::now()).unwrap() else { panic!("not asked") };
    assert!(asked.contains("(a new session was asked for)") && asked.contains("This session still has 2 background commands: they end with it"), "{asked}");
}

#[test]
fn a_compaction_in_the_middle_of_a_turn_is_counted_and_the_node_is_told_that_its_session_ends_with_the_turn() {
    let s = Store::temp();
    node(&s, "o1");
    s.session_open("sid-1", "o1", "orch", 1, "opus", "high").unwrap();
    s.seat_in_turn("o1", true).unwrap();
    s.seat_ctx("o1", 467_000, 0, 0).unwrap();
    let o = seat(&s, "o1");
    let said = compacted(&s, &o, o.ctx).unwrap().unwrap();
    assert!(said.starts_with("kfk: this session was compacted (once by now).") && said.contains("`kfk handoff") && said.ends_with("Start nothing new in this session."), "{said}");
    assert!(compacted(&s, &o, o.ctx).unwrap().unwrap().contains("(2 times by now)"));
    assert_eq!(seat(&s, "o1").compactions, 2);
    // on record with the session, and in the fleet's history
    let on_record = s.session("sid-1").unwrap().unwrap();
    assert_eq!((on_record.compactions, on_record.idle_compactions), (2, 0));
    assert_eq!(s.events(None, &["compact"], 9).unwrap().last().unwrap().3, "o1: in the middle of a turn, at 467k");
    // where no session is replaced for what it has grown to, it is counted and nothing is said
    s.set_cfg("node_fresh", "0").unwrap();
    assert_eq!(compacted(&s, &o, o.ctx).unwrap(), None);
    assert_eq!(seat(&s, "o1").compactions, 3);
}

#[test]
fn a_turn_that_is_open_does_not_say_by_itself_that_a_compaction_came_from_a_full_context() {
    let s = Store::temp();
    node(&s, "o1");
    s.session_open("sid-1", "o1", "orch", 1, "opus", "high").unwrap();
    // A turn that was interrupted has no end that kfk is told of: the node counts as in a turn while it only waits.
    // Its session compacts at 650k, and was left alone at 230k: Claude Code compacted a conversation that waited.
    s.seat_in_turn("o1", true).unwrap();
    s.seat_ctx("o1", 230_000, 0, 0).unwrap();
    let o = seat(&s, "o1");
    assert!(!full(&s, &o, o.ctx));
    assert!(compacted(&s, &o, o.ctx).unwrap().unwrap().starts_with("kfk: this session was compacted while nothing ran in it"));
    assert_eq!((seat(&s, "o1").compactions, s.session("sid-1").unwrap().unwrap().idle_compactions), (0, 1));
    assert_eq!(s.events(None, &["compact"], 9).unwrap().last().unwrap().3, "o1: between turns, at 230k");
    // and the summary is asked for as one the session goes on from, by what the transcript says of its size
    let path = format!("{}/t.jsonl", s.kh);
    std::fs::write(&path, format!("{}\n", answer(1000, 0, 229_000, false))).unwrap();
    assert_eq!(hook(&s, "o1", "precompact", &format!(r#"{{"transcript_path":"{path}"}}"#)).unwrap().as_deref(), Some(SUMMARY_IDLE));
    assert!(hook(&s, "o1", "compact", &format!(r#"{{"transcript_path":"{path}"}}"#)).unwrap().unwrap().contains("while nothing ran in it"));
    // A context that was full had grown into the room that is kept below where the session compacts: 455k of 650k.
    assert!(!full(&s, &o, Some(454_999)) && full(&s, &o, Some(455_000)));
    std::fs::write(&path, format!("{}\n", answer(1000, 0, 460_000, false))).unwrap();
    assert_eq!(hook(&s, "o1", "precompact", &format!(r#"{{"transcript_path":"{path}"}}"#)).unwrap().as_deref(), Some(SUMMARY));
    assert!(hook(&s, "o1", "compact", &format!(r#"{{"transcript_path":"{path}"}}"#)).unwrap().unwrap().contains("compacted (once by now)"));
    // By where the node that runs compacts: one that was started to compact at 200k was full at 230k.
    s.seat_ctx("o1", 230_000, 0, 200_000).unwrap();
    assert!(full(&s, &seat(&s, "o1"), Some(230_000)));
    // Where a size is not known, the open turn decides; and no turn is open between turns, whatever the size.
    assert!(full(&s, &o, None) && full(&s, &o, Some(0)));
    s.set_cfg("orch_compact", "0").unwrap();
    assert!(full(&s, &o, Some(230_000)));
    s.seat_in_turn("o1", false).unwrap();
    assert!(!full(&s, &seat(&s, "o1"), Some(460_000)) && !full(&s, &seat(&s, "o1"), None));
}

#[test]
fn a_compaction_between_turns_leaves_the_session_to_go_on_from_its_summary() {
    let s = Store::temp();
    let o = node(&s, "o1");
    s.session_open("sid-1", "o1", "orch", 1, "opus", "high").unwrap();
    // Claude Code compacted a conversation that was left alone: the node is told where the rest is
    let said = compacted(&s, &o, o.ctx).unwrap().unwrap();
    assert!(said.starts_with("kfk: this session was compacted while nothing ran in it, and goes on from the summary.") && said.contains("`kfk task ls --owner o1 --open`"), "{said}");
    // it is not counted against the session: nothing is due, in the middle of a turn or at its end
    let o = seat(&s, "o1");
    assert_eq!(o.compactions, 0);
    assert_eq!(due(&o, Some(60_000), 120_000), None);
    assert_eq!(turn_end(&s, &o, Some(60_000), "", (0, 0), kfk_util::now()).unwrap(), Verdict::Go);
    // it is on record with the session, and in the fleet's history (its size was not known here)
    let on_record = s.session("sid-1").unwrap().unwrap();
    assert_eq!((on_record.compactions, on_record.idle_compactions), (0, 1));
    assert_eq!(s.events(None, &["compact"], 9).unwrap().last().unwrap().3, "o1: between turns");
    // what its summary is asked to keep to says that the session goes on; in a turn, that it ends
    assert_eq!(hook(&s, "o1", "precompact", "{}").unwrap().as_deref(), Some(SUMMARY_IDLE));
    assert!(SUMMARY_IDLE.starts_with("kfk: this session goes on from this summary") && SUMMARY_IDLE.contains("at most 800 words"), "{SUMMARY_IDLE}");
    s.seat_in_turn("o1", true).unwrap();
    assert_eq!(hook(&s, "o1", "precompact", "{}").unwrap().as_deref(), Some(SUMMARY));
    assert!(hook(&s, "o1", "compact", "{}").unwrap().unwrap().contains("compacted (once by now)"));
    // where no session is replaced for what it has grown to, nothing is said of one between turns either
    s.set_cfg("node_fresh", "0").unwrap();
    s.seat_in_turn("o1", false).unwrap();
    assert_eq!(compacted(&s, &seat(&s, "o1"), None).unwrap(), None);
    assert_eq!(s.session("sid-1").unwrap().unwrap().idle_compactions, 2);
}

#[test]
fn a_hook_of_a_node_is_answered_by_what_it_is_for() {
    let s = Store::temp();
    node(&s, "o1");
    let path = format!("{}/t.jsonl", s.kh);
    std::fs::write(&path, format!("{}\n", answer(1000, 0, 130_000, false))).unwrap();
    let stop = |more: &str| hook(&s, "o1", "stop", &format!(r#"{{"transcript_path":"{path}","last_assistant_message":"M-1 runs"{more}}}"#)).unwrap();
    // a seat kfk does not know, and a hook kfk does not ask for: nothing, and nothing changes
    assert_eq!(hook(&s, "o9", "stop", "{}").unwrap(), None);
    assert_eq!(hook(&s, "", "stop", "{}").unwrap(), None);
    assert_eq!(hook(&s, "o1", "session-end", "{}").unwrap(), None);
    assert_eq!(seat(&s, "o1").renew, stage::NONE);
    // the end of a turn of a session that has grown, by what its transcript says: Claude Code is told to go on, and why
    let out: Value = serde_json::from_str(&stop(r#","background_tasks":[{"id":"b1"}],"session_crons":[]"#).unwrap()).unwrap();
    assert_eq!(out["decision"], "block");
    assert!(out["reason"].as_str().unwrap().contains("(its context had reached 131k)") && out["reason"].as_str().unwrap().contains("1 background command:"), "{out}");
    assert_eq!((seat(&s, "o1").renew, seat(&s, "o1").said), (stage::ASKED, "M-1 runs".to_string()));
    // its turn ends again: nothing is said, and it is ready
    assert_eq!(stop(""), None);
    assert_eq!(seat(&s, "o1").renew, stage::READY);
    // a turn that begins before diwan came, with what the node is told
    assert_eq!(hook(&s, "o1", "prompt", r#"{"prompt":"which branch is M-1 on?"}"#).unwrap(), None);
    assert_eq!((seat(&s, "o1").renew, seat(&s, "o1").told), (stage::ASKED, "which branch is M-1 on?".to_string()));
    // (and one more, which names no prompt: the turn before it did not end, so the node is asked when this one does)
    assert_eq!(hook(&s, "o1", "prompt", "{}").unwrap(), None);
    assert_eq!((seat(&s, "o1").renew, seat(&s, "o1").told), (stage::DUE, "which branch is M-1 on?".to_string()));
    // a tool call that ends while a new session is due already: nothing more is said
    assert_eq!(hook(&s, "o1", "tool", &format!(r#"{{"transcript_path":"{path}"}}"#)).unwrap(), None);
    // a compaction, and what its summary is asked to keep to
    assert!(hook(&s, "o1", "compact", r#"{"source":"compact"}"#).unwrap().unwrap().contains("compacted (once by now)"));
    assert_eq!(hook(&s, "o1", "precompact", "{}").unwrap().as_deref(), Some(SUMMARY));
    // without a transcript to read, the size is the one the status line last gave; what is no JSON says nothing
    s.seat_started("o1", "sid-2", 2).unwrap();
    assert_eq!(hook(&s, "o1", "stop", "not json").unwrap(), None);
    s.seat_ctx("o1", 50_000, 0, 0).unwrap();
    s.seat_acted("o1").unwrap();
    s.seat_ctx("o1", 125_000, 0, 0).unwrap();
    assert!(hook(&s, "o1", "stop", r#"{"transcript_path":"/nonexistent/t.jsonl"}"#).unwrap().unwrap().contains("its context had reached 125k"));
    // a tool call that ends in a session that has grown: the node is told in the middle of its turn, by what its
    // transcript says; not for a tool call of an agent it started, and not twice
    starts(&s, "o1", "sid-3");
    let tool = |more: &str| hook(&s, "o1", "tool", &format!(r#"{{"transcript_path":"{path}","tool_name":"Bash"{more}}}"#)).unwrap();
    assert_eq!(tool(r#","agent_id":"a1","agent_type":"general-purpose""#), None);
    assert_eq!(seat(&s, "o1").renew, stage::NONE);
    let out: Value = serde_json::from_str(&tool("").unwrap()).unwrap();
    assert_eq!(out["decision"], "block");
    assert!(out["reason"].as_str().unwrap().starts_with("kfk: this session is replaced by a new one when this turn ends (its context had reached 131k)."), "{out}");
    assert_eq!(seat(&s, "o1").renew, stage::DUE);
    assert_eq!(tool(""), None);
    // where no session is replaced for what it has grown to, a summary is not asked to be short, and nothing is said
    // in the middle of a turn
    s.set_cfg("node_fresh", "0").unwrap();
    assert_eq!(hook(&s, "o1", "precompact", "{}").unwrap(), None);
    s.seat_started("o1", "sid-4", 4).unwrap();
    assert_eq!(tool(""), None);
}

#[test]
fn the_hooks_of_a_node_say_whether_it_is_in_the_middle_of_a_turn() {
    let s = Store::temp();
    node(&s, "o1");
    let turn = |s: &Store| seat(s, "o1").turn;
    assert_eq!(turn(&s), None);
    // a prompt opens a turn, and its end closes it
    hook(&s, "o1", "prompt", r#"{"prompt":"cos: M-1 is yours"}"#).unwrap();
    let since = turn(&s).unwrap();
    assert!(kfk_util::now() - since < 5.0);
    // (open since then, whatever ends in it)
    s.c.execute("update seats set turn=turn-30 where seat='o1'", []).unwrap();
    hook(&s, "o1", "tool", r#"{"tool_name":"Bash"}"#).unwrap();
    assert_eq!(turn(&s), Some(since - 30.0));
    assert_eq!(hook(&s, "o1", "stop", "{}").unwrap(), None);
    assert_eq!(turn(&s), None);
    assert_eq!(hook(&s, "o1", "stop", "{}").unwrap(), None); // (an end without a turn changes nothing)
    assert_eq!(turn(&s), None);
    // a turn that an error of the API ended is over too, and the node is asked nothing at its end
    hook(&s, "o1", "prompt", r#"{"prompt":"go on"}"#).unwrap();
    assert!(turn(&s).is_some());
    assert_eq!(hook(&s, "o1", "failed", r#"{"error":"overloaded"}"#).unwrap(), None);
    assert_eq!(turn(&s), None);
    // A tool call of an agent the node started opens none: the agent may work in the background, after the turn
    // that started it has ended, and the node is then in no turn.
    hook(&s, "o1", "tool", r#"{"tool_name":"Read","agent_id":"a1"}"#).unwrap();
    assert_eq!(turn(&s), None);
    // a turn that kfk heard no prompt of is open from the first tool call of the node's own that ends in it
    hook(&s, "o1", "tool", r#"{"tool_name":"Read"}"#).unwrap();
    assert!(turn(&s).is_some());
    hook(&s, "o1", "tool", r#"{"tool_name":"Read","agent_id":"a1"}"#).unwrap(); // (and stays open at one of an agent)
    assert!(turn(&s).is_some());
    hook(&s, "o1", "stop", "{}").unwrap();
    // a turn at whose end the node is asked for its hand-off goes on, and is over when it ends again
    s.c.execute("update seats set ctx=130000 where seat='o1'", []).unwrap();
    assert!(hook(&s, "o1", "stop", "{}").unwrap().unwrap().contains("kfk handoff"));
    assert!(turn(&s).is_some());
    assert_eq!(hook(&s, "o1", "stop", "{}").unwrap(), None);
    assert_eq!((turn(&s), seat(&s, "o1").renew), (None, stage::READY));
}

#[test]
fn a_node_in_the_middle_of_a_turn_is_told_once_of_a_fleet_that_is_being_taken_down() {
    let s = Store::temp();
    node(&s, "o1");
    let tool = |more: &str| hook(&s, "o1", "tool", &format!(r#"{{"tool_name":"Bash"{more}}}"#)).unwrap();
    assert_eq!(tool(""), None); // no hold: nothing to tell
    s.hold_fleet(kfk_store::How::IfIdle).unwrap();
    let hold = s.fleet_hold().unwrap().unwrap();
    // not at a tool call of an agent the node started: that is no step of the node's own turn
    assert_eq!(tool(r#","agent_id":"a1""#), None);
    assert_eq!(seat(&s, "o1").wound, None);
    // told to end its turn, in words that say what goes on and what does not
    let out: Value = serde_json::from_str(&tool("").unwrap()).unwrap();
    assert_eq!((out["decision"].as_str(), out["reason"].as_str()), (Some("block"), Some(WOUND)));
    assert!(WOUND.starts_with("kfk: the fleet is being taken down by its owner") && WOUND.contains("end the turn") && WOUND.contains("Your session is kept"), "{WOUND}");
    assert_eq!(seat(&s, "o1").wound, Some(hold.since));
    // once: not at the tool calls that follow
    assert_eq!(tool(""), None);
    // A session that has grown is told of that only after: the fleet comes first. Then its turn ends as any does.
    s.c.execute("update seats set ctx=130000, wound=null where seat='o1'", []).unwrap();
    assert_eq!(serde_json::from_str::<Value>(&tool("").unwrap()).unwrap()["reason"], WOUND);
    assert!(tool("").unwrap().contains("this session is replaced by a new one when this turn ends"));
    // a hold that is set anew is told anew
    s.lift_hold().unwrap();
    s.hold_fleet(kfk_store::How::IfIdle).unwrap();
    s.c.execute("update hold set since=since+60", []).unwrap();
    assert_eq!(serde_json::from_str::<Value>(&tool("").unwrap()).unwrap()["reason"], WOUND);
    assert_eq!(seat(&s, "o1").wound, Some(s.fleet_hold().unwrap().unwrap().since));
}

#[test]
fn a_node_that_takes_its_session_up_again_is_told_why_and_what_is_gone() {
    let said = resume_prompt("kfk up, after kfk down", "o3");
    assert!(said.starts_with("kfk: this node was restarted (kfk up, after kfk down); your session is kept.") && said.contains("scheduled wake-ups, are gone") && said.contains("`kfk exec <ticket>` joins the loop") && said.ends_with("Read `kfk status` and `kfk task ls --owner o3 --open`, then continue from the task states."), "{said}");
}

/// A session is given up for a new one only where nothing works in it: a node whose process is alive is at work, whatever
/// tmux shows of it. The number of a process that has ended can be another one's by now, which started at another time.
#[test]
fn a_session_is_not_given_up_while_the_process_of_its_node_is_alive() {
    let s = Store::temp();
    s.put_seat("o1", "orch", "opus", "high").unwrap();
    assert!(!may_renew(&seat(&s, "o1")), "it has none");
    s.seat_started("o1", "s-1", std::process::id() as i64).unwrap();
    assert!(!may_renew(&seat(&s, "o1")));
    s.c.execute("update seats set born=born-100", []).unwrap();
    assert!(may_renew(&seat(&s, "o1")), "another process has its number");
    let mut ended = std::process::Command::new("/bin/sleep").arg("60").spawn().unwrap();
    s.seat_started("o1", "s-1", ended.id() as i64).unwrap();
    assert!(!may_renew(&seat(&s, "o1")));
    ended.kill().and_then(|_| ended.wait()).unwrap();
    assert!(may_renew(&seat(&s, "o1")));
    s.seat_started("o1", "s-1", 1).unwrap();
    s.seat_exited("o1", 1).unwrap();
    assert!(may_renew(&seat(&s, "o1")), "it has signed off");
}
