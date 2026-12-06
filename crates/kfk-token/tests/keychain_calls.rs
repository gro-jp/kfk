//! What `Keychain::relabel` asks of `security`, and what it makes of the answers that the real Keychain gives only
//! when it is locked or when another kfk writes at the same moment. A stand-in for `security` is first on PATH
//! here, which is why this is a test program of its own: the other tests ask the real one.
use kfk_token::{Keychain, Vault};
use std::os::unix::fs::PermissionsExt;

/// one entry, kept as two files (its password and its comment); every call is noted
const STAND_IN: &str = r#"#!/bin/bash
d=$FAKE_KEYCHAIN; echo "$*" >> "$d/calls"
case "$1" in
  find-generic-password)
    [ -e "$d/locked" ] && { echo "User interaction is not allowed." >&2; exit 36; }
    [ -e "$d/password" ] || exit 44
    case " $* " in
      *" -w "*) cat "$d/password" ;;
      *) echo 'keychain: "login.keychain-db"'; printf '    "icmt"<blob>="%s"\n' "$(cat "$d/comment")" ;;
    esac ;;
  add-generic-password)
    [ -e "$d/takes-no-writes" ] && exit 36
    shift
    while [ $# -gt 0 ]; do
      case "$1" in -j) printf '%s' "$2" > "$d/comment"; shift ;; -w) printf '%s' "$2" > "$d/password"; shift ;; esac
      shift
    done
    [ -e "$d/signed-in-meanwhile" ] && printf 'another-token' > "$d/password"
    [ -e "$d/removed-meanwhile" ] && : > "$d/password"
    exit 0 ;;
  *) cat >> "$d/calls" ;;
esac
"#;

#[test]
fn another_label_writes_the_comment_of_the_entry_and_never_its_token() {
    let d = std::env::temp_dir().join(format!("kfk-security-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(d.join("bin")).unwrap();
    std::fs::write(d.join("bin/security"), STAND_IN).unwrap();
    std::fs::set_permissions(d.join("bin/security"), std::fs::Permissions::from_mode(0o755)).unwrap();
    std::env::set_var("PATH", format!("{}:{}", d.join("bin").display(), std::env::var("PATH").unwrap()));
    std::env::set_var("FAKE_KEYCHAIN", &d);
    let at = |name: &str| d.join(name);
    let has = |name: &str| std::fs::read_to_string(at(name)).unwrap_or_default();
    let calls = || has("calls").lines().map(String::from).collect::<Vec<_>>();
    let entry = |password: &str, comment: &str| {
        std::fs::write(at("password"), password).unwrap();
        std::fs::write(at("comment"), comment).unwrap();
        let _ = std::fs::remove_file(at("calls"));
    };
    let k = Keychain("kfk-selftest");

    // No entry: nothing to label, and nothing is written. (This comes first and only asks: were the stand-in not
    // the one that is asked, the test would stop here, before anything is written anywhere.)
    assert!(!k.relabel(7, "a@b").unwrap());
    assert_eq!(calls(), ["find-generic-password -s kfk-selftest -a slot7"]);

    // An entry: its comment is written, by a call that names no password; the way a token is written
    // (`security -i`, told on standard input) is not gone at all.
    entry("the-token", "a.a@b");
    assert!(k.relabel(7, "a@b").unwrap());
    assert_eq!((has("comment").as_str(), has("password").as_str()), ("a@b", "the-token"));
    let writes: Vec<String> = calls().into_iter().filter(|c| !c.starts_with("find-generic-password ")).collect();
    assert_eq!(writes, ["add-generic-password -U -s kfk-selftest -a slot7 -j a@b"]);
    assert!(!has("calls").contains("the-token"));

    // A Keychain that is locked cannot be asked. That is an error: it is not taken for "no token is kept",
    // after which the pool alone would be given the label and its owner told to sign in again.
    entry("the-token", "a@b");
    std::fs::write(at("locked"), "").unwrap();
    assert_eq!(k.relabel(7, "c@d").unwrap_err().to_string(), "the Keychain could not be asked for the entry of slot 7 (Keychain locked? security unlock-keychain)");
    assert_eq!((calls(), has("comment").as_str()), (vec!["find-generic-password -s kfk-selftest -a slot7".to_string()], "a@b"));
    std::fs::remove_file(at("locked")).unwrap();

    // One that answers and takes no writes: the label is not read back
    std::fs::write(at("takes-no-writes"), "").unwrap();
    assert_eq!(k.relabel(7, "c@d").unwrap_err().to_string(), "the Keychain entry of slot 7 did not take the label (Keychain locked? security unlock-keychain)");
    assert_eq!((has("comment").as_str(), has("password").as_str()), ("a@b", "the-token"));
    std::fs::remove_file(at("takes-no-writes")).unwrap();

    // Another kfk signs the slot in, or removes it, between the look and the write: the token that is read
    // afterwards is not the one from before, and that is what is said (not that the Keychain is locked)
    for meanwhile in ["signed-in-meanwhile", "removed-meanwhile"] {
        entry("the-token", "a@b");
        std::fs::write(at(meanwhile), "").unwrap();
        let why = k.relabel(7, "c@d").unwrap_err().to_string();
        assert!(why.starts_with("the token of slot 7 is not the one that was there before its label was written: kfk auth 7 or kfk rm 7 ran at the same moment."), "{why}");
        std::fs::remove_file(at(meanwhile)).unwrap();
    }

    // An entry that holds no token (what a removal at that moment leaves) is still an entry: it takes the label
    entry("", "a@b");
    assert!(k.relabel(7, "c@d").unwrap() && k.get(7).is_none());
    assert_eq!(has("comment"), "c@d");

    // The token is read as the entry is looked at: no entry is no token, and so is an entry that holds none; a
    // Keychain that is locked is neither, and says so (`get`, which cannot say it, has none)
    assert_eq!(k.read(7).unwrap(), None);
    entry("the-token\n", "a@b");
    assert_eq!((k.read(7).unwrap().as_deref(), k.get(7).as_deref(), k.read(-1).unwrap()), (Some("the-token"), Some("the-token"), None));
    assert_eq!(calls(), ["find-generic-password -s kfk-selftest -a slot7 -w", "find-generic-password -s kfk-selftest -a slot7 -w"]);
    std::fs::write(at("locked"), "").unwrap();
    assert_eq!(k.read(7).unwrap_err().to_string(), "the Keychain could not be asked for the token of slot 7 (Keychain locked? security unlock-keychain)");
    assert_eq!(k.get(7), None);
    std::fs::remove_file(at("locked")).unwrap();
    std::fs::remove_file(at("password")).unwrap();
    assert_eq!(k.read(7).unwrap(), None);
    let _ = std::fs::remove_dir_all(&d);
}
