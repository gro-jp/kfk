mod common;
use common::*;

#[test]
fn seats_lifecycle() {
    let s = temp();
    assert!(s.seat("cos").unwrap().is_none());
    assert_eq!(s.free_orch(2).unwrap().as_deref(), Some("o1"));
    s.put_seat("cos", "cos", "fable", "high").unwrap();
    s.put_seat("o1", "orch", "opus", "high").unwrap();
    s.seat_slot("o1", 4).unwrap();
    s.seat_started("o1", "sid-1", 4242).unwrap();
    assert_eq!(s.free_orch(2).unwrap().as_deref(), Some("o2"));
    s.put_seat("o2", "orch", "opus", "high").unwrap();
    s.seat_started("o2", "sid-2", 4243).unwrap();
    assert_eq!(s.free_orch(2).unwrap(), None);
    s.seat_ctx("o1", 1234, 0, 0).unwrap();
    s.seat_restarts("o1", &[1.0, 2.0]).unwrap();
    s.seat_idle("o1", Some(5.0)).unwrap();
    let o = s.seat("o1").unwrap().unwrap();
    assert_eq!((o.role.as_str(), o.slot, o.sid.as_deref(), o.pid, o.ctx, o.state.as_str(), o.idle_since), ("orch", Some(4), Some("sid-1"), Some(4242), Some(1234), "up", Some(5.0)));
    assert_eq!((o.model.as_str(), o.effort.as_str(), o.restarts.len()), ("opus", "high", 2));
    assert!(o.since.is_some());
    s.seat_exited("o1", 1).unwrap(); // another pid: untouched
    assert_eq!(s.seat("o1").unwrap().unwrap().pid, Some(4242));
    s.seat_exited("o1", 4242).unwrap();
    assert_eq!(s.seat("o1").unwrap().unwrap().pid, None);
    s.seat_starting("o1", None).unwrap();
    let o = s.seat("o1").unwrap().unwrap();
    assert_eq!((o.state.as_str(), o.pid), ("up", None));
    assert!(kfk_util::now() - o.since.unwrap() < 5.0);
    s.seat_state("o2", "up").unwrap();
    assert_eq!(s.seat("o2").unwrap().unwrap().pid, Some(4243));
    s.seat_state("o2", "stopped").unwrap();
    assert_eq!(s.seat("o2").unwrap().unwrap().pid, None);
    assert_eq!(s.free_orch(2).unwrap().as_deref(), Some("o2"));
    s.put_seat("o2", "orch", "fable", "max").unwrap(); // re-used with new parameters
    assert_eq!(s.seat("o2").unwrap().unwrap().model, "fable");
    assert_eq!(s.seats().unwrap().iter().map(|x| x.seat.clone()).collect::<Vec<_>>(), ["cos", "o1", "o2"]);
}

