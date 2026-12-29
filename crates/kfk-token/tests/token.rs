use kfk_token::*;


fn tok(n: usize) -> String {
    format!("{PREFIX}{}", "a".repeat(n - PREFIX.len()))
}

/// something of the shape of an API key (never written out: a scan for secrets would take it for one)
fn key(n: usize) -> String {
    format!("{KEY_PREFIX}{}", "k".repeat(n - KEY_PREFIX.len()))
}

#[test]
fn whole_token_on_one_line_takes_no_trailing_word() {
    let t = tok(LEN);
    assert_eq!(from_log(&format!("Your token:\n{t}\nStore it safely\n")).unwrap(), t);
    assert_eq!(from_log(&format!("\x1b[1m{t}\x1b[0m\x1b[2;1HStore")).unwrap(), t);
}

#[test]
fn wrapped_token_is_joined() {
    let t = tok(LEN);
    let log = format!("x {}\r\n   {}  \n next words here\n", &t[..79], &t[79..]);
    assert_eq!(from_log(&log).unwrap(), t);
}

#[test]
fn redraws_prefer_the_whole_one_and_none_is_none() {
    let t = tok(LEN);
    let log = format!("{}\n\nmore text follows\n{t}\n\n{}\n\nmore text\n", &t[..50], &t[..60]);
    assert_eq!(from_log(&log).unwrap(), t);
    assert_eq!(from_log(&format!("{} and words", &t[..40])).unwrap().len(), 40);
    assert!(from_log("no token here").is_none());
}

#[test]
fn shapes() {
    assert!(shape_ok(&tok(LEN)));
    assert!(!shape_ok(&tok(60)));
    assert!(!shape_ok("abc"));
    assert!(!shape_ok(&format!("{}\"", tok(LEN))));
    assert!(label_ok("a.b+c@x-y.com") && !label_ok("") && !label_ok("a b") && !label_ok("a\"b"));
}

#[test]
fn the_label_a_slot_holds_is_on_offer_when_it_is_signed_in_again() {
    assert_eq!(label_held(&["a@x"]), Some("a@x"));
    // the same account in several slots; a slot without an account says nothing
    assert_eq!(label_held(&["a@x", "a@x"]), Some("a@x"));
    assert_eq!(label_held(&["", "a@x", ""]), Some("a@x"));
    // nothing held, or nothing to go by
    assert_eq!(label_held(&[]), None);
    assert_eq!(label_held(&[""]), None);
    assert_eq!(label_held(&["a@x", "b@x"]), None);
    assert_eq!(label_held(&["a@x", "a@x", "b@x"]), None);
    // a label that could not be stored again is not offered
    assert_eq!(label_held(&["two words"]), None);
    assert_eq!(label_held(&["two words", "a@x"]), Some("a@x"));
}

#[test]
fn an_empty_answer_takes_the_label_on_offer() {
    assert_eq!(label_answer("", Some("a@x")), "a@x");
    assert_eq!(label_answer("b@x", Some("a@x")), "b@x");
    assert_eq!(label_answer("b@x", None), "b@x");
    // with nothing on offer an empty answer stays empty, which is no label
    assert_eq!(label_answer("", None), "");
    assert!(!label_ok(&label_answer("", None)));
}

