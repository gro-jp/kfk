use kfk_token::*;
use std::cell::Cell;

/// Something of the shape of an API key, whose characters are not all the same. (None is written out in a test: a scan
/// for secrets would take it for one.)
fn key() -> String {
    format!("{KEY_PREFIX}{}{}", "k".repeat(75), "0123456789abcdefghij")
}

fn token() -> String {
    format!("{PREFIX}{}", "t".repeat(LEN - PREFIX.len()))
}

/// what a slot keeps, and whether it was asked
struct Kept(Option<String>, bool, Cell<bool>);
impl Vault for Kept {
    fn read(&self, _: i64) -> anyhow::Result<Option<String>> {
        self.2.set(true);
        anyhow::ensure!(self.1, "a word of the store's own");
        Ok(self.0.clone())
    }
    fn put(&self, _: i64, _: &str, _: &str) -> anyhow::Result<()> {
        unreachable!()
    }
    fn relabel(&self, _: i64, _: &str) -> anyhow::Result<bool> {
        unreachable!()
    }
    fn del(&self, _: i64) -> anyhow::Result<()> {
        Ok(())
    }
}

#[test]
fn a_key_is_whole_and_is_neither_printed_nor_left_in_a_text() {
    let k = Key::of(&key()).unwrap();
    assert_eq!((k.secret(), k.clone().secret(), format!("{:?}", Some(&k))), (key().as_str(), key().as_str(), "Some(Key(..))".to_string()));
    assert!([&key()[..60], &token(), "", &format!("{} ", key())].iter().all(|x| Key::of(x).is_none()));
    let tail = &key()[key().len() - 20..];
    let text = format!("it was {}, which ends in {tail}; and {}", key(), key());
    assert_eq!(k.out_of(&text), "it was (the key), which ends in (the key); and (the key)");
    assert_eq!(k.out_of("nothing of it"), "nothing of it");
}

#[test]
fn a_word_with_a_key_or_a_token_in_it_is_no_label_and_is_not_repeated() {
    for word in [key(), token(), format!("me@{}", key())] {
        assert!(holds_secret(&word) && !label_ok(&word) && label_held(&[&word]).is_none());
        assert_eq!(no_label(&word), "that is a key or a token, and no label");
    }
    for word in ["sk-smith@example.com", "api-key", "you@example.com"] {
        assert!(!holds_secret(word) && label_ok(word), "{word}");
    }
    assert_eq!(no_label("two words"), "the label \"two words\" is not an email-shaped word");
}

/// A slot that is named keeps its kind. Nobody is told to remove an account to make room for a key.
#[test]
fn a_slot_takes_what_is_of_its_kind_and_no_key_goes_over_what_another_may_use() {
    let says = |kind, row, kept| takes(kind, 3, row, kept).unwrap_err();
    assert_eq!(says(KEY, Some(SUB), None), "slot 3 holds an account that was signed in, and a slot does not change its kind: name another slot, or none for the next free one (kfk auth --api-key)");
    assert_eq!(says(SUB, Some(KEY), Some(KEY)), "slot 3 holds an API key, and a slot does not change its kind: name another slot, or none for the next free one (kfk auth)");
    assert_eq!(says(KEY, None, Some(SUB)), "a token is kept for slot 3 that no account here uses, and kfk does not write over it: name another slot, or none for the next free one (kfk auth --api-key)");
    assert_eq!(says(SUB, None, Some(KEY)), "an API key is kept for slot 3 that no account here uses, and kfk does not write over it: name another slot, or none for the next free one (kfk auth)");
    assert!(takes(KEY, 3, None, Some(KEY)).is_err());
    // its own kind, whatever is kept for the account; a slot that is empty; and a token over one that is kept
    for (kind, row, kept) in [(KEY, Some(KEY), Some(KEY)), (KEY, Some(KEY), None), (KEY, None, None), (SUB, Some(SUB), Some(SUB)), (SUB, Some(SUB), Some(KEY)), (SUB, None, None), (SUB, None, Some(SUB))] {
        assert_eq!(takes(kind, 3, row, kept), Ok(()), "{kind} {row:?} {kept:?}");
    }
    assert_eq!([enter(KEY, 3), enter(SUB, 3)], ["kfk auth --api-key 3", "kfk auth 3"]);
}

#[test]
fn what_is_no_api_key_is_told_apart_and_not_repeated() {
    let admin = format!("sk-ant-{}{}", "admin01-", "a".repeat(95));
    for (given, says) in [
        (String::new(), "no key was given".to_string()),
        (token(), "that is the token of a subscription (kfk auth --paste takes one)".into()),
        (key()[..57].to_string(), "that is not a whole API key (57 characters)".into()),
        (admin, format!("that is no API key that a session can run on (one begins with {KEY_PREFIX})")),
    ] {
        assert!(Key::of(&given).is_none());
        assert_eq!(not_a_key(&given), says);
    }
}

