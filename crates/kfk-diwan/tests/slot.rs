mod common;
use kfk_diwan::*;
use kfk_store::Store;
use kfk_token::{FileVault, Vault};
use kfk_usage::{Win, Wins, LOGIN};

fn full(u: f64) -> Wins {
    [("seven_day".to_string(), Win { util: Some(u), reset: None, status: None })].into_iter().collect()
}

#[test]
fn a_seat_gets_the_account_with_headroom_and_keeps_one_it_can_use() {
    let s = Store::temp();
    let v = FileVault(format!("{}/tok.json", s.kh));
    s.put_seat("cos", "cos", "fable", "high").unwrap();
    let seat = || s.seat("cos").unwrap().unwrap();
    // an empty pool: the saved login
    assert!(!usable(&s, &v, None));
    assert!(usable(&s, &v, Some(LOGIN)));
    assert_eq!(ensure_slot(&s, &v, &seat()).unwrap(), LOGIN);
    assert_eq!(ensure_slot(&s, &v, &seat()).unwrap(), LOGIN); // kept
    // a pool: the login is no longer usable, the emptiest account is
    for slot in [1, 2] {
        s.put_account(slot, "a@b", "").unwrap();
        v.put(slot, "tok", "a@b").unwrap();
    }
    s.record_windows(1, &full(90.0), "fable").unwrap();
    s.record_windows(2, &full(10.0), "fable").unwrap();
    assert!(!usable(&s, &v, Some(LOGIN)));
    assert_eq!(ensure_slot(&s, &v, &seat()).unwrap(), 2);
    assert!(usable(&s, &v, Some(2)));
    // its account is switched off or loses its token: it moves
    s.set_off(2, true).unwrap();
    assert!(!usable(&s, &v, Some(2)));
    assert_eq!(ensure_slot(&s, &v, &seat()).unwrap(), 1);
    v.del(1);
    assert!(!usable(&s, &v, Some(1)));
    // every account past the node limit: still better than no node
    s.set_off(2, false).unwrap();
    s.record_windows(2, &full(99.0), "fable").unwrap();
    assert_eq!(ensure_slot(&s, &v, &seat()).unwrap(), 1);
    s.set_off(1, true).unwrap();
    s.set_off(2, true).unwrap();
    assert_eq!(ensure_slot(&s, &v, &seat()).unwrap(), LOGIN); // nothing live in the pool
}

#[test]
fn moving_a_stopped_seat_only_records_the_new_account() {
    let a = common::asking();
    let (s, v) = (&a.s, &a.v);
    s.put_seat("o1", "orch", "opus", "high").unwrap();
    for slot in [1, 2] {
        s.put_account(slot, "a@b", "").unwrap();
        v.put(slot, "tok", "a@b").unwrap();
    }
    s.seat_slot("o1", 1).unwrap();
    // no slot named: kfk chooses another account, after asking them
    assert_eq!(move_seat(s, v, "o1", None, true, "test").unwrap(), "o1: slot 1 -> 2");
    assert!(!s.seat("o1").unwrap().unwrap().pinned);
    // a slot that is named pins the seat there
    assert_eq!(move_seat(s, v, "o1", Some(1), true, "test").unwrap(), "o1: slot 2 -> 1, pinned (kfk seat auto o1 lets kfk choose again)");
    assert!(s.seat("o1").unwrap().unwrap().pinned);
    assert_eq!(move_seat(s, v, "o1", Some(LOGIN), false, "test").unwrap(), "o1: slot 1 -> login, pinned (kfk seat auto o1 lets kfk choose again)");
    assert!(move_seat(s, v, "o1", Some(7), true, "test").unwrap_err().to_string().contains("slot 7 has no token"));
    assert!(move_seat(s, v, "o9", None, true, "test").unwrap_err().to_string().contains("no seat o9"));
    // the pin is taken off by a move to the best other account
    s.seat_slot("o1", 1).unwrap();
    assert_eq!(move_seat(s, v, "o1", None, true, "test").unwrap(), "o1: slot 1 -> 2, not pinned any more");
    assert!(!s.seat("o1").unwrap().unwrap().pinned);
    // no other account has room: the seat stays where it is, and that is an error
    v.put(1, "week-full", "a@b").unwrap();
    s.set_cfg("probe_fresh_s", "0").unwrap();
    assert_eq!(move_seat(s, v, "o1", None, true, "test").unwrap_err().to_string(), "no other account is known to have room for opus; o1 stays on slot 2 (kfk accounts)");
    // a swap event for each move: the two that kfk chose, and the two to a slot that was named
    assert_eq!(s.events(None, &["swap"], 10).unwrap().len(), 4);
}