#[test]
fn file_vault_round_trip() {
    let f = std::env::temp_dir().join(format!("kfk-vault-{}.json", uuid::Uuid::new_v4()));
    let v = FileVault(f.to_string_lossy().into_owned());
    assert_eq!(v.get(3), None);
    v.put(3, "t3", "a@b").unwrap();
    v.put(4, "t4", "a@b").unwrap();
    assert_eq!(v.get(3).as_deref(), Some("t3"));
    assert_eq!(v.get(-1), None);
    // the labels are in a file beside the tokens: another label is written there, and the tokens are not written
    let labels = || std::fs::read_to_string(format!("{}.labels", f.display())).unwrap();
    assert_eq!(labels(), "{\"3\":\"a@b\",\"4\":\"a@b\"}");
    let held = std::fs::read(&f).unwrap();
    assert!(v.relabel(3, "c@d").unwrap());
    assert_eq!((labels().as_str(), std::fs::read(&f).unwrap()), ("{\"3\":\"c@d\",\"4\":\"a@b\"}", held.clone()));
    // where no token is kept there is nothing to label
    assert!(!v.relabel(9, "c@d").unwrap() && !v.relabel(-1, "c@d").unwrap());
    assert_eq!((labels().as_str(), std::fs::read(&f).unwrap()), ("{\"3\":\"c@d\",\"4\":\"a@b\"}", held));
    // a label that cannot be written is an error, for another label and for a token that is put
    let aside = format!("{}.labels.aside", f.display());
    std::fs::rename(format!("{}.labels", f.display()), &aside).unwrap();
    std::fs::create_dir(format!("{}.labels", f.display())).unwrap();
    assert!(v.relabel(3, "e@f").unwrap_err().to_string().contains(".labels cannot be written: "));
    assert!(v.put(4, "t4", "e@f").unwrap_err().to_string().contains(".labels cannot be written: "));
    std::fs::remove_dir(format!("{}.labels", f.display())).unwrap();
    std::fs::rename(&aside, format!("{}.labels", f.display())).unwrap();
    v.del(3).unwrap();
    assert_eq!(labels(), "{\"4\":\"a@b\"}");
    assert_eq!(v.get(3), None);
    assert_eq!(v.get(4).as_deref(), Some("t4"));
    let _ = std::fs::remove_file(format!("{}.labels", f.display()));
    let _ = std::fs::remove_file(f);
}

#[test]
fn a_file_vault_that_cannot_be_read_is_not_one_without_tokens() {
    let f = std::env::temp_dir().join(format!("kfk-vault-{}.json", uuid::Uuid::new_v4()));
    let v = FileVault(f.to_string_lossy().into_owned());
    // no file: no token is kept, and that is an answer
    assert_eq!(v.read(3).unwrap(), None);
    v.put(3, "t3", "a@b").unwrap();
    assert_eq!((v.read(3).unwrap().as_deref(), v.read(4).unwrap(), v.read(-1).unwrap()), (Some("t3"), None, None));
    // a file that holds no map of tokens, and one that cannot be read at all, say nothing of any slot; the saved
    // login holds no token whatever the file says
    std::fs::write(&f, "not json").unwrap();
    assert!(v.read(3).unwrap_err().to_string().starts_with(&format!("{} cannot be read: ", f.display())));
    assert!(v.del(3).unwrap_err().to_string().starts_with(&format!("{} cannot be read: ", f.display())));
    assert_eq!(std::fs::read_to_string(&f).unwrap(), "not json");
    assert_eq!((v.get(3), v.read(-1).unwrap()), (None, None));
    std::fs::remove_file(&f).unwrap();
    std::fs::create_dir(&f).unwrap();
    assert!(v.read(3).unwrap_err().to_string().starts_with(&format!("{} cannot be read: ", f.display())));
    std::fs::remove_dir(&f).unwrap();
    let _ = std::fs::remove_file(format!("{}.labels", f.display()));
}

#[test]
fn a_token_that_a_file_vault_cannot_let_go_is_said_to_be_kept() {
    use std::os::unix::fs::PermissionsExt;
    let f = std::env::temp_dir().join(format!("kfk-vault-{}.json", uuid::Uuid::new_v4()));
    let v = FileVault(f.to_string_lossy().into_owned());
    // (where nothing is kept there is nothing to take away, and no file is made for it)
    v.del(3).unwrap();
    assert!(!f.exists());
    v.put(3, "t3", "a@b").unwrap();
    std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o400)).unwrap();
    assert!(v.del(3).unwrap_err().to_string().starts_with(&format!("{} cannot be written: ", f.display())));
    assert_eq!(v.get(3).as_deref(), Some("t3"));
    v.del(4).unwrap();
    std::fs::remove_file(format!("{}.labels", f.display())).unwrap();
    std::fs::remove_file(&f).unwrap();
}

