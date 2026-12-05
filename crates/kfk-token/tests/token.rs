use kfk_token::*;


fn tok(n: usize) -> String {
    format!("{PREFIX}{}", "a".repeat(n - PREFIX.len()))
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
    // the file holds no labels: another label leaves it as it is, and says whether a token is kept for the slot
    let held = std::fs::read(&f).unwrap();
    assert!(v.relabel(3, "c@d").unwrap() && !v.relabel(9, "c@d").unwrap());
    assert_eq!(std::fs::read(&f).unwrap(), held);
    v.del(3);
    assert_eq!(v.get(3), None);
    assert_eq!(v.get(4).as_deref(), Some("t4"));
    let _ = std::fs::remove_file(f);
}

#[test]
fn keychain_round_trip_under_a_test_service() {
    let k = Keychain("kfk-selftest");
    k.del(7);
    assert_eq!(k.get(7), None);
    assert_eq!(k.get(-1), None);
    let t = tok(95);
    k.put(7, &t, "a@b").unwrap();
    assert_eq!(k.get(7).as_deref(), Some(t.as_str()));
    let t2 = tok(96);
    k.put(7, &t2, "a@b").unwrap(); // replaces
    assert_eq!(k.get(7).as_deref(), Some(t2.as_str()));
    k.del(7);
    assert_eq!(k.get(7), None);
    // a write that cannot be read back is an error, not a silent loss
    assert!(k.put(-1, &t, "a@b").unwrap_err().to_string().contains("did not read back"));
    k.del(-1);
}

/// is there an entry for the slot at all, whatever it holds
fn entry(service: &str, slot: i64) -> bool {
    std::process::Command::new("security").args(["find-generic-password", "-s", service, "-a", &format!("slot{slot}")]).output().unwrap().status.success()
}

#[test]
fn another_label_on_a_keychain_entry_leaves_its_token_as_it_is() {
    let k = Keychain("kfk-selftest-label");
    k.del(7);
    k.del(8);
    let t = tok(95);
    k.put(7, &t, "a.a@b").unwrap();
    assert_eq!(k.label(7).as_deref(), Some("a.a@b"));
    assert!(k.relabel(7, "a@b").unwrap());
    assert_eq!((k.label(7).as_deref(), k.get(7).as_deref()), (Some("a@b"), Some(t.as_str())));
    // the same label again is no error
    assert!(k.relabel(7, "a@b").unwrap());
    assert_eq!((k.label(7).as_deref(), k.get(7).as_deref()), (Some("a@b"), Some(t.as_str())));
    // where no token is kept there is nothing to label, and no entry is made for it
    assert!(!k.relabel(8, "c@d").unwrap());
    assert!(!entry("kfk-selftest-label", 8) && k.label(8).is_none() && k.get(8).is_none());
    assert!(!k.relabel(-1, "c@d").unwrap());
    // a label that does not read back as it was written is an error (the Keychain says this one in numbers);
    // the token is still the one that was there
    assert!(k.relabel(7, "\u{e9}@b").unwrap_err().to_string().contains("did not read back with the label as written"));
    assert_eq!(k.get(7).as_deref(), Some(t.as_str()));
    k.del(7);
    assert!(!entry("kfk-selftest-label", 7) && k.label(7).is_none());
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
    let _ = std::fs::remove_file(f);
}