#[test]
fn a_seat_is_pinned_by_its_owner_and_unpinned_where_kfk_chooses_again() {
    let s = temp();
    s.put_account(4, "a@example.com", "").unwrap();
    s.put_account(5, "b@example.com", "").unwrap();
    for (name, slot) in [("cos", 4), ("o1", 4), ("o2", 5)] {
        s.put_seat(name, if name == "cos" { "cos" } else { "orch" }, "opus", "high").unwrap();
        s.seat_slot(name, slot).unwrap();
        assert!(!s.seat(name).unwrap().unwrap().pinned);
        assert!(s.seat_pin(name, true).unwrap());
    }
    let pinned = || s.seats().unwrap().iter().map(|x| (x.seat.clone(), x.slot, x.pinned)).collect::<Vec<_>>();
    let seat = |name: &str, slot: Option<i64>, pin: bool| (name.to_string(), slot, pin);
    assert_eq!(pinned(), [seat("cos", Some(4), true), seat("o1", Some(4), true), seat("o2", Some(5), true)]);
    assert!(!s.seat_pin("o9", true).unwrap()); // no such seat
    // the pin is the owner's word: another slot on record, a start, a stop and other parameters leave it
    s.seat_slot("o2", 4).unwrap();
    s.seat_started("o2", "sid-2", 4243).unwrap();
    s.seat_state("o2", "stopped").unwrap();
    s.put_seat("o2", "orch", "fable", "max").unwrap();
    assert_eq!(pinned()[2], seat("o2", Some(4), true));
    s.seat_slot("o2", 5).unwrap();
    // taken off by name
    assert!(s.seat_pin("cos", false).unwrap());
    assert_eq!(pinned()[0], seat("cos", Some(4), false));
    assert!(s.seat_pin("cos", true).unwrap());
    // a seat that starts anew has no session, no account and no pin
    s.seat_fresh("o2").unwrap();
    let o2 = s.seat("o2").unwrap().unwrap();
    assert_eq!((o2.slot, o2.sid, o2.pinned, o2.model.as_str()), (None, None, false, "fable"));
    assert!(s.seat_pin("o2", true).unwrap());
    // an account that is removed: the seats that were on it have to go elsewhere, and are pinned no longer; the
    // others are not touched. An account that is not there removes nothing, and unpins nothing.
    s.seat_slot("o2", 5).unwrap();
    assert!(s.del_account(4).unwrap());
    assert_eq!(pinned(), [seat("cos", Some(4), false), seat("o1", Some(4), false), seat("o2", Some(5), true)]);
    s.seat_slot("cos", 9).unwrap();
    assert!(s.seat_pin("cos", true).unwrap());
    assert!(!s.del_account(9).unwrap() && !s.del_account(4).unwrap());
    assert_eq!(pinned()[0], seat("cos", Some(9), true));
}

#[test]
fn a_seat_that_found_no_place_at_its_limit_is_stuck_until_its_node_starts_or_moves() {
    let s = temp();
    s.put_seat("cos", "cos", "fable", "high").unwrap();
    s.seat_slot("cos", 4).unwrap();
    let stuck = || s.seat("cos").unwrap().unwrap().stuck;
    assert_eq!(stuck(), None);
    s.seat_stuck("cos", Some(100.0)).unwrap();
    assert_eq!(stuck(), Some(100.0));
    // a note, a pin, a restart on record and a stop leave it
    s.seat_note("cos", "its account hit a usage limit").unwrap();
    s.seat_pin("cos", true).unwrap();
    s.seat_restarts("cos", &[1.0]).unwrap();
    s.seat_state("cos", "stopped").unwrap();
    assert_eq!(stuck(), Some(100.0));
    // its node starts, or it is put on a slot (the same one too): it is not
    s.seat_started("cos", "sid-1", 4242).unwrap();
    assert_eq!(stuck(), None);
    s.seat_stuck("cos", Some(200.0)).unwrap();
    s.seat_slot("cos", 4).unwrap();
    assert_eq!(stuck(), None);
    s.seat_stuck("cos", Some(300.0)).unwrap();
    s.seat_stuck("cos", None).unwrap();
    assert_eq!(stuck(), None);
}

