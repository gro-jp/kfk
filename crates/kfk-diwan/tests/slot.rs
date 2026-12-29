mod common;
use kfk_diwan::*;
use kfk_store::Store;
use kfk_token::{FileVault, Token, Vault};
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
    v.del(1).unwrap();
    assert!(!usable(&s, &v, Some(1)));
    // An account past the node limit is still better than no node, and than one without a token (slot 1, which has
    // more room): there the node would run on the saved login, on record as slot 1's.
    s.set_off(2, false).unwrap();
    s.record_windows(2, &full(99.0), "fable").unwrap();
    assert_eq!(ensure_slot(&s, &v, &seat()).unwrap(), 2);
    // no account that is on holds one: no node, and the seat stays where it is
    v.del(2).unwrap();
    assert_eq!(ensure_slot(&s, &v, &seat()).unwrap_err().to_string(), "no account that is on holds a token (kfk auth <slot>: 1, 2); cos is not started");
    assert_eq!(seat().slot, Some(2));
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
    // A slot that is named has to hold an account, and the account its token. A number that holds none is refused
    // before the token store is asked: also one under which something is kept (a token another data home put
    // there, the webhook of the notices), and a number below the pool. The seat stays as it was.
    let refused = |slot: i64| move_seat(s, v, "o1", Some(slot), true, "test").unwrap_err().to_string();
    v.put(9, "kept", "x@y").unwrap();
    assert_eq!((refused(7), refused(9), refused(-5)), ("slot 7 holds no account (kfk accounts)".to_string(), "slot 9 holds no account (kfk accounts)".to_string(), "slot -5 holds no account (kfk accounts)".to_string()));
    // (The token store is not asked about such a number: a vault that may not be read gives the same refusal.)
    assert_eq!(move_seat(s, &Unread, "o1", Some(9), true, "test").unwrap_err().to_string(), "slot 9 holds no account (kfk accounts)");
    s.put_account(3, "c@d", "").unwrap();
    assert_eq!(refused(3), "slot 3 has no token (kfk auth 3)");
    s.del_account(3).unwrap();
    assert_eq!((s.seat("o1").unwrap().unwrap().slot, s.seat("o1").unwrap().unwrap().pinned), (Some(LOGIN), true));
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
    // A seat that an earlier kfk pinned on a number that holds no account, where something else is kept (another
    // data home's token, the webhook of the notices): none of that is the seat's. Its node is started on an
    // account of the pool, with that account's token.
    v.put(9, "kept", "x@y").unwrap();
    s.seat_slot("cos", 9).unwrap();
    s.seat_pin("cos", true).unwrap();
    assert!(!usable(&s, &v, Some(9)));
    let (_, slot, tok) = slot_and_token(&s, &v, "cos", &|| panic!("no wait")).unwrap();
    assert_eq!((slot, tok.as_ref().map(Token::secret), seat().slot, seat().pinned), (1, Some("tok"), Some(1), false));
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

/// a token store that is never to be read
struct Unread;
impl Vault for Unread {
    fn read(&self, slot: i64) -> anyhow::Result<Option<String>> {
        assert!(slot < 0, "the token of slot {slot} was read");
        Ok(None)
    }
    fn put(&self, _: i64, _: &str, _: &str) -> anyhow::Result<()> {
        unreachable!()
    }
    fn relabel(&self, _: i64, _: &str) -> anyhow::Result<bool> {
        unreachable!()
    }
    fn del(&self, _: i64) -> anyhow::Result<()> { Ok(()) }
}

#[test]
fn with_every_account_off_a_token_store_that_cannot_be_read_stops_no_node() {
    let a = common::asking();
    let (s, v) = (&a.s, &a.v);
    for slot in [0, 1] {
        a.account(slot, Some("room"));
        s.set_off(slot, true).unwrap();
    }
    a.seat("cos", "fable", Some(0), false);
    std::fs::write(&v.0, "not json").unwrap();
    // the token of an account that is off is not read to place or start a node: it runs on the saved login, as
    // with every account off before
    assert_eq!(ensure_slot(s, &Unread, &s.seat("cos").unwrap().unwrap()).unwrap(), LOGIN);
    assert_eq!(slot_and_token(s, &Unread, "cos", &|| panic!("no wait")).unwrap().1, LOGIN);
    a.seat("cos", "fable", Some(0), false);
    let p = place(s, v, "cos", None).unwrap();
    assert_eq!((p.slot, p.barred, p.why.as_str()), (Some(LOGIN), None, "no account in the pool is on; cos goes to the saved login"));
    // one that is on is read, and stops it
    s.set_off(0, false).unwrap();
    a.seat("cos", "fable", Some(0), false);
    assert!(ensure_slot(s, v, &s.seat("cos").unwrap().unwrap()).unwrap_err().to_string().ends_with("); cos is not started"));
}

