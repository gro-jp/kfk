use kfk_diwan::diwan_pid;

fn home() -> String {
    let d = std::env::temp_dir().join(format!("kfk-{}", uuid::Uuid::new_v4().simple()));
    std::fs::create_dir_all(&d).unwrap();
    d.to_str().unwrap().to_string()
}

#[test]
fn the_daemon_is_found_by_its_pid_file() {
    let (kh, me) = (home(), std::process::id());
    assert_eq!(diwan_pid(&kh), None);
    std::fs::write(format!("{kh}/diwan.pid"), "not a pid").unwrap();
    assert_eq!(diwan_pid(&kh), None);
    std::fs::write(format!("{kh}/diwan.pid"), format!("{me}\n")).unwrap();
    assert_eq!(diwan_pid(&kh), Some(me as i64));
}

#[test]
fn a_daemon_started_before_the_rename_is_still_found() {
    let (kh, me) = (home(), std::process::id());
    std::fs::write(format!("{kh}/mizan.pid"), me.to_string()).unwrap();
    assert_eq!(diwan_pid(&kh), Some(me as i64));
}
