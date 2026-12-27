//! a change to a number setting that a page asks for: what is taken, what is written, and what is recorded
use kfk_store::settings::{read, settings_path, value_of};
use kfk_store::tunable::TUNABLES;
use kfk_store::tune::{set, unset, Change, Refused, Tuned};
use kfk_store::Store;
use serde_json::json;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// the changes that were recorded: the words, each on no ticket
fn recorded(s: &Store) -> Vec<String> {
    assert_eq!(s.c.query_row("select count(*) from events where kind='config' and task is not null", [], |r| r.get::<_, i64>(0)).unwrap(), 0);
    s.events(None, &["config"], 50).unwrap().into_iter().map(|e| e.3).collect()
}
/// which file the settings file is: another one after each writing, since a file is written whole and renamed
fn written(s: &Store) -> u64 {
    std::fs::metadata(settings_path(&s.kh)).unwrap().ino()
}
fn same(now: &str) -> Tuned {
    Tuned::Same { now: now.into() }
}
/// a store whose owner has turned the switch for changes from a page on
fn on() -> Store {
    let s = Store::temp();
    s.set_cfg("web_settings", "on").unwrap();
    s
}
/// what a change that a page may ask for came to, where no error stopped it
fn tune(s: &Store, c: Result<Change, Refused>) -> Result<Tuned, Refused> {
    s.tune(&c.unwrap()).unwrap()
}
/// What a store does in these tests when it finds the store taken: it says so, and asks again in a moment. (The
/// handler that a store is given for this is a plain function, so each test has a flag and a function of its own.)
fn told(flag: &AtomicBool) -> bool {
    flag.store(true, Ordering::SeqCst);
    std::thread::sleep(Duration::from_millis(2));
    true
}
/// wait until a press has found the store taken: from then on it is past everything that comes before the change
fn until(flag: &AtomicBool) {
    let began = Instant::now();
    while !flag.load(Ordering::SeqCst) {
        assert!(began.elapsed() < Duration::from_secs(60), "the press never waited for the store");
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn a_page_sets_digits_within_what_it_may_set_of_a_number_setting_and_nothing_else() {
    // only the settings of the list, whatever is asked: not the port, no flags, no switch (its own last of all),
    // no name that a setting had before, and no name at all
    for key in ["pg_port", "node_flags", "web_settings", "web_actions", "mizan_every", "no_such_key", ""] {
        assert_eq!(set(key, "30").err(), Some(Refused::NoSuch), "{key}");
        assert_eq!(unset(key).err(), Some(Refused::NoSuch), "{key}");
    }
    // digits and nothing else. `kfk config` takes most of these, and a page takes none: what was typed is what is set
    for text in ["", " ", " 12", "12 ", "+12", "-1", "1e3", "12.0", "12,000", "0x10", "12a", "１２", "twelve", "value=12"] {
        assert_eq!(set("max_agents", text).err(), Some(Refused::NotDigits), "{text:?}");
    }
    // from the lower end to the upper, both taken
    for (key, text, taken) in [("max_agents", "1", true), ("max_agents", "64", true), ("max_agents", "0", false), ("max_agents", "65", false), ("node_fresh", "249999", false), ("node_fresh", "250000", true), ("node_fresh", "1000000", true), ("node_fresh", "1000001", false)] {
        assert_eq!(set(key, text).err(), (!taken).then_some(Refused::Outside), "{key} {text}");
    }
    // more digits than any number holds are above the upper end, and no error of their own: also where 0 is taken
    for key in ["max_agents", "orch_skills_list", "capacity_wait_s"] {
        assert_eq!(set(key, &"9".repeat(58)).err(), Some(Refused::Outside), "{key}");
    }
    // 0 where it has a meaning of its own that does no harm (the list of skills as Claude Code makes it), and where
    // it is the lower end; nothing else below the lower end there. Not for `probe_every_s`: its 0 also leaves a
    // node at its limit that found no place where it is, and is typed with `kfk config`
    for (key, text, taken) in [("probe_every_s", "0", false), ("probe_every_s", "599", false), ("probe_every_s", "600", true), ("orch_skills_list", "0", true), ("orch_skills_list", "000", true), ("orch_skills_list", "1", false), ("agent_skills_list", "0", true), ("agent_skills_list", "99", false), ("capacity_wait_s", "0", true), ("node_fresh", "0", false), ("down_wait_s", "0", false)] {
        assert_eq!(set(key, text).err(), (!taken).then_some(Refused::Outside), "{key} {text}");
    }
    // every setting of the list at both ends, and one step past each
    for t in TUNABLES {
        assert!(set(t.key, &t.from.to_string()).is_ok() && set(t.key, &t.to.to_string()).is_ok() && unset(t.key).is_ok(), "{}", t.key);
        assert_eq!(set(t.key, &(t.to + 1).to_string()).err(), Some(Refused::Outside), "{}", t.key);
        if t.from > 1 || (t.from == 1 && !t.zero) {
            assert_eq!(set(t.key, &(t.from - 1).to_string()).err(), Some(Refused::Outside), "{}", t.key);
        }
    }
}

#[test]
fn a_change_is_written_and_recorded_and_what_is_in_force_already_is_neither() {
    let s = on();
    let file = written(&s);
    // the default, typed where the file does not name the key: the file is not written, so the setting goes on
    // following the default of a later kfk, and nothing is recorded
    assert_eq!(tune(&s, set("max_agents", "8")), Ok(same("8")));
    assert_eq!(tune(&s, unset("max_agents")), Ok(same("8")));
    assert!(!s.is_set("max_agents") && recorded(&s).is_empty() && written(&s) == file);
    // a number: the file names it, in the number's one text, and the change is on record with what it was
    assert_eq!(tune(&s, set("max_agents", "0012")), Ok(Tuned::Set { now: "12".into(), was: "8".into() }));
    assert_eq!((s.cfg("max_agents"), s.is_set("max_agents")), (value_of("max_agents", &json!("0012")).unwrap(), true));
    assert_eq!(recorded(&s), ["max_agents 12, set in the web view (it was 8)"]);
    // a kfk that was running reads it (the file is looked at each time), and the same number again is nothing
    let file = written(&s);
    assert_eq!(Store::open(&s.kh).unwrap().cfg("max_agents"), "12");
    assert_eq!(tune(&s, set("max_agents", "12")), Ok(same("12")));
    assert!(recorded(&s).len() == 1 && written(&s) == file);
    // the default, typed where the file names another number: the file names the default then, and holds it
    assert_eq!(tune(&s, set("max_agents", "8")), Ok(Tuned::Set { now: "8".into(), was: "12".into() }));
    assert!(s.is_set("max_agents") && s.cfg("max_agents") == "8");
    // back to the default: the key leaves the file, which then names the switch alone, also where the number
    // stays the same, and that is on record
    assert_eq!(tune(&s, unset("max_agents")), Ok(Tuned::Unset { now: "8".into(), was: "8".into() }));
    assert!(!s.is_set("max_agents") && read(&s.kh).unwrap().into_keys().collect::<Vec<_>>() == ["web_settings"]);
    tune(&s, set("max_agents", "16")).unwrap();
    assert_eq!(tune(&s, unset("max_agents")), Ok(Tuned::Unset { now: "8".into(), was: "16".into() }));
    assert_eq!(recorded(&s)[1..], ["max_agents 8, set in the web view (it was 12)", "max_agents at its default again (8), in the web view (the file said 8)", "max_agents 16, set in the web view (it was 8)", "max_agents at its default again (8), in the web view (the file said 16)"]);
    // what the file says is compared as text: a number that is not whole is not the whole number beside it, and
    // what it was is said as the file had it
    std::fs::write(settings_path(&s.kh), r#"{"agent_max_util": 90.5, "timeout_s": 1500, "web_settings": "on"}"#).unwrap();
    assert_eq!(tune(&s, set("agent_max_util", "90")), Ok(Tuned::Set { now: "90".into(), was: "90.5".into() }));
    // every other setting of the file stays, whoever wrote it
    assert_eq!((s.cfg("agent_max_util"), s.cfg("timeout_s"), s.cfg("web_settings")), ("90".to_string(), "1500".to_string(), "on".to_string()));
}

#[test]
fn a_change_that_cannot_be_recorded_is_not_made_and_one_that_cannot_be_written_is_not_recorded() {
    let s = on();
    // the event cannot be written: the file stays as it was, and the error is the caller's
    s.c.execute_batch("create trigger full before insert on events begin select raise(fail, 'the disk is full'); end").unwrap();
    let file = written(&s);
    assert!(s.tune(&set("max_agents", "12").unwrap()).unwrap_err().to_string().contains("the disk is full"));
    assert!(!s.is_set("max_agents") && written(&s) == file);
    s.c.execute_batch("drop trigger full").unwrap();
    // the file cannot be written (it is kept in a directory where nobody may write): no event stays behind
    let dot = format!("{}/dotfiles", s.kh);
    std::fs::create_dir(&dot).unwrap();
    std::fs::rename(settings_path(&s.kh), format!("{dot}/settings.json")).unwrap();
    std::os::unix::fs::symlink(format!("{dot}/settings.json"), settings_path(&s.kh)).unwrap();
    std::fs::set_permissions(&dot, std::fs::Permissions::from_mode(0o555)).unwrap();
    let got = s.tune(&set("max_agents", "12").unwrap()).map_err(|e| e.to_string());
    std::fs::set_permissions(&dot, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert!(got.as_ref().is_err_and(|e| e.contains("cannot be written") && e.contains("Permission denied")), "{got:?}");
    assert!(recorded(&s).is_empty() && s.cfg("max_agents") == "8");
    // a file that cannot be understood is left as it is, with what is wrong in it, and nothing is recorded
    std::fs::write(format!("{dot}/settings.json"), "{").unwrap();
    for change in [set("max_agents", "12").unwrap(), unset("max_agents").unwrap()] {
        assert!(s.tune(&change).unwrap_err().to_string().contains("it is not JSON"));
    }
    assert!(std::fs::read_to_string(format!("{dot}/settings.json")).unwrap() == "{" && recorded(&s).is_empty());
    // and the store can be written to again: once the file is mended, the change is made, through the link
    std::fs::write(format!("{dot}/settings.json"), r#"{"web_settings": "on"}"#).unwrap();
    assert_eq!(tune(&s, set("max_agents", "12")), Ok(Tuned::Set { now: "12".into(), was: "8".into() }));
    assert!(std::fs::symlink_metadata(settings_path(&s.kh)).unwrap().file_type().is_symlink() && recorded(&s).len() == 1);
}

/// The file is read once the change has the store, not before: what another kfk writes while a press waits for
/// the store is in the file that the press then writes.
#[test]
fn a_change_reads_the_file_once_it_has_the_store_so_that_no_other_writers_setting_is_lost() {
    static WAITS: AtomicBool = AtomicBool::new(false);
    fn waits(_: i32) -> bool {
        told(&WAITS)
    }
    let s = on();
    let (kh, path) = (s.kh.clone(), settings_path(&s.kh));
    // The kfk that serves the page has the store open before the other takes it: opening a store writes to it,
    // and would wait for that. What waits below is the change itself.
    let web = Store::open(&kh).unwrap();
    web.c.busy_handler(Some(waits)).unwrap();
    let before = std::fs::read_to_string(&path).unwrap();
    // a second hand has the store, as a `kfk config` that is setting something has it
    let holder = rusqlite::Connection::open(format!("{kh}/kfk.db")).unwrap();
    holder.execute_batch("begin immediate").unwrap();
    let press = std::thread::spawn(move || web.tune(&set("max_agents", "12").unwrap()).map_err(|e| e.to_string()));
    until(&WAITS);
    // nothing is written meanwhile; the holder writes its own setting, and lets the store go
    assert_eq!(std::fs::read_to_string(&path).unwrap(), before);
    std::fs::write(&path, r#"{"timeout_s": 1500, "web_settings": "on"}"#).unwrap();
    holder.execute_batch("commit").unwrap();
    // the press is made on the file as it then is: both settings are in it
    assert_eq!(press.join().unwrap(), Ok(Ok(Tuned::Set { now: "12".into(), was: "8".into() })));
    assert_eq!((s.cfgi("max_agents"), s.cfgi("timeout_s"), recorded(&s)), (12, 1500, vec!["max_agents 12, set in the web view (it was 8)".to_string()]));
}

/// The switch is judged where the change is made, on the file as it is read there, whatever a caller saw before.
#[test]
fn a_change_is_made_only_where_the_switch_is_on_in_the_file_as_the_change_finds_it() {
    // as kfk is installed the file does not name the switch, which is off then: nothing is written or recorded
    let s = Store::temp();
    let file = written(&s);
    for change in [set("max_agents", "12"), set("max_agents", "8"), unset("max_agents")] {
        assert_eq!(tune(&s, change), Err(Refused::Off));
    }
    assert!(!s.is_set("max_agents") && recorded(&s).is_empty() && written(&s) == file);
    // and where the file says off
    s.set_cfg("web_settings", "off").unwrap();
    let file = written(&s);
    assert_eq!(tune(&s, set("max_agents", "12")), Err(Refused::Off));
    assert!(!s.is_set("max_agents") && recorded(&s).is_empty() && written(&s) == file);
    // The switch is turned off while a press waits for the store, as by a `kfk config web_settings off` that was
    // being made: the press is not made, though the switch was on when it was sent.
    static WAITS: AtomicBool = AtomicBool::new(false);
    fn waits(_: i32) -> bool {
        told(&WAITS)
    }
    s.set_cfg("web_settings", "on").unwrap();
    let (kh, path) = (s.kh.clone(), settings_path(&s.kh));
    let web = Store::open(&kh).unwrap();
    web.c.busy_handler(Some(waits)).unwrap();
    let holder = rusqlite::Connection::open(format!("{kh}/kfk.db")).unwrap();
    holder.execute_batch("begin immediate").unwrap();
    let press = std::thread::spawn(move || web.tune(&set("max_agents", "12").unwrap()).map_err(|e| e.to_string()));
    until(&WAITS);
    let off = r#"{"web_settings": "off"}"#;
    std::fs::write(&path, off).unwrap();
    holder.execute_batch("commit").unwrap();
    assert_eq!(press.join().unwrap(), Ok(Err(Refused::Off)));
    assert_eq!((std::fs::read_to_string(&path).unwrap().as_str(), recorded(&s).is_empty(), s.is_set("max_agents")), (off, true, false));
}