#[test]
fn keychain_round_trip_under_a_test_service() {
    let k = Keychain("kfk-selftest");
    k.del(7).unwrap();
    assert_eq!(k.get(7), None);
    assert_eq!(k.get(-1), None);
    let t = tok(95);
    k.put(7, &t, "a@b").unwrap();
    assert_eq!(k.get(7).as_deref(), Some(t.as_str()));
    let t2 = tok(96);
    k.put(7, &t2, "a@b").unwrap(); // replaces
    assert_eq!(k.get(7).as_deref(), Some(t2.as_str()));
    k.del(7).unwrap();
    assert_eq!(k.get(7), None);
    // a write that cannot be read back is an error, not a silent loss
    assert!(k.put(-1, &t, "a@b").unwrap_err().to_string().contains("did not read back"));
    k.del(-1).unwrap();
}

/// is there an entry for the slot at all, whatever it holds
fn entry(service: &str, slot: i64) -> bool {
    std::process::Command::new("security").args(["find-generic-password", "-s", service, "-a", &format!("slot{slot}")]).output().unwrap().status.success()
}

#[test]
fn another_label_on_a_keychain_entry_leaves_its_token_as_it_is() {
    // The real Keychain, under the test service: this is what says that `security` writes a comment without
    // touching the token. Two slots of this run's own, so that two runs at once do not meet.
    let k = Keychain("kfk-selftest");
    let (a, b) = (1000 + (std::process::id() as i64 % 4000) * 2, 1001 + (std::process::id() as i64 % 4000) * 2);
    k.del(a).unwrap();
    k.del(b).unwrap();
    let t = tok(95);
    k.put(a, &t, "a.a@b").unwrap();
    assert_eq!(k.label(a).as_deref(), Some("a.a@b"));
    assert!(k.relabel(a, "a@b").unwrap());
    assert_eq!((k.label(a).as_deref(), k.get(a).as_deref()), (Some("a@b"), Some(t.as_str())));
    // the same label again is no error
    assert!(k.relabel(a, "a@b").unwrap());
    assert_eq!((k.label(a).as_deref(), k.get(a).as_deref()), (Some("a@b"), Some(t.as_str())));
    // where there is no entry there is nothing to label, and none is made; and no token, which the Keychain says
    // as such (not as a Keychain that cannot be asked)
    assert!(!k.relabel(b, "c@d").unwrap());
    assert!(!entry("kfk-selftest", b) && k.label(b).is_none() && k.get(b).is_none());
    assert_eq!((k.read(b).unwrap(), k.read(a).unwrap().as_deref()), (None, Some(t.as_str())));
    // a label that does not read back as it was written is an error (the Keychain says this one in numbers);
    // the token is still the one that was there
    assert!(k.relabel(a, "\u{e9}@b").unwrap_err().to_string().contains(&format!("the Keychain entry of slot {a} did not take the label")));
    assert_eq!(k.get(a).as_deref(), Some(t.as_str()));
    k.del(a).unwrap();
    assert!(!entry("kfk-selftest", a) && k.label(a).is_none());
}

#[test]
fn the_vault_is_the_keychain_unless_a_file_is_named() {
    let f = std::env::temp_dir().join(format!("kfk-vault-{}.json", uuid::Uuid::new_v4()));
    std::env::set_var("KFK_TOKEN_FILE", &f);
    let v = vault();
    v.put(1, "from-file", "a@b").unwrap();
    assert!(std::fs::read_to_string(&f).unwrap().contains("from-file"));
    std::env::set_var("KFK_TOKEN_FILE", "");
    assert_eq!(vault().get(-1), None);
    std::env::remove_var("KFK_TOKEN_FILE");
    assert_eq!(vault().get(-1), None);
    let _ = std::fs::remove_file(format!("{}.labels", f.display()));
    let _ = std::fs::remove_file(f);
}