#[test]
fn a_node_without_a_token_waits_for_it_and_starts_then() {
    let s = Store::temp();
    let v = FileVault(format!("{}/tok.json", s.kh));
    s.put_account(1, "a@b", "").unwrap();
    v.put(1, "tok", "a@b").unwrap();
    s.put_seat("cos", "cos", "fable", "high").unwrap();
    s.seat_slot("cos", 1).unwrap();
    let good = std::fs::read_to_string(&v.0).unwrap();
    // The store cannot be read, or the account is signed in no more. It does not end (its window would go with it):
    // it waits, and goes on once there is a token.
    for bad in ["not json", "{}"] {
        std::fs::write(&v.0, bad).unwrap();
        let waited = std::cell::Cell::new(0);
        let pause = || {
            waited.set(waited.get() + 1);
            if waited.get() == 3 {
                std::fs::write(&v.0, &good).unwrap();
            }
        };
        let (seat, slot, tok) = slot_and_token(&s, &v, "cos", &pause).unwrap();
        assert_eq!((seat.seat.as_str(), slot, tok.as_ref().map(Token::secret), waited.get()), ("cos", 1, Some("tok"), 3), "{bad}");
    }
    // a token that can be read is not waited for; a seat that is not there is an error at once
    assert_eq!(slot_and_token(&s, &v, "cos", &|| panic!("no wait")).unwrap().1, 1);
    assert!(slot_and_token(&s, &v, "o9", &|| panic!("no wait")).unwrap_err().to_string().contains("no seat o9"));
}

/// The token of a slot can go between two looks at it (`kfk rm`, here or in another data home): the node does not start
/// without it, and looks for its account again.
#[test]
fn a_node_whose_token_is_taken_away_as_it_starts_does_not_start_without() {
    /// holds a token, but for the third time it is asked
    struct Goes(std::cell::Cell<u32>);
    impl Vault for Goes {
        fn read(&self, _: i64) -> anyhow::Result<Option<String>> {
            self.0.set(self.0.get() + 1);
            Ok((self.0.get() != 3).then(|| "tok".to_string()))
        }
        fn put(&self, _: i64, _: &str, _: &str) -> anyhow::Result<()> {
            unreachable!()
        }
        fn relabel(&self, _: i64, _: &str) -> anyhow::Result<bool> {
            unreachable!()
        }
        fn del(&self, _: i64) -> anyhow::Result<()> { Ok(()) }
    }
    let s = Store::temp();
    s.put_account(0, "a@b", "").unwrap();
    s.put_seat("cos", "cos", "fable", "high").unwrap();
    s.seat_slot("cos", 0).unwrap();
    let waited = std::cell::Cell::new(0);
    let (_, slot, tok) = slot_and_token(&s, &Goes(Default::default()), "cos", &|| waited.set(waited.get() + 1)).unwrap();
    assert_eq!((slot, tok.as_ref().map(Token::secret), waited.get()), (0, Some("tok"), 1));
}

/// macOS can refuse the entry of one account alone: a node on that one could not start, and one on another could.
#[test]
fn whether_a_node_could_start_is_asked_of_its_own_account_first() {
    /// 0 holds a token, 1 is refused, 2 holds none
    struct Some1;
    impl Vault for Some1 {
        fn read(&self, slot: i64) -> anyhow::Result<Option<String>> {
            match slot {
                1 => Err(anyhow::anyhow!("refused")),
                n => Ok((n == 0).then(|| "tok".to_string())),
            }
        }
        fn put(&self, _: i64, _: &str, _: &str) -> anyhow::Result<()> {
            unreachable!()
        }
        fn relabel(&self, _: i64, _: &str) -> anyhow::Result<bool> {
            unreachable!()
        }
        fn del(&self, _: i64) -> anyhow::Result<()> { Ok(()) }
    }
    let s = Store::temp();
    for slot in 0..3 {
        s.put_account(slot, "a@b", "").unwrap();
    }
    s.put_seat("cos", "cos", "fable", "high").unwrap();
    let on = |slot: i64| {
        s.seat_slot("cos", slot).unwrap();
        barred_for(&s, &Some1, &s.seat("cos").unwrap().unwrap()).unwrap().map(|b| b.to_string())
    };
    assert_eq!(on(0), None);
    assert_eq!(on(1).as_deref(), Some("the token store cannot be read (refused)"));
    assert_eq!(on(2), None); // (it moves to 0)
    s.set_off(0, true).unwrap();
    assert_eq!(on(2).as_deref(), Some("the token store cannot be read (refused)"));
    s.set_off(1, true).unwrap();
    assert_eq!(on(1).as_deref(), Some("no account that is on holds a token (kfk auth 2)"));
}

