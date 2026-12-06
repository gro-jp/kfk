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
    s.seat_ctx("o1", 1234).unwrap();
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
    s.seat_starting("o1").unwrap();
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