#[test]
fn the_first_size_seen_of_a_session_is_kept_and_so_is_what_its_model_takes() {
    let s = temp();
    s.put_seat("o1", "orch", "opus", "high").unwrap();
    s.session_open("A", "o1", "orch", 1, "opus", "high").unwrap();
    s.seat_started("o1", "A", 1).unwrap();
    let had = |s: &Store| s.seat("o1").unwrap().map(|o| (o.ctx, o.ctx0, o.window)).unwrap();
    assert_eq!(had(&s), (None, None, None));
    // a status line that names no size yet says nothing of what the session started with
    s.seat_ctx("o1", 0, 0, 0).unwrap();
    assert_eq!(had(&s), (Some(0), None, None));
    s.seat_ctx("o1", 51_000, 1_000_000, 0).unwrap();
    s.seat_ctx("o1", 90_000, 0, 0).unwrap(); // (one that does not say what the model takes leaves that as it was)
    assert_eq!(had(&s), (Some(90_000), Some(51_000), Some(1_000_000)));
    assert_eq!(s.session("A").unwrap().unwrap().ctx0, Some(51_000));
    // the node is started again on the same session: it started with what it started with
    s.seat_started("o1", "A", 2).unwrap();
    assert_eq!(had(&s), (None, Some(51_000), Some(1_000_000)));
    // on another session: that one is measured from its own start. One that kfk first sees long after it
    // started (it ran before kfk kept this) did not start with what it holds now: the seat keeps the first size
    // seen, to measure what it grows by, and the session keeps none.
    s.session_open("B", "o1", "orch", 1, "opus", "high").unwrap();
    s.c.execute("update sessions set started=started-?1 where sid='B'", [SEEN_START_S + 5.0]).unwrap();
    s.seat_started("o1", "B", 3).unwrap();
    assert_eq!(had(&s), (None, None, Some(1_000_000)));
    s.seat_ctx("o1", 230_000, 200_000, 0).unwrap();
    assert_eq!(had(&s), (Some(230_000), Some(230_000), Some(200_000)));
    assert_eq!(s.session("B").unwrap().unwrap().ctx0, None);
    // a session that is given up leaves nothing to measure the next one from
    s.seat_renewed("o1", "its context had reached 230k").unwrap();
    assert_eq!(had(&s), (None, None, Some(200_000)));
}

#[test]
fn the_first_step_a_node_takes_on_its_work_in_a_session_is_put_on_record() {
    let s = temp();
    s.put_seat("o1", "orch", "opus", "high").unwrap();
    s.seat_acted("o1").unwrap(); // (a seat without a session: nothing to record it with)
    s.session_open("A", "o1", "orch", 1, "opus", "high").unwrap();
    s.seat_started("o1", "A", 1).unwrap();
    let a = s.session("A").unwrap().unwrap();
    assert_eq!((a.ctx0, a.acted, a.acted_ctx, a.compactions, a.idle_compactions), (None, None, None, 0, 0));
    s.seat_ctx("o1", 50_000, 0, 0).unwrap();
    s.seat_ctx("o1", 88_000, 0, 0).unwrap();
    s.seat_acted("o1").unwrap();
    let a = s.session("A").unwrap().unwrap();
    assert_eq!((a.ctx0, a.acted_ctx), (Some(50_000), Some(88_000)));
    assert!(kfk_util::now() - a.acted.unwrap() < 5.0);
    // the first one only: what it does after that is its work
    s.seat_ctx("o1", 120_000, 0, 0).unwrap();
    s.c.execute("update sessions set acted=acted-60 where sid='A'", []).unwrap();
    s.seat_acted("o1").unwrap();
    let again = s.session("A").unwrap().unwrap();
    assert_eq!((again.acted, again.acted_ctx), (a.acted.map(|t| t - 60.0), Some(88_000)));
    // The seat has it too, for as long as it has that session: what the session has grown by is measured from
    // there. A session that is taken up again keeps it; a new one, and a seat whose session was given up, has none.
    let had = |s: &Store| s.seat("o1").unwrap().unwrap().acted_ctx;
    assert_eq!(had(&s), Some(88_000));
    s.seat_started("o1", "A", 2).unwrap();
    assert_eq!(had(&s), Some(88_000));
    s.seat_started("o1", "B", 3).unwrap();
    assert_eq!(had(&s), None);
    // (a step before the node has said how large its context is counts from nothing)
    s.seat_acted("o1").unwrap();
    assert_eq!(had(&s), Some(0));
    s.seat_renewed("o1", "x").unwrap();
    assert_eq!(had(&s), None);
    s.seat_acted("o1").unwrap(); // (no session: nothing to measure from)
    assert_eq!(had(&s), None);
}