/// An API key where a token belongs is no token: a node is put on another account, and on none where there is no other.
#[test]
fn a_node_is_never_started_on_an_api_key() {
    let s = Store::temp();
    let v = FileVault(format!("{}/tok.json", s.kh));
    let key = format!("{}{}", kfk_token::KEY_PREFIX, "k".repeat(95));
    // (the slot with the key is the one that would be taken: of two accounts of which nothing is known, the first)
    for (slot, secret) in [(1, key.as_str()), (2, "tok")] {
        s.put_account(slot, "a@b", "").unwrap();
        v.put(slot, secret, "a@b").unwrap();
    }
    s.put_seat("cos", "cos", "fable", "high").unwrap();
    s.seat_slot("cos", 1).unwrap();
    let seat = || s.seat("cos").unwrap().unwrap();
    let (_, slot, tok) = slot_and_token(&s, &v, "cos", &|| panic!("no wait")).unwrap();
    assert_eq!((slot, tok.as_ref().map(Token::secret)), (2, Some("tok")));
    assert_eq!(move_seat(&s, &v, "cos", Some(1), true, "test").unwrap_err().to_string(), "slot 1 has no token (kfk auth 1)");
    s.seat_slot("cos", 1).unwrap();
    s.set_off(2, true).unwrap();
    assert_eq!(ensure_slot(&s, &v, &seat()).unwrap_err().to_string(), "no account that is on holds a token (kfk auth 1); cos is not started");
    assert_eq!(seat().slot, Some(1));
}

/// An account on an API key is none that a node could be on, whatever is kept for it. As the only one that is not off
/// by its owner's hand it bars nothing: a node starts on the saved login. Beside a subscription without a token all is
/// barred, and what is said names that one alone. No seat is put on it by name, and its entry is not looked at. All that
/// holds too where its owner said yes to paying for it: that is for agents.
#[test]
fn a_node_goes_to_no_account_on_an_api_key() {
    struct Others(FileVault);
    impl Vault for Others {
        fn read(&self, slot: i64) -> anyhow::Result<Option<String>> {
            assert_ne!(slot, 1, "the entry of the key was looked at");
            self.0.read(slot)
        }
        fn put(&self, slot: i64, tok: &str, label: &str) -> anyhow::Result<()> {
            self.0.put(slot, tok, label)
        }
        fn relabel(&self, _: i64, _: &str) -> anyhow::Result<bool> {
            unreachable!()
        }
        fn del(&self, _: i64) -> anyhow::Result<()> { Ok(()) }
    }
    for yes in [false, true] {
        let s = Store::temp();
        let v = Others(FileVault(format!("{}/tok.json", s.kh)));
        s.put_account(1, "the key", "").unwrap();
        s.c.execute("update accounts set kind='key' where slot=1", []).unwrap();
        assert!(!yes || s.pay(1, 20.0, "https://api.anthropic.com").unwrap());
        s.put_seat("cos", "cos", "fable", "high").unwrap();
        s.seat_slot("cos", 1).unwrap();
        let cos = || s.seat("cos").unwrap().unwrap();
        assert!(!usable(&s, &v, Some(1)) && barred(&v, &s.pool().unwrap()).is_none());
        assert_eq!(move_seat(&s, &v, "cos", Some(1), true, "test").unwrap_err().to_string(), "slot 1 holds an API key, and kfk runs no node on one");
        assert_eq!((ensure_slot(&s, &v, &cos()).unwrap(), cos().slot), (LOGIN, Some(LOGIN)));
        s.put_account(2, "a@b", "").unwrap();
        s.seat_slot("cos", 1).unwrap();
        assert_eq!(ensure_slot(&s, &v, &cos()).unwrap_err().to_string(), "no account that is on holds a token (kfk auth 2); cos is not started");
        v.put(2, "tok", "a@b").unwrap();
        assert_eq!(ensure_slot(&s, &v, &cos()).unwrap(), 2);
    }
}
