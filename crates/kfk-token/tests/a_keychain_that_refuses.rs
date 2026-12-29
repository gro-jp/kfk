//! In a file of its own, as `security` is a stand-in for the whole process here.
use kfk_token::*;
use std::os::unix::fs::PermissionsExt;

#[test]
fn an_entry_that_the_keychain_did_not_delete_is_said_to_be_kept() {
    let dir = std::env::temp_dir().join(format!("kfk-security-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir(&dir).unwrap();
    let ends_with = |status: i32| {
        let bin = dir.join("security");
        std::fs::write(&bin, format!("#!/bin/sh\necho \"$*\" >> {}/asked\nexit {status}\n", dir.display())).unwrap();
        std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).unwrap();
    };
    std::env::set_var("PATH", format!("{}:/bin", dir.display()));
    let k = Keychain("kfk-selftest");
    ends_with(0);
    k.del(7).unwrap();
    // (44 is how `security` says that there is no such entry)
    ends_with(44);
    k.del(7).unwrap();
    ends_with(36);
    let said = k.del(7).unwrap_err().to_string();
    assert_eq!(said, "the Keychain did not delete the entry of slot 7 (Keychain locked? security unlock-keychain)");
    assert_eq!(std::fs::read_to_string(dir.join("asked")).unwrap(), "delete-generic-password -s kfk-selftest -a slot7\n".repeat(3));
    std::fs::remove_file(dir.join("security")).unwrap();
    assert!(k.del(7).is_err(), "nothing can be asked");
    std::fs::remove_dir_all(&dir).unwrap();
}