#[test]
fn a_session_compacts_where_kfk_asks_for_it_or_where_its_model_ends_if_that_is_sooner() {
    let s = temp();
    s.put_seat("o1", "orch", "opus", "high").unwrap();
    let at = |s: &Store, set: i64| s.seat("o1").unwrap().unwrap().compacts_at(set);
    // nothing is known of the model yet: the setting, or nothing
    assert_eq!((at(&s, 500_000), at(&s, 0)), (500_000, 0));
    s.seat_ctx("o1", 50_000, 1_000_000, 0).unwrap();
    assert_eq!((at(&s, 500_000), at(&s, 0)), (500_000, 1_000_000));
    // a model that takes less than kfk asks for compacts where it ends
    s.seat_ctx("o1", 50_000, 200_000, 0).unwrap();
    assert_eq!((at(&s, 500_000), at(&s, 150_000), at(&s, 0)), (200_000, 150_000, 200_000));
    // A node says what its Claude Code was started to compact at: that is where the node that runs compacts,
    // whatever the setting is by now. A node that is started now is started with the setting.
    s.seat_ctx("o1", 50_000, 1_000_000, 200_000).unwrap();
    let o = s.seat("o1").unwrap().unwrap();
    assert_eq!((o.cap, o.compacts_at(500_000), o.compacts_at(0), o.would_compact_at(500_000), o.would_compact_at(0)), (Some(200_000), 200_000, 200_000, 500_000, 1_000_000));
    // (a status line that does not say it leaves what was said)
    s.seat_ctx("o1", 60_000, 0, 0).unwrap();
    assert_eq!(s.seat("o1").unwrap().unwrap().cap, Some(200_000));
    // the node that starts says its own
    s.seat_started("o1", "A", 1).unwrap();
    let o = s.seat("o1").unwrap().unwrap();
    assert_eq!((o.cap, o.window, o.compacts_at(500_000)), (None, Some(1_000_000), 500_000));
}

#[test]
fn what_a_model_takes_on_an_account_is_kept_as_a_node_that_ran_there_said_it() {
    let s = temp();
    assert_eq!(s.window_of("opus", 3).unwrap(), None);
    s.window_seen("opus", 3, 1_000_000).unwrap();
    s.window_seen("opus", 4, 200_000).unwrap();
    s.window_seen("haiku", 3, 200_000).unwrap();
    s.window_seen("fable", 3, 0).unwrap(); // (a status line that did not say it)
    assert_eq!((s.window_of("opus", 3).unwrap(), s.window_of("opus", 4).unwrap(), s.window_of("haiku", 3).unwrap(), s.window_of("fable", 3).unwrap()), (Some(1_000_000), Some(200_000), Some(200_000), None));
    // said again, the same and then another: the last one stands
    s.window_seen("opus", 3, 1_000_000).unwrap();
    s.window_seen("opus", 4, 1_000_000).unwrap();
    assert_eq!((s.window_of("opus", 3).unwrap(), s.window_of("opus", 4).unwrap()), (Some(1_000_000), Some(1_000_000)));
    // It is kept under the name it was said for, and not for the family: two models of one family can take
    // different sizes, and one would be taken for the other.
    s.window_seen("claude-opus-5-5", 4, 200_000).unwrap();
    assert_eq!((s.window_of("opus", 4).unwrap(), s.window_of("claude-opus-5-5", 4).unwrap(), s.window_of("claude-opus-5-6", 4).unwrap()), (Some(1_000_000), Some(200_000), None));
    // A new sign-in for a slot is another account: nothing is known of what a model takes on it, and what a node
    // that is placed there said of the account before is not said of this one. A node elsewhere keeps what it said.
    for (name, slot) in [("o1", 3), ("o2", 4)] {
        s.put_seat(name, "orch", "opus", "high").unwrap();
        s.seat_slot(name, slot).unwrap();
        s.seat_ctx(name, 300_000, 1_000_000, 0).unwrap();
    }
    s.put_account(3, "another", "").unwrap();
    assert_eq!((s.window_of("opus", 3).unwrap(), s.window_of("haiku", 3).unwrap(), s.window_of("opus", 4).unwrap()), (None, None, Some(1_000_000)));
    assert_eq!((s.seat("o1").unwrap().unwrap().window, s.seat("o2").unwrap().unwrap().window), (None, Some(1_000_000)));
}