#[test]
fn a_seat_that_is_given_another_account_as_it_starts_is_pinned_no_longer() {
    let s = Store::temp();
    let v = FileVault(format!("{}/tok.json", s.kh));
    for slot in [1, 2] {
        s.put_account(slot, "a@b", "").unwrap();
        v.put(slot, "tok", "a@b").unwrap();
    }
    s.put_seat("cos", "cos", "fable", "high").unwrap();
    s.seat_slot("cos", 2).unwrap();
    s.seat_pin("cos", true).unwrap();
    let seat = || s.seat("cos").unwrap().unwrap();
    // on its slot, which it can use: it stays, and stays pinned
    assert_eq!(ensure_slot(&s, &v, &seat()).unwrap(), 2);
    assert!(seat().pinned);
    // its slot is switched off: it is put on another, which its owner did not name
    s.set_off(2, true).unwrap();
    assert_eq!(ensure_slot(&s, &v, &seat()).unwrap(), 1);
    assert_eq!((seat().slot, seat().pinned), (Some(1), false));
}

#[test]
fn a_token_store_that_cannot_be_read_moves_no_seat_and_starts_no_node() {
    let s = Store::temp();
    let v = FileVault(format!("{}/tok.json", s.kh));
    for slot in [1, 2] {
        s.put_account(slot, "a@b", "").unwrap();
        v.put(slot, "tok", "a@b").unwrap();
    }
    s.record_windows(1, &full(5.0), "fable").unwrap();
    s.record_windows(2, &full(60.0), "fable").unwrap();
    s.put_seat("cos", "cos", "fable", "high").unwrap();
    s.seat_slot("cos", 2).unwrap();
    s.seat_pin("cos", true).unwrap();
    std::fs::write(&v.0, "not json").unwrap();
    // its slot is not taken for one without a token: the seat stays, pinned, and the node is not to be started
    let e = ensure_slot(&s, &v, &s.seat("cos").unwrap().unwrap()).unwrap_err().to_string();
    assert!(e.starts_with("the token store cannot be read (") && e.ends_with("); cos is not started"), "{e}");
    let cos = s.seat("cos").unwrap().unwrap();
    assert_eq!((cos.slot, cos.pinned), (Some(2), true));
    // a slot that is named is not taken either, and nothing is changed
    let e = move_seat(&s, &v, "cos", Some(1), false, "test").unwrap_err().to_string();
    assert!(e.starts_with("the token store cannot be read (") && e.ends_with("); nothing was changed"), "{e}");
    assert_eq!(s.seat("cos").unwrap().unwrap().slot, Some(2));
}

#[test]
fn a_slot_that_is_off_is_not_named_for_a_seat() {
    let a = common::asking();
    let (s, v) = (&a.s, &a.v);
    for slot in [1, 2] {
        a.account(slot, Some("room"));
    }
    a.seat("cos", "fable", Some(1), false);
    s.set_off(2, true).unwrap();
    // it would be put on another account as it starts, and pinned there, where its owner did not put it
    assert_eq!(move_seat(s, v, "cos", Some(2), true, "test").unwrap_err().to_string(), "slot 2 is off (kfk on 2 puts it back)");
    let cos = s.seat("cos").unwrap().unwrap();
    assert_eq!((cos.slot, cos.pinned), (Some(1), false));
}

#[test]
fn a_swap_that_finds_no_other_account_changes_nothing() {
    let a = common::asking();
    let (s, v) = (&a.s, &a.v);
    a.account(0, Some("room"));
    a.account(1, Some("fable-full"));
    a.seat("cos", "fable", Some(0), false);
    assert_eq!(move_seat(s, v, "cos", Some(0), false, "test").unwrap(), "cos: slot 0 -> 0, pinned (kfk seat auto cos lets kfk choose again)");
    // no other account has room for fable: the command fails, and the seat is where it was, still pinned
    assert_eq!(move_seat(s, v, "cos", None, true, "test").unwrap_err().to_string(), "no other account is known to have room for fable; cos stays on slot 0 (kfk accounts)");
    let cos = s.seat("cos").unwrap().unwrap();
    assert_eq!((cos.slot, cos.pinned), (Some(0), true));
}