#[test]
fn an_address_is_told_by_its_host_alone() {
    for (url, host) in [("https://api.example.com", "api.example.com"), ("http://me:secret@gate.example.com:8080/v1?x=y@z", "gate.example.com:8080"), ("gate.example.com/v1", "gate.example.com"), ("https://a@b@c#d", "c"), ("", "")] {
        assert_eq!(host_of(url), host, "{url}");
    }
}

/// Claude Code is given the key; a command of its session and a terminal are not, and the store is not even asked.
/// What is said is a fixed line: it ends up in files.
#[test]
fn the_key_of_a_slot_goes_to_claude_code_and_to_nothing_else() {
    let asked = |kept: Option<String>, can_be_read, session, terminal| {
        let v = Kept(kept, can_be_read, Cell::new(false));
        (key_for_helper(&v, 3, session, terminal), v.2.get())
    };
    assert_eq!(asked(Some(key()), true, false, false), (Ok(key()), true));
    assert_eq!(asked(Some(key()), true, true, false), (Err("an API key is given to Claude Code, not to a command that its session runs"), false));
    assert_eq!(asked(Some(key()), true, false, true), (Err("an API key is given to Claude Code, and is not shown at a terminal"), false));
    for kept in [None, Some(token()), Some(key()[..57].to_string()), Some("https://hooks.example.com/x".into())] {
        assert_eq!(asked(kept, true, false, false), (Err("the slot holds no API key"), true));
    }
    assert_eq!(asked(None, false, false, false), (Err("the token store cannot be read"), true));
}

/// The command in the settings is what /bin/sh makes of it, also where the path of kfk has a space and an apostrophe.
#[test]
fn the_settings_name_a_command_that_a_shell_runs_as_it_is_meant() {
    let dir = std::env::temp_dir().join(format!("kfk's key {}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let kfk = dir.join("kfk");
    std::fs::write(&kfk, "#!/bin/sh\nprintf '<%s>' \"$@\"\n").unwrap();
    std::fs::set_permissions(&kfk, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    for (asked, runs) in [(None, "<_key><7>"), (Some("it's asked"), "<_key><7><it's asked>")] {
        let set: serde_json::Value = serde_json::from_str(&key_settings(&kfk.to_string_lossy(), 7, asked, None)).unwrap();
        assert_eq!(set.as_object().unwrap().len(), 1);
        let out = std::process::Command::new("/bin/sh").args(["-c", set["apiKeyHelper"].as_str().unwrap()]).output().unwrap();
        assert_eq!(String::from_utf8_lossy(&out.stdout), runs);
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// For a session in a repository the settings name the address as well, and leave no place for another credential.
#[test]
fn the_settings_of_a_session_pin_the_address_and_every_other_credential() {
    let set: serde_json::Value = serde_json::from_str(&key_settings("/kfk", 7, None, Some("https://api.anthropic.com"))).unwrap();
    assert_eq!(set, serde_json::json!({
        "apiKeyHelper": "'/kfk' _key 7",
        "env": { "ANTHROPIC_BASE_URL": "https://api.anthropic.com", "ANTHROPIC_API_KEY": "", "ANTHROPIC_AUTH_TOKEN": "", "ANTHROPIC_CUSTOM_HEADERS": "" },
    }));
}

/// A host is shown only where it is sure to be one: a password with a slash, a question mark or a hash in it would be cut in
/// the middle, and what is no address is shown to nobody.
#[test]
fn a_host_is_shown_only_where_it_cannot_be_a_part_of_a_secret() {
    for (url, host) in [("https://me:hid@gate.example.com:8080/v1", Some("gate.example.com:8080")), ("http://localhost:4000", Some("localhost:4000")), ("https://gate.example.com/?token=x", Some("gate.example.com"))] {
        assert_eq!(host_to_show(url), host, "{url}");
    }
    for url in ["https://me:hid/den@gate.example.com", "https://me:hid?den@gate.example.com", "https://me:hid#den@gate.example.com", "https://gate.example.com/?token=a@b", "a secret in the wrong variable", "gate.example.com", "https://", "ftp://x"] {
        assert_eq!(host_to_show(url), None, "{url}");
    }
}

/// Any API key is found by its shape in what a program printed: next to words in any script, one right after another, at
/// the very end, and beside a byte that is no text. Words about keys are left.
#[test]
fn api_keys_are_found_in_what_was_printed_whichever_they_are() {
    let (one, two) = (key(), format!("{KEY_PREFIX}{}", "x_-9".repeat(8)));
    let mut said = format!("refused: \"{one}\"\u{30ad}{two}. A key begins with {KEY_PREFIX}... {one}{two}\u{30fc}").into_bytes();
    said.push(0xff);
    said.extend(two.bytes());
    let found: Vec<String> = keys_in(&said).into_iter().map(|at| String::from_utf8(said[at].to_vec()).unwrap()).collect();
    assert_eq!(found, [one.clone(), two.clone(), format!("{one}{two}"), two]);
    assert!(keys_in(b"nothing here").is_empty());
}