/// The limit is kept by name: kfk looks at o1 up to the number and no further. An orchestrator that is up under a
/// higher name, from before the number was lowered, is not stopped and does not keep another from starting.
#[test]
fn a_lowered_limit_leaves_out_an_orchestrator_that_is_up_under_a_higher_name() {
    let s = temp();
    for (name, pid) in [("o1", 4301), ("o2", 4302), ("o3", 4303)] {
        s.put_seat(name, "orch", "opus", "high").unwrap();
        s.seat_started(name, &format!("sid-{name}"), pid).unwrap();
    }
    assert_eq!((s.free_orch(3).unwrap(), s.free_orch(2).unwrap()), (None, None));
    // o1 stops: lowered to 2, or to 1, its name is free, though o2 and o3 are up
    s.seat_state("o1", "stopped").unwrap();
    assert_eq!((s.free_orch(2).unwrap().as_deref(), s.free_orch(1).unwrap().as_deref()), (Some("o1"), Some("o1")));
    assert_eq!(s.seats().unwrap().iter().filter(|x| x.role == "orch" && x.state == "up").count(), 2);
}

/// A node can have its process on record before the one who asked tmux for its window has said that it starts.
#[test]
fn a_node_that_is_up_already_is_not_marked_as_one_that_starts() {
    let s = Store::temp();
    s.put_seat("o1", "orch", "fable", "high").unwrap();
    let pid = || s.seat("o1").unwrap().unwrap().pid;
    s.seat_started("o1", "s-1", 11).unwrap();
    s.seat_starting("o1", Some(11)).unwrap();
    assert_eq!(pid(), None, "the process it had is gone with the window");
    s.seat_started("o1", "s-1", 12).unwrap();
    s.seat_starting("o1", Some(11)).unwrap();
    assert_eq!(pid(), Some(12), "it was quicker");
    s.c.execute("update seats set since=1", []).unwrap();
    s.seat_starting("o1", None).unwrap();
    assert!(pid() == Some(12) && s.seat("o1").unwrap().unwrap().since.unwrap() > 1.0, "nothing says that it has ended, and its window may start again at any moment");
    // (the process before it may have signed off by then: the time to come up counts from now all the same)
    s.seat_exited("o1", 12).unwrap();
    s.c.execute("update seats set since=1", []).unwrap();
    s.seat_starting("o1", Some(12)).unwrap();
    assert!(s.seat("o1").unwrap().unwrap().since.unwrap() > 1.0);
}

/// The process of a node is known by when it started, too: after a restart of the machine its id can be another
/// program's, and a node must not be taken for one that is at work because of that.
#[test]
fn a_node_is_at_work_while_the_very_process_it_was_started_as_is_alive() {
    let s = Store::temp();
    s.put_seat("o1", "orch", "fable", "high").unwrap();
    let at_work = || s.seat("o1").unwrap().unwrap().at_work();
    assert!(!at_work(), "it was never started");
    let me = std::process::id() as i64;
    s.seat_started("o1", "s-1", me).unwrap();
    assert!(at_work() && s.seat("o1").unwrap().unwrap().born == kfk_util::started(me));
    s.c.execute("update seats set born=born-1", []).unwrap();
    assert!(!at_work(), "another process has its id now");
    s.c.execute("update seats set born=null", []).unwrap();
    assert!(!at_work(), "a kfk before put no start on record, and an id alone does not say it");
    // (diwan puts it there once it has seen the node up; a start that is on record stays, whatever the id is now)
    let seen = |born: &str| {
        s.c.execute(&format!("update seats set born={born}"), []).unwrap();
        s.seat_born(&s.seat("o1").unwrap().unwrap()).unwrap();
        s.seat("o1").unwrap().unwrap().born
    };
    assert!(seen("null") == kfk_util::started(me) && at_work());
    assert!(seen("5") == Some(5) && !at_work());
    s.seat_started("o1", "s-1", me).unwrap();
    s.seat_exited("o1", me).unwrap();
    assert!(seen("null").is_none() && !at_work());
}