/// A slot without a token says nothing of the store: a locked Keychain answers for an entry that is not there as ever,
/// and an API key is no token.
/// The first slot that says something decides, and no other is asked after it.
#[test]
fn whether_the_store_can_be_read_is_said_by_the_first_slot_that_says_something() {
    /// slot 1 holds a token, slot 2 cannot be asked, slot 4 holds an API key, every other nothing; and which were asked
    struct Said(std::cell::RefCell<Vec<i64>>);
    impl Vault for Said {
        fn read(&self, slot: i64) -> anyhow::Result<Option<String>> {
            self.0.borrow_mut().push(slot);
            anyhow::ensure!(slot != 2, "locked at slot {slot}");
            Ok([(1, "tok".to_string()), (4, key(108))].into_iter().find(|x| x.0 == slot).map(|x| x.1))
        }
        fn put(&self, _: i64, _: &str, _: &str) -> anyhow::Result<()> {
            unreachable!()
        }
        fn relabel(&self, _: i64, _: &str) -> anyhow::Result<bool> {
            unreachable!()
        }
        fn del(&self, _: i64) -> anyhow::Result<()> { Ok(()) }
    }
    for (slots, says, asked) in [(&[0, 2, 1][..], Some("locked at slot 2"), &[0, 2][..]), (&[0, 1, 2], None, &[0, 1]), (&[0, 3], None, &[0, 3]), (&[4, 2], Some("locked at slot 2"), &[4, 2]), (&[4], None, &[4]), (&[], None, &[])] {
        let v = Said(Default::default());
        assert_eq!(unread(&v, slots).map(|e| e.to_string()).as_deref(), says, "{slots:?}");
        assert_eq!(v.0.borrow().as_slice(), asked, "{slots:?}");
    }
}

#[test]
fn an_api_key_is_known_by_how_it_begins() {
    assert_eq!([kind_of(&key(108)), kind_of(&key(20)), kind_of(KEY_PREFIX)], [KEY; 3]);
    assert_eq!([kind_of(&tok(LEN)), kind_of("a word"), kind_of("")], [SUB; 3]);
    assert!(key_ok(&key(108)) && key_ok(&key(90)) && key_ok(&format!("{}_-Z9", key(90))));
    assert!(!key_ok(&key(89)) && !key_ok(&format!("{}\"", key(100))) && !key_ok(&format!("{} x", key(100))) && !key_ok(&tok(LEN)));
    assert!(!shape_ok(&key(108)));
}

/// What is handed to a session as its token is a `Token`, and none can be made of an API key. Printed, it does not
/// show its secret.
#[test]
fn no_api_key_can_be_handed_over_as_a_token() {
    assert!(Token::of(&key(108)).is_none() && Token::of(&key(20)).is_none());
    for secret in [tok(LEN), "tok0".to_string()] {
        let t = Token::of(&secret).unwrap();
        assert_eq!((t.secret(), t.clone().secret()), (secret.as_str(), secret.as_str()));
        assert_eq!(format!("{:?}", Some(t)), "Some(Token(..))");
    }
}

#[test]
fn an_entry_that_holds_an_api_key_holds_no_token() {
    let f = std::env::temp_dir().join(format!("kfk-vault-{}.json", uuid::Uuid::new_v4()));
    let v = FileVault(f.to_string_lossy().into_owned());
    v.put(1, "t1", "a@b").unwrap();
    v.put(2, &key(108), "a@b").unwrap();
    let of = |slot: i64| token_of(&v, slot).unwrap().map(|t| t.secret().to_string());
    assert_eq!([of(1), of(2), of(3), of(-1)], [Some("t1".to_string()), None, None, None]);
    assert_eq!([1, 2, 3, -1].map(|slot| holds_token(&v, slot)), [true, false, false, false]);
    // (the vault itself gives what is kept, whatever it is)
    assert_eq!((v.get(2), v.read(2).unwrap()), (Some(key(108)), Some(key(108))));
    std::fs::write(&f, "not json").unwrap();
    assert!(token_of(&v, 1).is_err() && !holds_token(&v, 1));
    std::fs::remove_file(format!("{}.labels", f.display())).unwrap();
    std::fs::remove_file(f).unwrap();
}
