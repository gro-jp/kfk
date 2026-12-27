mod common;
use common::*;
use kfk_store::kept::{file_of, kept_at, Moved};
use kfk_store::settings::{parse, read, render, settings_path, stamp, value_of, write};
use serde_json::json;
use std::collections::BTreeMap;

fn file(s: &Store) -> String {
    std::fs::read_to_string(settings_path(&s.kh)).unwrap()
}
fn events(s: &Store) -> Vec<String> {
    s.events(None, &["settings"], 50).unwrap().into_iter().map(|e| e.3).collect()
}
/// A data home as a kfk of before the settings file left it: what was set is rows of the `config` table, and
/// there is no file.
fn before(rows: &[(&str, &str)]) -> String {
    let s = temp();
    s.c.execute("delete from config", []).unwrap();
    std::fs::remove_file(settings_path(&s.kh)).unwrap();
    for (k, v) in rows {
        s.c.execute("insert into config(k,v) values(?1,?2)", [k, v]).unwrap();
    }
    s.kh.clone()
}

#[test]
fn config_defaults_and_overrides() {
    let s = temp();
    assert_eq!(s.cfgi("max_agents"), 8);
    s.set_cfg("max_agents", "3").unwrap();
    assert_eq!(s.cfg("max_agents"), "3");
    assert_eq!(s.set_cfg("nope", "1").unwrap_err().to_string(), "unknown setting \"nope\" (kfk config lists them)");
    assert_eq!(s.cfg("nope"), "");
    let again = Store::open(&s.kh).unwrap();
    assert_eq!(again.cfgi("max_agents"), 3);
}

#[test]
fn the_file_names_what_was_set_and_nothing_else() {
    let s = temp();
    // a data home that is new has the file, and it names nothing
    assert_eq!(file(&s), "{}\n");
    s.set_cfg("web_addr", "127.0.0.1:7000").unwrap();
    s.set_cfg("project_dir", "/Volumes/my \"data\"").unwrap();
    s.set_cfg("max_agents", " 4 ").unwrap();
    s.set_cfg("agent_max_util", "92.5").unwrap();
    s.set_cfg("web_shell", "off").unwrap();
    // in the order kfk config lists them, a number as a number, text as JSON writes it
    assert_eq!(file(&s), "{\n  \"project_dir\": \"/Volumes/my \\\"data\\\"\",\n  \"max_agents\": 4,\n  \"agent_max_util\": 92.5,\n  \"web_addr\": \"127.0.0.1:7000\",\n  \"web_shell\": \"off\"\n}\n");
    assert_eq!((s.cfg("project_dir"), s.cfgi("max_agents"), s.cfg("agent_max_util")), ("/Volumes/my \"data\"".to_string(), 4, "92.5".to_string()));
    // a setting that is taken out is at its default again; the others stay
    s.unset_cfg("max_agents").unwrap();
    s.unset_cfg("max_agents").unwrap();
    assert_eq!((s.cfgi("max_agents"), s.cfg("web_shell")), (8, "off".to_string()));
    assert!(!file(&s).contains("max_agents") && file(&s).contains("\"web_shell\": \"off\""));
    assert_eq!(s.unset_cfg("nope").unwrap_err().to_string(), "unknown setting \"nope\" (kfk config lists them)");
    // no file of another name is left beside it
    let left: Vec<String> = std::fs::read_dir(&s.kh).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).filter(|n| n.contains("settings")).collect();
    assert_eq!(left, ["settings.json"]);
}

#[test]
fn a_value_must_fit_its_setting() {
    let of = |k: &str, v: serde_json::Value| value_of(k, &v).map_err(|e| e.to_string());
    // a number: as a number, or as text that is one
    assert_eq!((of("max_agents", json!(4)), of("max_agents", json!(" 4 ")), of("agent_max_util", json!(92.5))), (Ok("4".into()), Ok("4".into()), Ok("92.5".into())));
    for no in [json!("four"), json!(""), json!("inf"), json!("NaN"), json!(true), json!(null), json!([4])] {
        assert_eq!(of("max_agents", no.clone()), Err(format!("max_agents must be a number, and {no} is not")));
    }
    // on or off: in those words, or as true and false
    assert_eq!((of("web_shell", json!("off")), of("web_shell", json!("on")), of("web_shell", json!(false)), of("agent_background", json!(true))), (Ok("off".into()), Ok("on".into()), Ok("off".into()), Ok("on".into())));
    for no in [json!("yes"), json!("OFF"), json!(0), json!(null)] {
        assert_eq!(of("web_shell", no.clone()), Err(format!("web_shell must be \"on\" or \"off\", and {no} is not")));
    }
    // text: as it is, the empty one too
    assert_eq!((of("agent_flags", json!("--permission-mode acceptEdits")), of("project_dir", json!(""))), (Ok("--permission-mode acceptEdits".into()), Ok(String::new())));
    for no in [json!(7), json!(true), json!(["--x"]), json!({"a": 1}), json!(null)] {
        assert_eq!(of("agent_flags", no.clone()), Err(format!("agent_flags must be text in quotes, and {no} is not")));
    }
    assert_eq!(of("max_agent", json!(4)), Err("unknown setting \"max_agent\" (kfk config lists them)".into()));
    // and so must a value that is set by command: kfk writes no file that it would refuse to read
    let s = temp();
    assert_eq!(s.set_cfg("max_agents", "four").unwrap_err().to_string(), "max_agents must be a number, and \"four\" is not");
    assert_eq!(s.set_cfg("web_shell", "yes").unwrap_err().to_string(), "web_shell must be \"on\" or \"off\", and \"yes\" is not");
    assert_eq!(file(&s), "{}\n");
}

#[test]
fn a_file_is_read_strictly() {
    let said = |text: &str| parse(text).map_err(|e| e.to_string());
    assert_eq!(said("{\"max_agents\": 4, \"web_shell\": false, \"cos_model\": \"opus\"}").unwrap(), BTreeMap::from([("cos_model".to_string(), "opus".to_string()), ("max_agents".into(), "4".into()), ("web_shell".into(), "off".into())]));
    // an object that names nothing sets nothing; a file with nothing in it is not that
    assert!(said("{}").unwrap().is_empty());
    assert_eq!(said(" \n").unwrap_err(), "it has nothing in it (a file that sets nothing is {})");
    assert!(said("{\"max_agents\": 4,}").unwrap_err().starts_with("it is not JSON (trailing comma at line 1 column "));
    assert_eq!(said("[1]").unwrap_err(), "it must be one JSON object: { \"key\": value, ... }");
    assert_eq!(said("\"max_agents\"").unwrap_err(), "it must be one JSON object: { \"key\": value, ... }");
    assert_eq!(said("{\"max_agent\": 4}").unwrap_err(), "unknown setting \"max_agent\" (kfk config lists them)");
    assert_eq!(said("{\"agent_flags\": [\"--x\"]}").unwrap_err(), "agent_flags must be text in quotes, and [\"--x\"] is not");
    // what is written is read back the same
    let vals = BTreeMap::from([("max_agents".to_string(), "8".to_string()), ("timeout_s".into(), "900".into()), ("agent_max_util".into(), "92.5".into()), ("tmux_session".into(), "k\\f\"k".into())]);
    assert_eq!(render(&vals), "{\n  \"tmux_session\": \"k\\\\f\\\"k\",\n  \"max_agents\": 8,\n  \"timeout_s\": 900,\n  \"agent_max_util\": 92.5\n}\n");
    assert_eq!(parse(&render(&vals)).unwrap(), vals);
    assert_eq!(render(&BTreeMap::new()), "{}\n");
    // A number is written as one only in the text it is read back in. Any other, one that JSON would not write
    // among them, stands in quotes: the file can be read, and gives the number in its one text.
    let odd = BTreeMap::from([("max_agents".to_string(), "08".to_string()), ("timeout_s".into(), "1e3".into())]);
    assert_eq!(render(&odd), "{\n  \"max_agents\": \"08\",\n  \"timeout_s\": \"1e3\"\n}\n");
    assert_eq!(parse(&render(&odd)).unwrap(), BTreeMap::from([("max_agents".to_string(), "8".to_string()), ("timeout_s".into(), "1000".into())]));
    // a number in another notation is the same number, in its one text
    assert_eq!(said("{\"timeout_s\": 1e3}").unwrap()["timeout_s"], "1000");
}

#[test]
fn a_file_that_cannot_be_read_or_written_says_which_file() {
    let s = temp();
    let path = settings_path(&s.kh);
    // no file names nothing; and nothing tells its state
    std::fs::remove_file(&path).unwrap();
    assert!(read(&s.kh).unwrap().is_empty() && stamp(&s.kh).is_none());
    assert_eq!(s.cfgi("max_agents"), 8);
    // something else at its place
    std::fs::create_dir(&path).unwrap();
    assert!(read(&s.kh).unwrap_err().to_string().starts_with(&format!("{path} cannot be read: ")));
    assert!(write(&s.kh, &BTreeMap::new()).unwrap_err().to_string().starts_with(&format!("{path} cannot be written: ")));
    // (and what was written under the other name is not left beside it)
    assert!(!std::path::Path::new(&format!("{path}.{}.new", std::process::id())).exists());
    std::fs::remove_dir(&path).unwrap();
    // a file that says something kfk does not understand
    std::fs::write(&path, "{\"max_agent\": 4}").unwrap();
    assert_eq!(read(&s.kh).unwrap_err().to_string(), format!("{path}: unknown setting \"max_agent\" (kfk config lists them). Put it right, or move it away to start from the defaults"));
    // a data home that is not there
    assert!(write("/nonexistent/kfk-test", &BTreeMap::new()).unwrap_err().to_string().starts_with("/nonexistent/kfk-test/settings.json cannot be written: "));
    // every writing is another state of the file
    write(&s.kh, &BTreeMap::new()).unwrap();
    let one = stamp(&s.kh);
    write(&s.kh, &BTreeMap::new()).unwrap();
    assert!(one.is_some() && stamp(&s.kh).is_some() && stamp(&s.kh) != one);
}

#[test]
fn a_kfk_that_starts_with_a_file_it_does_not_understand_stops_and_says_why() {
    let s = temp();
    let path = settings_path(&s.kh);
    s.set_cfg("agent_flags", "--permission-mode acceptEdits").unwrap();
    std::fs::write(&path, "{\"agent_flags\": \"--permission-mode acceptEdits\", }").unwrap();
    let why = Store::open(&s.kh).err().unwrap().to_string();
    assert!(why.starts_with(&format!("{path}: it is not JSON (")) && why.ends_with("Put it right, or move it away to start from the defaults"), "{why}");
    // and a value cannot be set into it: the file is left as it is, for its owner to put right
    assert!(s.set_cfg("max_agents", "4").unwrap_err().to_string().starts_with(&format!("{path}: it is not JSON (")));
    assert!(s.unset_cfg("agent_flags").is_err());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "{\"agent_flags\": \"--permission-mode acceptEdits\", }");
    // the store is written to again afterwards
    std::fs::write(&path, "{}").unwrap();
    s.set_cfg("max_agents", "4").unwrap();
    assert_eq!(Store::open(&s.kh).unwrap().cfgi("max_agents"), 4);
}

#[test]
fn a_kfk_that_runs_sees_a_change_of_the_file_and_keeps_what_it_read_when_the_file_breaks() {
    let s = temp();
    let path = settings_path(&s.kh);
    let other = Store::open(&s.kh).unwrap();
    // set by another kfk
    other.set_cfg("max_agents", "3").unwrap();
    other.set_cfg("agent_flags", "--permission-mode acceptEdits").unwrap();
    assert_eq!((s.cfgi("max_agents"), s.cfg("agent_flags")), (3, "--permission-mode acceptEdits".to_string()));
    // written by hand
    std::fs::write(&path, "{\"max_agents\": 5, \"agent_flags\": \"--permission-mode acceptEdits\"}").unwrap();
    assert_eq!((s.cfgi("max_agents"), other.cfgi("max_agents")), (5, 5));
    // broken by hand: the settings stay as they were last read, the narrowed flags among them, and it is said once
    std::fs::write(&path, "{\"max_agents\": 6, \"agent_flags\": [\"--x\"]}").unwrap();
    for _ in 0..3 {
        assert_eq!((s.cfgi("max_agents"), s.cfg("agent_flags")), (5, "--permission-mode acceptEdits".to_string()));
    }
    assert_eq!(events(&s), [format!("{path}: agent_flags must be text in quotes, and [\"--x\"] is not. Put it right, or move it away to start from the defaults; until then the settings are as they were last read")]);
    // put right
    std::fs::write(&path, "{\"max_agents\": 6}").unwrap();
    assert_eq!((s.cfgi("max_agents"), s.cfg("agent_flags")), (6, "--dangerously-skip-permissions".to_string()));
    // moved away: the defaults
    std::fs::remove_file(&path).unwrap();
    assert_eq!(s.cfgi("max_agents"), 8);
    assert_eq!(events(&s).len(), 1);
}

#[test]
fn what_was_set_in_the_database_is_carried_into_the_file_once() {
    let kh = before(&[("max_agents", "3"), ("agent_flags", "--permission-mode acceptEdits"), ("project_dir", "/work/app"), ("web_shell", "off"), ("mizan_every", "5"), ("nope", "1"), ("timeout_s", "soon")]);
    let s = Store::open(&kh).unwrap();
    assert_eq!(file(&s), "{\n  \"project_dir\": \"/work/app\",\n  \"agent_flags\": \"--permission-mode acceptEdits\",\n  \"max_agents\": 3,\n  \"diwan_every\": 5,\n  \"web_shell\": \"off\"\n}\n");
    assert_eq!((s.cfgi("max_agents"), s.cfg("agent_flags"), s.cfgi("diwan_every"), s.cfgi("timeout_s")), (3, "--permission-mode acceptEdits".to_string(), 5, 1200));
    // what is no setting of this kfk, or does not fit, is left behind and named
    assert_eq!(events(&s), ["not carried over from the database: unknown setting \"nope\" (kfk config lists them)", "not carried over from the database: timeout_s must be a number, and \"soon\" is not"]);
    // the rows stay where they were, for a kfk of before that still runs
    assert_eq!(s.c.query_row("select v from config where k='max_agents'", [], |r| r.get::<_, String>(0)).unwrap(), "3");
    // once: what a kfk of before writes there afterwards is not carried over again, and the file is the owner's
    s.c.execute("update config set v='9' where k='max_agents'", []).unwrap();
    s.set_cfg("max_agents", "4").unwrap();
    std::fs::remove_file(settings_path(&kh)).unwrap();
    let again = Store::open(&kh).unwrap();
    assert_eq!((again.cfgi("max_agents"), again.cfg("agent_flags")), (8, "--dangerously-skip-permissions".to_string()));
    assert!(stamp(&kh).is_none() && events(&again).len() == 2);
}

#[test]
fn a_file_that_is_there_before_the_carrying_over_is_filled_in_not_written_over() {
    // an installer or a hand made the file first: what it names stands, the rows fill in the rest
    let kh = before(&[("max_agents", "3"), ("agent_flags", "--permission-mode acceptEdits")]);
    std::fs::write(settings_path(&kh), "{\"max_agents\": 5, \"web_shell\": false}").unwrap();
    let s = Store::open(&kh).unwrap();
    assert_eq!((s.cfgi("max_agents"), s.cfg("agent_flags"), s.cfg("web_shell")), (5, "--permission-mode acceptEdits".to_string(), "off".to_string()));
    assert_eq!(file(&s), "{\n  \"agent_flags\": \"--permission-mode acceptEdits\",\n  \"max_agents\": 5,\n  \"web_shell\": \"off\"\n}\n");
    // a file that cannot be understood stops the kfk that starts, and nothing is carried over into it or marked
    let kh = before(&[("agent_flags", "--permission-mode acceptEdits")]);
    std::fs::write(settings_path(&kh), "{\"max_agents\": }").unwrap();
    assert!(Store::open(&kh).err().unwrap().to_string().starts_with(&format!("{}: it is not JSON (", settings_path(&kh))));
    assert_eq!(std::fs::read_to_string(settings_path(&kh)).unwrap(), "{\"max_agents\": }");
    // until it is put right: then the rows are carried over
    std::fs::write(settings_path(&kh), "{\"max_agents\": 5}").unwrap();
    let s = Store::open(&kh).unwrap();
    assert_eq!((s.cfgi("max_agents"), s.cfg("agent_flags")), (5, "--permission-mode acceptEdits".to_string()));
}

#[test]
fn of_two_that_start_at_once_one_carries_over_and_the_other_finds_it_done() {
    let kh = before(&[("max_agents", "3")]);
    // the first is held at its write: a third hand has the store
    let holder = rusqlite::Connection::open(format!("{kh}/kfk.db")).unwrap();
    holder.execute_batch("begin immediate").unwrap();
    let starts = |kh: String| std::thread::spawn(move || Store::open(&kh).map(|s| s.cfgi("max_agents")).map_err(|e| e.to_string()));
    let (a, b) = (starts(kh.clone()), starts(kh.clone()));
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert!(stamp(&kh).is_none());
    holder.execute_batch("commit").unwrap();
    assert_eq!((a.join().unwrap(), b.join().unwrap()), (Ok(3), Ok(3)));
    let s = Store::open(&kh).unwrap();
    assert_eq!(file(&s), "{\n  \"max_agents\": 3\n}\n");
    assert_eq!(s.c.query_row("select count(*) from config where k like '\\_carried%' escape '\\'", [], |r| r.get::<_, i64>(0)).unwrap(), 1);
}

#[test]
fn a_value_set_under_a_renamed_key_is_kept() {
    let kh = before(&[("mizan_every", "5")]);
    let again = Store::open(&kh).unwrap();
    assert_eq!(again.cfgi("diwan_every"), 5);
    assert_eq!(again.c.query_row("select count(*) from config where k='mizan_every'", [], |r| r.get::<_, i64>(0)).unwrap(), 0);
}

#[test]
fn a_file_with_nothing_in_it_is_not_a_file_that_sets_nothing() {
    // What an editor that writes in place, or a full disk, leaves for a moment. Taken for "nothing set", it would
    // give every kfk that reads just then the flags of the defaults, which the owner had taken away.
    let said = |text: &str| parse(text).map_err(|e| e.to_string());
    for nothing in ["", " ", " \n", "\t\r\n\n"] {
        assert_eq!(said(nothing).unwrap_err(), "it has nothing in it (a file that sets nothing is {})", "{nothing:?}");
    }
    assert!(said("{}").unwrap().is_empty() && said(" {\n}\n").unwrap().is_empty());
    let s = temp();
    let path = settings_path(&s.kh);
    let why = format!("{path}: it has nothing in it (a file that sets nothing is {{}}). Put it right, or move it away to start from the defaults");
    s.set_cfg("node_flags", "").unwrap();
    s.set_cfg("agent_flags", "").unwrap();
    std::fs::write(&path, "").unwrap();
    // a kfk that starts stops, and nothing is set into the file or taken out of it
    assert_eq!(read(&s.kh).unwrap_err().to_string(), why);
    assert_eq!(Store::open(&s.kh).err().unwrap().to_string(), why);
    assert_eq!(s.set_cfg("max_agents", "4").unwrap_err().to_string(), why);
    assert_eq!(s.unset_cfg("agent_flags").unwrap_err().to_string(), why);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "");
    // one that runs keeps the settings as it last read them, the flags that were taken away among them, and says so once
    for _ in 0..3 {
        assert_eq!((s.cfg("node_flags"), s.cfg("agent_flags")), (String::new(), String::new()));
    }
    assert_eq!(events(&s), [format!("{why}; until then the settings are as they were last read")]);
    // the same for a file of nothing but white space, which is another state of the file and is said again
    std::fs::write(&path, " \n").unwrap();
    assert_eq!((s.cfg("node_flags"), s.cfg("agent_flags")), (String::new(), String::new()));
    assert_eq!(events(&s), [format!("{why}; until then the settings are as they were last read"), format!("{why}; until then the settings are as they were last read")]);
    assert_eq!(Store::open(&s.kh).err().unwrap().to_string(), why);
    // put right, it is read again; and no file at all is another matter, as before: nothing is set
    std::fs::write(&path, "{\"agent_flags\": \"\"}").unwrap();
    assert_eq!((s.cfg("node_flags"), s.cfg("agent_flags")), ("--dangerously-skip-permissions".to_string(), String::new()));
    std::fs::remove_file(&path).unwrap();
    assert_eq!((s.cfg("agent_flags"), Store::open(&s.kh).unwrap().cfg("agent_flags")), ("--dangerously-skip-permissions".to_string(), "--dangerously-skip-permissions".to_string()));
    assert_eq!(events(&s).len(), 2);
}

#[test]
fn kfk_itself_never_leaves_a_file_with_nothing_in_it() {
    // a data home that is new, one whose last setting is taken out again, and one of before with no row to carry
    // over: each time the file says that nothing is set, and no file of another name is left beside it
    let s = temp();
    assert_eq!(file(&s), "{}\n");
    s.set_cfg("max_agents", "4").unwrap();
    s.unset_cfg("max_agents").unwrap();
    assert_eq!(file(&s), "{}\n");
    let kh = before(&[]);
    let carried = Store::open(&kh).unwrap();
    assert_eq!(file(&carried), "{}\n");
    for home in [&s.kh, &kh] {
        let there: Vec<String> = std::fs::read_dir(home).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).filter(|n| n.contains("settings")).collect();
        assert_eq!(there, ["settings.json"]);
    }
    // a file with nothing in it that is there before the rows are carried over stops the kfk that starts, and
    // nothing is carried into it or marked; put right, it is filled in
    let kh = before(&[("agent_flags", "")]);
    std::fs::write(settings_path(&kh), "").unwrap();
    assert_eq!(Store::open(&kh).err().unwrap().to_string(), format!("{}: it has nothing in it (a file that sets nothing is {{}}). Put it right, or move it away to start from the defaults", settings_path(&kh)));
    assert_eq!(std::fs::read_to_string(settings_path(&kh)).unwrap(), "");
    std::fs::write(settings_path(&kh), "{}").unwrap();
    let s = Store::open(&kh).unwrap();
    assert_eq!((s.cfg("agent_flags"), file(&s)), (String::new(), "{\n  \"agent_flags\": \"\"\n}\n".to_string()));
}

#[test]
fn a_number_has_one_spelling() {
    // A value reaches what uses it as text (a port, a window), so a number is kept in one text however it was
    // written: a whole number without a point or an exponent, anything else as the shortest decimal that is the
    // same number, and no sign before a zero.
    let spelt = [("1e3", "1000"), ("1E3", "1000"), ("1000.0", "1000"), (" 1000 ", "1000"), ("+1000", "1000"), ("01000", "1000"), ("5e0", "5"), ("5.", "5"), (".5", "0.5"), ("92.50", "92.5"), ("-92.50", "-92.5"), ("-0", "0"), ("-0.0", "0"), ("-1e-400", "0"), ("1e-7", "0.0000001"), ("1.5e5", "150000"), ("0.9590883267870819", "0.9590883267870819")];
    // A whole number too large to be held exactly (above 2^53) is written as the shortest digits that are read
    // back as the same number, filled up with zeros: that is its one text from then on.
    let large = [("99999999999999999999", "100000000000000000000"), ("9007199254740993", "9007199254740992"), ("1e22", "10000000000000000000000"), ("6888429646155243000000", "6888429646155243000000"), ("18446744073709551615", "18446744073709552000")];
    let of = |v: serde_json::Value| value_of("timeout_s", &v).map_err(|e| e.to_string());
    for (said, kept) in spelt.iter().chain(&large) {
        // as text (the command line, a row of the database, a number in quotes in the file), and that text again
        assert_eq!((of(json!(said)), of(json!(kept))), (Ok(kept.to_string()), Ok(kept.to_string())), "{said}");
    }
    // as a number in the file
    for (said, kept) in [("1e3", "1000"), ("1E3", "1000"), ("1000.0", "1000"), ("1000", "1000"), ("5e0", "5"), ("92.50", "92.5"), ("-92.50", "-92.5"), ("-0", "0"), ("-0.0", "0"), ("1e-7", "0.0000001"), ("99999999999999999999", "100000000000000000000"), ("9007199254740993", "9007199254740992"), ("1e22", "10000000000000000000000")] {
        assert_eq!(parse(&format!("{{\"timeout_s\": {said}}}")).unwrap()["timeout_s"], kept, "{said}");
    }
    // what is no number that can be held stays refused
    for no in ["inf", "-inf", "infinity", "NaN", "1e999", "1_000", "0x10", "1,5", "1 000", "-", ""] {
        assert_eq!(of(json!(no)), Err(format!("timeout_s must be a number, and {} is not", json!(no))));
    }
    assert!(parse("{\"timeout_s\": 1e999}").unwrap_err().to_string().starts_with("it is not JSON (number out of range at line 1 column "));
    // what a setting is answered with when it is set is what every later reading gives: this kfk, another one
    // that starts, and both again after the file was written anew for another setting
    let s = temp();
    for (said, kept) in spelt.iter().chain(&large) {
        s.set_cfg("timeout_s", said).unwrap();
        assert_eq!((s.cfg("timeout_s"), Store::open(&s.kh).unwrap().cfg("timeout_s"), read(&s.kh).unwrap()["timeout_s"].clone()), (kept.to_string(), kept.to_string(), kept.to_string()), "{said}");
        s.set_cfg("max_agents", "4").unwrap();
        assert_eq!((s.cfg("timeout_s"), Store::open(&s.kh).unwrap().cfg("timeout_s")), (kept.to_string(), kept.to_string()), "{said}");
        s.unset_cfg("max_agents").unwrap();
    }
    // in the file a number stands as a number, in that one text
    for (k, said) in [("agent_compact", "1.5e5"), ("timeout_s", "1e3"), ("check_wait_s", "99999999999999999999"), ("agent_max_util", "92.50"), ("capacity_wait_s", "-0"), ("pg_port", "54329.0")] {
        s.set_cfg(k, said).unwrap();
    }
    assert_eq!(file(&s), "{\n  \"agent_compact\": 150000,\n  \"timeout_s\": 1000,\n  \"check_wait_s\": 100000000000000000000,\n  \"agent_max_util\": 92.5,\n  \"capacity_wait_s\": 0,\n  \"pg_port\": 54329\n}\n");
    assert_eq!((s.cfg("agent_compact"), s.cfg("pg_port"), s.cfgi("timeout_s"), s.cfgi("capacity_wait_s")), ("150000".to_string(), "54329".to_string(), 1000, 0));
    // The few that the reading of JSON would give back as their neighbour (it is not exact for the longest ones)
    // stand in quotes, and text is read exactly.
    s.set_cfg("agent_max_util", "0.9590883267870819").unwrap();
    s.set_cfg("check_wait_s", "6888429646155243000000").unwrap();
    assert!(file(&s).contains("\"agent_max_util\": \"0.9590883267870819\",\n") && file(&s).contains("\"check_wait_s\": \"6888429646155243000000\",\n"), "{}", file(&s));
    let again = Store::open(&s.kh).unwrap();
    assert_eq!((again.cfg("agent_max_util"), again.cfg("check_wait_s")), ("0.9590883267870819".to_string(), "6888429646155243000000".to_string()));
    // and what was set in the database of an earlier kfk is carried over in that text
    let kh = before(&[("agent_compact", "150000.0"), ("pg_port", "5.4329e4"), ("timeout_s", " 1e3 "), ("capacity_wait_s", "-0")]);
    let s = Store::open(&kh).unwrap();
    assert_eq!(file(&s), "{\n  \"agent_compact\": 150000,\n  \"timeout_s\": 1000,\n  \"capacity_wait_s\": 0,\n  \"pg_port\": 54329\n}\n");
    assert_eq!((s.cfg("agent_compact"), s.cfg("pg_port")), ("150000".to_string(), "54329".to_string()));
}

#[test]
fn a_row_without_a_value_set_nothing_and_is_left_behind() {
    // The kfk of before read a row whose value is NULL as the default. Carried over as empty text it would set
    // a model or an effort to nothing.
    let kh = before(&[("max_agents", "3"), ("agent_flags", "")]);
    let c = rusqlite::Connection::open(format!("{kh}/kfk.db")).unwrap();
    c.execute_batch("insert into config(k) values('orch_effort'),('node_flags'),('timeout_s'),('web_shell'),('nope')").unwrap();
    // and so did it read a value that is no text at all; a row without a name was never a setting
    c.execute_batch("insert into config(k, v) values('cos_effort', x'6d6178'), (null, '5')").unwrap();
    drop(c);
    let s = Store::open(&kh).unwrap();
    // text that was set to nothing is a setting, and stays one
    assert_eq!(file(&s), "{\n  \"agent_flags\": \"\",\n  \"max_agents\": 3\n}\n");
    assert_eq!((s.cfg("orch_effort"), s.cfg("node_flags"), s.cfgi("timeout_s"), s.cfg("web_shell"), s.cfg("agent_flags")), ("high".to_string(), "--dangerously-skip-permissions".to_string(), 1200, "on".to_string(), String::new()));
    assert_eq!(s.cfg("cos_effort"), DEFAULTS.iter().find(|d| d.0 == "cos_effort").unwrap().1);
    // nothing was set, so nothing is said to be left behind; the rows stay as they were
    assert!(events(&s).is_empty(), "{:?}", events(&s));
    assert_eq!(s.c.query_row("select count(*) from config where v is null", [], |r| r.get::<_, i64>(0)).unwrap(), 5);
}

#[test]
fn a_file_that_names_a_setting_as_it_was_called_before_is_read_under_the_name_it_has_now() {
    let said = |text: &str| parse(text).map_err(|e| e.to_string());
    let now = |v: &str| BTreeMap::from([("diwan_every".to_string(), v.to_string())]);
    assert_eq!(said("{\"mizan_every\": 5}").unwrap(), now("5"));
    // named under both, what the name of now says stands, whichever comes first in the file
    assert_eq!(said("{\"mizan_every\": 5, \"diwan_every\": 7}").unwrap(), now("7"));
    assert_eq!(said("{\"diwan_every\": 7, \"mizan_every\": 5}").unwrap(), now("7"));
    // the file is read strictly all the same: a value must fit under either name, and the error names both
    assert_eq!(said("{\"mizan_every\": \"often\"}").unwrap_err(), "diwan_every must be a number, and \"often\" is not (mizan_every is called diwan_every now)");
    assert_eq!(said("{\"mizan_every\": \"often\", \"diwan_every\": 7}").unwrap_err(), "diwan_every must be a number, and \"often\" is not (mizan_every is called diwan_every now)");
    assert_eq!(said("{\"diwan_every\": \"often\"}").unwrap_err(), "diwan_every must be a number, and \"often\" is not");
    // a kfk that starts and one that runs read it so, and the file stays as its owner wrote it
    let s = temp();
    let path = settings_path(&s.kh);
    std::fs::write(&path, "{\"mizan_every\": 5, \"max_agents\": 3}").unwrap();
    assert_eq!((s.cfgi("diwan_every"), Store::open(&s.kh).unwrap().cfgi("diwan_every"), s.cfg("mizan_every")), (5, 5, String::new()));
    assert!(events(&s).is_empty());
    assert_eq!(file(&s), "{\"mizan_every\": 5, \"max_agents\": 3}");
    // until kfk writes it the next time: then only the name of now is in it
    s.set_cfg("max_agents", "4").unwrap();
    assert_eq!(file(&s), "{\n  \"max_agents\": 4,\n  \"diwan_every\": 5\n}\n");
    std::fs::write(&path, "{\"mizan_every\": 5, \"diwan_every\": 7}").unwrap();
    s.unset_cfg("max_agents").unwrap();
    assert_eq!((file(&s), s.cfgi("diwan_every")), ("{\n  \"diwan_every\": 7\n}\n".to_string(), 7));
    // taking the setting out takes it out under whatever name the file had it
    std::fs::write(&path, "{\"mizan_every\": 5}").unwrap();
    s.unset_cfg("diwan_every").unwrap();
    assert_eq!((file(&s), s.cfgi("diwan_every")), ("{}\n".to_string(), 30));
    // one list says it for the file and for the rows of the database of an earlier kfk, and every name of now is
    // a setting that there is
    assert_eq!(kfk_store::schema::RENAMES, [("mizan_every", "diwan_every")]);
    assert_eq!(kfk_store::schema::RENAMED, ["update or ignore config set k='diwan_every' where k='mizan_every'"]);
    assert!(kfk_store::schema::RENAMES.iter().all(|r| DEFAULTS.iter().any(|d| d.0 == r.1) && !DEFAULTS.iter().any(|d| d.0 == r.0)));
    // the name of before is read, and is no name to set by
    // (and whoever sets by it is told the name of now)
    assert_eq!(s.set_cfg("mizan_every", "5").unwrap_err().to_string(), "unknown setting \"mizan_every\": it is called diwan_every now");
    assert_eq!(s.unset_cfg("mizan_every").unwrap_err().to_string(), "unknown setting \"mizan_every\": it is called diwan_every now");
    assert_eq!(kfk_store::settings::default_of("mizan_every").unwrap_err().to_string(), "unknown setting \"mizan_every\": it is called diwan_every now");
    assert_eq!((kfk_store::settings::default_of("diwan_every").unwrap(), kfk_store::settings::default_of("nope").unwrap_err().to_string()), ("30", "unknown setting \"nope\" (kfk config lists them)".to_string()));
    // and a file of before that is there when the rows are carried over is filled in under the name of now
    let kh = before(&[("max_agents", "3")]);
    std::fs::write(settings_path(&kh), "{\"mizan_every\": 5}").unwrap();
    let s = Store::open(&kh).unwrap();
    assert_eq!(file(&s), "{\n  \"max_agents\": 3,\n  \"diwan_every\": 5\n}\n");
}

/// Take the file away, as an editor that saves by renaming does, and put `now` in its place for the moment (`None`:
/// no file at all). The thread that is returned puts the file back as it was after about 30 ms.
fn saved_by_renaming(kh: &str, now: Option<&str>) -> std::thread::JoinHandle<()> {
    let path = settings_path(kh);
    let away = format!("{path}.away");
    std::fs::rename(&path, &away).unwrap();
    if let Some(now) = now {
        std::fs::write(&path, now).unwrap();
    }
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(30));
        std::fs::rename(&away, &path).unwrap();
    })
}
/// A scene that turns on how soon another thread runs, played until it holds, five times at most: a machine that is
/// loaded can be late to put the file back, later than the last look of the reading. (Without the looks again it
/// never holds.) What the last play gave. A scene that can write in a play that goes wrong sets its own beginning
/// at each play: such a play may have left another file than it found.
fn until_it_holds<T>(play: impl Fn() -> T, held: impl Fn(&T) -> bool) -> T {
    let mut got = play();
    for _ in 1..5 {
        if held(&got) {
            break;
        }
        got = play();
    }
    got
}

#[test]
fn a_file_that_is_away_for_a_moment_is_waited_for() {
    // An editor that saves by renaming (vim and nvim, as they come) takes the file away and writes a new one. Taken
    // for "nothing set", that moment would give every kfk that reads then the flags of the defaults, which the
    // owner had taken away.
    let s = temp();
    s.set_cfg("agent_flags", "--permission-mode acceptEdits").unwrap();
    s.set_cfg("max_agents", "3").unwrap();
    let set = read(&s.kh).unwrap();
    let narrowed = ("--permission-mode acceptEdits".to_string(), 3);
    let got = until_it_holds(|| { let back = saved_by_renaming(&s.kh, None); let got = read(&s.kh).map_err(|e| e.to_string()); back.join().unwrap(); got }, |got| got.as_ref() == Ok(&set));
    assert_eq!(got, Ok(set));
    // a kfk that starts then, and one that runs
    let what = |s: &Store| (s.cfg("agent_flags"), s.cfgi("max_agents"));
    let got = until_it_holds(|| { let back = saved_by_renaming(&s.kh, None); let got = Store::open(&s.kh).map(|o| what(&o)).map_err(|e| e.to_string()); back.join().unwrap(); got }, |got| got.as_ref() == Ok(&narrowed));
    assert_eq!(got, Ok(narrowed.clone()));
    let got = until_it_holds(|| { what(&s); let back = saved_by_renaming(&s.kh, None); let got = what(&s); back.join().unwrap(); got }, |got| *got == narrowed);
    assert_eq!(got, narrowed);
    assert!(events(&s).is_empty(), "{:?}", events(&s));
}

#[test]
fn a_file_that_has_nothing_in_it_for_a_moment_is_waited_for() {
    // the new file of such an editor, before it is written: a kfk that reads then is not stopped by it
    let s = temp();
    s.set_cfg("agent_flags", "--permission-mode acceptEdits").unwrap();
    s.set_cfg("max_agents", "3").unwrap();
    let set = read(&s.kh).unwrap();
    let narrowed = ("--permission-mode acceptEdits".to_string(), 3);
    let got = until_it_holds(|| { let back = saved_by_renaming(&s.kh, Some("")); let got = read(&s.kh).map_err(|e| e.to_string()); back.join().unwrap(); got }, |got| got.as_ref() == Ok(&set));
    assert_eq!(got, Ok(set));
    let what = |s: &Store| (s.cfg("agent_flags"), s.cfgi("max_agents"));
    let got = until_it_holds(|| { let back = saved_by_renaming(&s.kh, Some("")); let got = Store::open(&s.kh).map(|o| what(&o)).map_err(|e| e.to_string()); back.join().unwrap(); got }, |got| got.as_ref() == Ok(&narrowed));
    assert_eq!(got, Ok(narrowed.clone()));
    // and a kfk that runs has nothing to say about it
    let got = until_it_holds(|| { what(&s); let said = events(&s).len(); let back = saved_by_renaming(&s.kh, Some("")); let got = what(&s); back.join().unwrap(); (got, events(&s).len() - said) }, |got| *got == (narrowed.clone(), 0));
    assert_eq!(got, (narrowed, 0));
}

#[test]
fn a_write_while_the_file_is_away_for_a_moment_keeps_every_other_setting() {
    // kfk config, or kfk up saving where it starts, in the moment of such a save: what it reads is what it writes
    // back with its one change, and a file that names nothing else would lose the narrowed flags for good
    let s = temp();
    s.set_cfg("agent_flags", "--permission-mode acceptEdits").unwrap();
    s.set_cfg("tmux_session", "work").unwrap();
    let all = "{\n  \"tmux_session\": \"work\",\n  \"agent_flags\": \"--permission-mode acceptEdits\",\n  \"max_agents\": 3\n}\n";
    // Each play begins with the file as it was. Where the file is put back late, after the last look of the write
    // and before the write itself, the write leaves a file that names its one setting alone: the very loss that
    // the looks again are there against, and one that no later play could hold on.
    let began = file(&s);
    let play = || {
        std::fs::write(settings_path(&s.kh), &began).unwrap();
        let back = saved_by_renaming(&s.kh, None);
        let set = s.set_cfg("max_agents", "3").map_err(|e| e.to_string());
        back.join().unwrap();
        (set, file(&s))
    };
    let got = until_it_holds(play, |got| *got == (Ok(()), all.to_string()));
    assert_eq!(got, (Ok(()), all.to_string()));
    // This scene needs no beginning of its own: it writes only after a look that read the file. Where its play goes
    // wrong the reading fails, nothing is written, and the thread puts the file back as the play found it.
    let got = until_it_holds(|| { let back = saved_by_renaming(&s.kh, Some("")); let set = s.unset_cfg("tmux_session").map_err(|e| e.to_string()); back.join().unwrap(); (set, file(&s)) }, |got| got.1 == "{\n  \"agent_flags\": \"--permission-mode acceptEdits\",\n  \"max_agents\": 3\n}\n");
    assert_eq!(got, (Ok(()), "{\n  \"agent_flags\": \"--permission-mode acceptEdits\",\n  \"max_agents\": 3\n}\n".to_string()));
    assert_eq!((s.cfg("agent_flags"), s.cfgi("max_agents"), s.cfg("tmux_session")), ("--permission-mode acceptEdits".to_string(), 3, "kfk".to_string()));
}

#[test]
fn a_file_that_stays_away_sets_nothing_and_one_that_stays_broken_is_its_error() {
    let s = temp();
    let path = settings_path(&s.kh);
    s.set_cfg("agent_flags", "--permission-mode acceptEdits").unwrap();
    // moved away by its owner: every setting is at its default, a moment later, as before
    std::fs::rename(&path, format!("{path}.mine")).unwrap();
    assert!(read(&s.kh).unwrap().is_empty());
    assert_eq!((s.cfg("agent_flags"), Store::open(&s.kh).unwrap().cfg("agent_flags")), ("--dangerously-skip-permissions".to_string(), "--dangerously-skip-permissions".to_string()));
    // broken for good: its error, as before
    std::fs::write(&path, "{\"agent_flags\": }").unwrap();
    let not_json = format!("{path}: it is not JSON (");
    assert!(read(&s.kh).unwrap_err().to_string().starts_with(&not_json));
    assert!(Store::open(&s.kh).err().unwrap().to_string().starts_with(&not_json));
    // away for a moment and back broken: its error, not "nothing set"
    let got = until_it_holds(|| { let back = saved_by_renaming(&s.kh, None); let got = read(&s.kh).map_err(|e| e.to_string()); back.join().unwrap(); got }, |got| got.as_ref().is_err_and(|e| e.starts_with(&not_json)));
    assert!(got.as_ref().is_err_and(|e| e.starts_with(&not_json)), "{got:?}");
    // broken one way and then another within the moment: what the last look found
    let got = until_it_holds(|| { let back = saved_by_renaming(&s.kh, Some("")); let got = read(&s.kh).map_err(|e| e.to_string()); back.join().unwrap(); got }, |got| got.as_ref().is_err_and(|e| e.starts_with(&not_json)));
    assert!(got.as_ref().is_err_and(|e| e.starts_with(&not_json)), "{got:?}");
}

#[test]
fn a_link_that_leads_nowhere_is_an_error_that_names_the_file() {
    // A settings file kept with its owner's other dotfiles, which were moved. Taken for no file, it would give every
    // kfk the flags of the defaults without a word.
    let s = temp();
    let path = settings_path(&s.kh);
    let dot = format!("{}/dotfiles", s.kh);
    std::fs::create_dir(&dot).unwrap();
    std::fs::write(format!("{dot}/settings.json"), "{\"agent_flags\": \"--permission-mode acceptEdits\"}").unwrap();
    std::fs::remove_file(&path).unwrap();
    std::os::unix::fs::symlink(format!("{dot}/settings.json"), &path).unwrap();
    assert_eq!(s.cfg("agent_flags"), "--permission-mode acceptEdits");
    std::fs::rename(&dot, format!("{dot}.moved")).unwrap();
    let why = format!("{path}: it is a link to {dot}/settings.json that leads nowhere. Put it right, or move it away to start from the defaults");
    assert_eq!(read(&s.kh).unwrap_err().to_string(), why);
    assert_eq!(Store::open(&s.kh).err().unwrap().to_string(), why);
    // nothing is set into it, and no file is put in its place
    assert_eq!(s.set_cfg("max_agents", "4").unwrap_err().to_string(), why);
    assert_eq!(write(&s.kh, &BTreeMap::new()).unwrap_err().to_string(), format!("{path} cannot be written: it is a link to {dot}/settings.json that leads nowhere"));
    assert!(std::fs::symlink_metadata(&path).unwrap().file_type().is_symlink());
    // a kfk that runs keeps the settings as it last read them, and says so once
    for _ in 0..3 {
        assert_eq!(s.cfg("agent_flags"), "--permission-mode acceptEdits");
    }
    assert_eq!(events(&s), [format!("{why}; until then the settings are as they were last read")]);
    // the link taken away is no file, which sets nothing, and that is seen too
    std::fs::remove_file(&path).unwrap();
    assert_eq!(s.cfg("agent_flags"), "--dangerously-skip-permissions");
    // A link to a link that leads nowhere: the link it leads to is there, so what the error says of it must hold
    // for that one as well (it leads nowhere), and not that it is not there.
    std::os::unix::fs::symlink(format!("{dot}.moved/gone.json"), format!("{dot}.moved/mid.json")).unwrap();
    std::os::unix::fs::symlink(format!("{dot}.moved/mid.json"), &path).unwrap();
    let why = format!("{path}: it is a link to {dot}.moved/mid.json that leads nowhere. Put it right, or move it away to start from the defaults");
    assert_eq!((read(&s.kh).map_err(|e| e.to_string()), Store::open(&s.kh).err().map(|e| e.to_string())), (Err(why.clone()), Some(why)));
    assert_eq!(write(&s.kh, &BTreeMap::new()).unwrap_err().to_string(), format!("{path} cannot be written: it is a link to {dot}.moved/mid.json that leads nowhere"));
    // at the first open of a data home as well: nothing is carried over, and the link stays
    let kh = before(&[("agent_flags", "--permission-mode acceptEdits")]);
    std::os::unix::fs::symlink("dotfiles/settings.json", settings_path(&kh)).unwrap();
    assert_eq!(Store::open(&kh).err().unwrap().to_string(), format!("{}: it is a link to dotfiles/settings.json that leads nowhere. Put it right, or move it away to start from the defaults", settings_path(&kh)));
    assert_eq!(std::fs::read_link(settings_path(&kh)).unwrap().to_str(), Some("dotfiles/settings.json"));
}

#[test]
fn a_file_that_is_a_link_is_written_where_it_leads_and_stays_a_link() {
    // A data home opened for the first time: the rows are carried into the file the link leads to (a link from
    // where the link is, here).
    let kh = before(&[("max_agents", "3")]);
    let (path, dot) = (settings_path(&kh), format!("{kh}/dotfiles"));
    let to = format!("{dot}/settings.json");
    std::fs::create_dir(&dot).unwrap();
    std::fs::write(&to, "{\"agent_flags\": \"--permission-mode acceptEdits\"}").unwrap();
    std::os::unix::fs::symlink("dotfiles/settings.json", &path).unwrap();
    let s = Store::open(&kh).unwrap();
    let link = || std::fs::read_link(&path).ok().map(|to| to.to_string_lossy().into_owned());
    assert_eq!((link(), std::fs::read_to_string(&to).unwrap()), (Some("dotfiles/settings.json".to_string()), "{\n  \"agent_flags\": \"--permission-mode acceptEdits\",\n  \"max_agents\": 3\n}\n".to_string()));
    // and by kfk config afterwards
    s.set_cfg("web_shell", "off").unwrap();
    s.unset_cfg("max_agents").unwrap();
    assert_eq!((link(), std::fs::read_to_string(&to).unwrap()), (Some("dotfiles/settings.json".to_string()), "{\n  \"agent_flags\": \"--permission-mode acceptEdits\",\n  \"web_shell\": \"off\"\n}\n".to_string()));
    // no file of another name is left beside either
    for dir in [&kh, &dot] {
        let there: Vec<String> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).filter(|n| n.contains("settings")).collect();
        assert_eq!(there, ["settings.json"], "{dir}");
    }
    // a kfk that runs sees what is written into the file the link leads to, and a link that is made to lead to
    // another file
    std::fs::write(&to, "{\"max_agents\": 5}").unwrap();
    assert_eq!((s.cfgi("max_agents"), s.cfg("agent_flags")), (5, "--dangerously-skip-permissions".to_string()));
    std::fs::write(format!("{dot}/other.json"), "{\"max_agents\": 6, \"web_shell\": \"off\"}").unwrap();
    std::fs::remove_file(&path).unwrap();
    std::os::unix::fs::symlink(format!("{dot}/other.json"), &path).unwrap();
    assert_eq!((s.cfgi("max_agents"), s.cfg("web_shell")), (6, "off".to_string()));
    s.set_cfg("max_agents", "7").unwrap();
    assert_eq!((std::fs::read_to_string(format!("{dot}/other.json")).unwrap(), std::fs::read_to_string(&to).unwrap()), ("{\n  \"max_agents\": 7,\n  \"web_shell\": \"off\"\n}\n".to_string(), "{\"max_agents\": 5}".to_string()));
    assert!(std::fs::symlink_metadata(&path).unwrap().file_type().is_symlink());
}

#[test]
fn a_link_whose_file_cannot_be_written_is_an_error_that_names_where_it_leads() {
    // The file a link leads to is written by a new file in its own directory. When that fails, the error names the
    // file and that directory: the link itself is in the data home, where kfk may write, and nothing is wrong there.
    let s = temp();
    let path = settings_path(&s.kh);
    let dot = format!("{}/dotfiles", s.kh);
    // a directory where the file should be, which no one can write a file onto
    std::fs::create_dir_all(format!("{dot}/settings.json")).unwrap();
    std::fs::remove_file(&path).unwrap();
    std::os::unix::fs::symlink(format!("{dot}/settings.json"), &path).unwrap();
    let real = std::fs::canonicalize(&dot).unwrap().display().to_string();
    let why = format!("{path} cannot be written: it is a link to {real}/settings.json, which is written by making a new file in {real}: ");
    let got = write(&s.kh, &BTreeMap::new()).unwrap_err().to_string();
    assert!(got.starts_with(&why), "{got}");
    // (read, the error names both as well: the file the link leads to is the one to put right)
    let got = read(&s.kh).unwrap_err().to_string();
    assert!(got.starts_with(&format!("{path} (a link to {real}/settings.json) cannot be read: ")), "{got}");
    // (and what was written under the other name is not left beside it)
    let there: Vec<String> = std::fs::read_dir(&dot).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    assert_eq!(there, ["settings.json"]);
    // A directory that is read only, as a store of dotfiles that a home manager keeps can be: what is set can be
    // read, and kfk config says where it could not write. The first open of a data home writes nothing when there is
    // nothing to carry over into the file, so a data home of its own opens; one of an earlier version that had
    // something set must write it, and says where it could not.
    use std::os::unix::fs::PermissionsExt;
    std::fs::remove_dir(format!("{dot}/settings.json")).unwrap();
    std::fs::write(format!("{dot}/settings.json"), "{\"agent_flags\": \"--permission-mode acceptEdits\"}").unwrap();
    let (kh, old) = (before(&[]), before(&[("max_agents", "4")]));
    for h in [&kh, &old] {
        std::os::unix::fs::symlink(format!("{dot}/settings.json"), settings_path(h)).unwrap();
    }
    std::fs::set_permissions(&dot, std::fs::Permissions::from_mode(0o555)).unwrap();
    let got = (s.cfg("agent_flags"), s.set_cfg("max_agents", "4").map_err(|e| e.to_string()), Store::open(&kh).map(|n| n.cfg("agent_flags")).map_err(|e| e.to_string()), Store::open(&old).err().map(|e| e.to_string()));
    std::fs::set_permissions(&dot, std::fs::Permissions::from_mode(0o755)).unwrap();
    let denied = format!("it is a link to {real}/settings.json, which is written by making a new file in {real}: Permission denied (os error 13)");
    assert_eq!(got, ("--permission-mode acceptEdits".to_string(), Err(format!("{path} cannot be written: {denied}")), Ok("--permission-mode acceptEdits".to_string()), Some(format!("{} cannot be written: {denied}", settings_path(&old)))));
    // (and the link of the one that opened is still a link)
    assert!(std::fs::symlink_metadata(settings_path(&kh)).unwrap().file_type().is_symlink());
}

/// where a path leads, links followed
fn real(path: &str) -> String {
    std::fs::canonicalize(path).unwrap().to_string_lossy().into_owned()
}
/// the files in a directory whose names say they are settings
fn settings_in(dir: &str) -> Vec<String> {
    let mut there: Vec<String> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).filter(|n| n.contains("settings")).collect();
    there.sort();
    there
}

#[test]
fn the_file_is_kept_elsewhere_and_found_through_a_link_in_the_data_home() {
    let s = temp();
    s.set_cfg("max_agents", "3").unwrap();
    let running = Store::open(&s.kh).unwrap();
    let path = settings_path(&s.kh);
    // (in directories that are not there yet)
    let conf = format!("{}/conf/kfk/settings.json", s.kh);
    assert_eq!((kept_at(&s.kh), file_of(&s.kh)), (None, path.clone()));
    // Moved: the file is there as it was, and the data home has a link to it.
    assert_eq!(s.keep_settings_at(&conf).unwrap(), Moved::Moved);
    assert_eq!(file_of(&s.kh), real(&conf));
    assert_eq!((std::fs::read_link(&path).unwrap().to_str(), std::fs::read_to_string(&conf).unwrap().as_str(), kept_at(&s.kh)), (Some(conf.as_str()), "{\n  \"max_agents\": 3\n}\n", Some(real(&conf))));
    // The kfk that moved it, one that was running and one that starts read what it says. What is set is written
    // there, and the link stays.
    s.set_cfg("web_shell", "off").unwrap();
    assert_eq!(std::fs::read_to_string(&conf).unwrap(), "{\n  \"max_agents\": 3,\n  \"web_shell\": \"off\"\n}\n");
    assert!(std::fs::symlink_metadata(&path).unwrap().file_type().is_symlink());
    for kfk in [&s, &running, &Store::open(&s.kh).unwrap()] {
        assert_eq!((kfk.cfgi("max_agents"), kfk.cfg("web_shell")), (3, "off".to_string()));
    }
    // A hand that writes the file there reaches the kfk that runs. A slip of that hand is said with both names:
    // the file that was written, and the one kfk reads it by.
    std::fs::write(&conf, "{\"max_agent\": 5}").unwrap();
    let got = Store::open(&s.kh).err().unwrap().to_string();
    assert_eq!(got, format!("{path} (a link to {}): unknown setting \"max_agent\" (kfk config lists them). Put it right, or move it away to start from the defaults", real(&conf)));
    std::fs::write(&conf, "{\"max_agents\": 5}").unwrap();
    assert_eq!((running.cfgi("max_agents"), running.cfg("web_shell")), (5, "on".to_string()));
    // Asked again, also by another name of the place: there is nothing to do.
    let again = format!("{}/conf/./kfk//settings.json", s.kh);
    assert_eq!((s.keep_settings_at(&conf).unwrap(), s.keep_settings_at(&again).unwrap()), (Moved::There, Moved::There));
    // Asked for another place: the link is left as it is, and nothing is written there.
    let other = format!("{}/other.json", s.kh);
    assert_eq!(s.keep_settings_at(&other).unwrap(), Moved::Elsewhere(real(&conf)));
    assert!(!std::path::Path::new(&other).exists() && kept_at(&s.kh) == Some(real(&conf)));
    // Home again: the data home's own file says what the other said, which is left where it is.
    assert_eq!(s.keep_settings_at(&path).unwrap(), Moved::Home(real(&conf)));
    assert!(std::fs::symlink_metadata(&path).unwrap().file_type().is_file());
    assert_eq!((file(&s), std::fs::read_to_string(&conf).unwrap().as_str(), kept_at(&s.kh)), ("{\n  \"max_agents\": 5\n}\n".to_string(), "{\"max_agents\": 5}", None));
    assert_eq!((s.keep_settings_at(&path).unwrap(), running.cfgi("max_agents")), (Moved::There, 5));
    // no file of another name is left beside either
    assert_eq!((settings_in(&s.kh), settings_in(&format!("{}/conf/kfk", s.kh))), (vec!["settings.json".to_string()], vec!["settings.json".to_string()]));
}

#[test]
fn a_file_that_is_there_already_is_taken_or_left_and_never_written_over() {
    // A data home that has set nothing takes the file that is there, which is how a new data home gets what its
    // owner had set before. The file is not written again.
    let s = temp();
    let conf = format!("{}/conf.json", s.kh);
    std::fs::write(&conf, "{\"max_agents\": 9}").unwrap();
    assert_eq!((s.keep_settings_at(&conf).unwrap(), s.cfgi("max_agents"), kept_at(&s.kh)), (Moved::Taken, 9, Some(real(&conf))));
    assert_eq!(std::fs::read_to_string(&conf).unwrap(), "{\"max_agents\": 9}");
    // one that names the same takes it too
    let same = temp();
    same.set_cfg("max_agents", "9").unwrap();
    let copy = format!("{}/conf.json", same.kh);
    std::fs::write(&copy, "{\"max_agents\": \"9\"}").unwrap();
    assert_eq!((same.keep_settings_at(&copy).unwrap(), same.cfgi("max_agents")), (Moved::Taken, 9));
    assert_eq!((std::fs::read_to_string(&copy).unwrap().as_str(), std::fs::read_link(settings_path(&same.kh)).unwrap().to_str()), ("{\"max_agents\": \"9\"}", Some(copy.as_str())));
    // One that names something else is told, and nothing is moved: kfk does not choose between two files.
    let other = temp();
    other.set_cfg("max_agents", "4").unwrap();
    let theirs = format!("{}/conf.json", other.kh);
    std::fs::write(&theirs, "{\"max_agents\": 9}").unwrap();
    let path = settings_path(&other.kh);
    let differs = format!("{theirs} is there already, and does not say what {path} says: kfk does not choose between them. Move one of them away, or make them the same");
    assert_eq!(other.keep_settings_at(&theirs).unwrap_err().to_string(), differs);
    // (a file there that sets nothing is not written over either)
    std::fs::write(&theirs, "{}").unwrap();
    assert_eq!(other.keep_settings_at(&theirs).unwrap_err().to_string(), differs);
    // a file there that cannot be understood, and one that cannot be read (a directory)
    std::fs::write(&theirs, "{").unwrap();
    let got = other.keep_settings_at(&theirs).unwrap_err().to_string();
    assert!(got.starts_with(&format!("{theirs}: it is not JSON (")) && got.ends_with(". Put it right, or move it away"), "{got}");
    let dir = format!("{}/dir", other.kh);
    std::fs::create_dir(&dir).unwrap();
    let got = other.keep_settings_at(&dir).unwrap_err().to_string();
    assert!(got.starts_with(&format!("{dir} cannot be read: ")), "{got}");
    // after each of them the data home's file is its own, as it was
    assert!(std::fs::symlink_metadata(&path).unwrap().file_type().is_file());
    assert_eq!((file(&other), other.cfgi("max_agents"), std::fs::read_to_string(&theirs).unwrap().as_str()), ("{\n  \"max_agents\": 4\n}\n".to_string(), 4, "{"));
}

#[test]
fn a_file_that_cannot_be_kept_elsewhere_stays_where_it_is_and_the_error_says_why() {
    let s = temp();
    s.set_cfg("max_agents", "3").unwrap();
    let path = settings_path(&s.kh);
    let whole = |s: &Store| (std::fs::symlink_metadata(settings_path(&s.kh)).unwrap().file_type().is_file(), file(s), s.cfgi("max_agents"));
    let as_it_was = (true, "{\n  \"max_agents\": 3\n}\n".to_string(), 3);
    // a path from here is not taken: the link would lead somewhere else from wherever it is read
    assert_eq!(s.keep_settings_at("conf/settings.json").unwrap_err().to_string(), "conf/settings.json is no path from the root: the settings file is kept where a full path says");
    // Nor one that goes through `..` (the command line has tidied such a path; the store is asked here). Where it
    // leads is known only once the directories on its way are made, and by then the file it leads to would be
    // written over unread, a stranger's or the data home's own. Nothing is made for it.
    let theirs = format!("{}/theirs.json", s.kh);
    std::fs::write(&theirs, "{\"max_agents\": 9}").unwrap();
    for back in [format!("{}/gone/../theirs.json", s.kh), format!("{}/gone/../settings.json", s.kh)] {
        assert_eq!(s.keep_settings_at(&back).unwrap_err().to_string(), format!("{back} goes through `..`: name the file by the path that leads straight to it"));
    }
    assert_eq!((whole(&s), std::fs::read_to_string(&theirs).unwrap().as_str(), std::path::Path::new(&format!("{}/gone", s.kh)).exists()), (as_it_was.clone(), "{\"max_agents\": 9}", false));
    std::fs::remove_file(&theirs).unwrap();
    // a place whose directory cannot be made (a file is in the way)
    let under = format!("{}/kfk.db/kfk/settings.json", s.kh);
    let got = s.keep_settings_at(&under).unwrap_err().to_string();
    assert!(got.starts_with(&format!("{under} cannot be written: ")), "{got}");
    assert_eq!(whole(&s), as_it_was);
    // The link cannot be made (something is in the way of the name it is made under): the data home's file is
    // still its own, and the file that was written at the place is taken away again, so that it is not met as a
    // stranger's later. Asked again, the file is moved.
    let conf = format!("{}/conf/settings.json", s.kh);
    let in_the_way = format!("{path}.{}.link", std::process::id());
    std::fs::create_dir(&in_the_way).unwrap();
    let got = s.keep_settings_at(&conf).unwrap_err().to_string();
    assert!(got.starts_with(&format!("{path} cannot be made a link to {conf}: ")), "{got}");
    assert_eq!((whole(&s), std::path::Path::new(&conf).exists()), (as_it_was.clone(), false));
    // (a file that was there before is its owner's, and stays when the link cannot be made)
    std::fs::write(&conf, "{\"max_agents\": 3}").unwrap();
    let got = s.keep_settings_at(&conf).unwrap_err().to_string();
    assert!(got.starts_with(&format!("{path} cannot be made a link to {conf}: ")), "{got}");
    assert_eq!((whole(&s), std::fs::read_to_string(&conf).unwrap().as_str()), (as_it_was.clone(), "{\"max_agents\": 3}"));
    std::fs::remove_dir(&in_the_way).unwrap();
    assert_eq!((s.keep_settings_at(&conf).unwrap(), s.cfgi("max_agents"), kept_at(&s.kh)), (Moved::Taken, 3, Some(real(&conf))));
    // It cannot come home (the same, for the name a file is written under): the link stays, and is read.
    let in_the_way = format!("{path}.{}.new", std::process::id());
    std::fs::create_dir(&in_the_way).unwrap();
    let got = s.keep_settings_at(&path).unwrap_err().to_string();
    assert!(got.starts_with(&format!("{path} cannot be written: ")), "{got}");
    assert_eq!((kept_at(&s.kh), s.cfgi("max_agents")), (Some(real(&conf)), 3));
    std::fs::remove_dir(&in_the_way).unwrap();
    // a link that leads nowhere is the error it always is, and is not moved
    std::fs::remove_file(&conf).unwrap();
    assert_eq!(kept_at(&s.kh), None);
    let got = s.keep_settings_at(&format!("{}/third.json", s.kh)).unwrap_err().to_string();
    assert!(got.contains("that leads nowhere"), "{got}");
}

#[test]
fn the_data_homes_own_file_is_told_by_which_file_it_is_and_never_made_a_link_to_itself() {
    let s = temp();
    s.set_cfg("max_agents", "3").unwrap();
    let path = settings_path(&s.kh);
    let whole = |s: &Store| (std::fs::symlink_metadata(settings_path(&s.kh)).unwrap().file_type().is_file(), file(s), s.cfgi("max_agents"));
    let as_it_was = (true, "{\n  \"max_agents\": 3\n}\n".to_string(), 3);
    // The data home's own file has more than one name: with a step in it that leads nowhere, and through a link
    // to the data home. Each of them is that file, and there is nothing to do.
    let alias = format!("{}-alias", s.kh);
    std::os::unix::fs::symlink(&s.kh, &alias).unwrap();
    for name in [format!("{}/./settings.json", s.kh), format!("{alias}/settings.json")] {
        assert_eq!((s.keep_settings_at(&name).unwrap(), whole(&s)), (Moved::There, as_it_was.clone()), "{name}");
    }
    // in letters of the other case too, where the disk does not tell them apart (the default one of macOS)
    let upper = format!("{}/SETTINGS.JSON", s.kh);
    if std::fs::metadata(&upper).is_ok() {
        assert_eq!((s.keep_settings_at(&upper).unwrap(), whole(&s)), (Moved::There, as_it_was.clone()));
    }
    // A link at the place that leads back to the data home's own file, at once or through another link. Kept
    // there, the file would be a link to itself, and the only copy of the settings gone: it is refused, and
    // nothing is touched.
    let (back, chain) = (format!("{}/back.json", s.kh), format!("{}/chain.json", s.kh));
    std::os::unix::fs::symlink(&path, &back).unwrap();
    std::os::unix::fs::symlink(&back, &chain).unwrap();
    for to in [&back, &chain] {
        let refused = format!("{to} leads to {path}, the data home's own file: kept there, the file would be a link to itself. Name another file, or take away the link at {to} if there is one");
        assert_eq!((s.keep_settings_at(to).unwrap_err().to_string(), whole(&s)), (refused, as_it_was.clone()));
        assert!(std::fs::symlink_metadata(to).unwrap().file_type().is_symlink());
    }
    // A second name of the file in its own directory (a hard link beside it) agrees with it in every number, as
    // the file's own name in other letters does, and to kfk the two are not one file: what is written from then on
    // would not reach the second name. kfk says that it cannot tell, and does nothing; the same for a link that
    // leads to such a name, and, while the file has a second name, for its own name in other letters.
    let (beside, via) = (format!("{}/beside.json", s.kh), format!("{}/via.json", s.kh));
    std::fs::hard_link(&path, &beside).unwrap();
    std::os::unix::fs::symlink(&beside, &via).unwrap();
    let two = |to: &str| format!("{to} and {path} are one file under two names (a hard link beside it, or the same name in other letters), and kfk cannot tell which: name another file");
    assert_eq!((s.keep_settings_at(&beside).unwrap_err().to_string(), whole(&s)), (two(&beside), as_it_was.clone()));
    let another = format!("{via} leads to another name of {path}, the data home's own file (a hard link beside it, or the same name in other letters), and kfk cannot tell which: name another file");
    assert_eq!((s.keep_settings_at(&via).unwrap_err().to_string(), whole(&s)), (another, as_it_was.clone()));
    if std::fs::metadata(&upper).is_ok() {
        assert_eq!((s.keep_settings_at(&upper).unwrap_err().to_string(), whole(&s)), (two(&upper), as_it_was.clone()));
    }
    assert!(std::fs::symlink_metadata(&via).unwrap().file_type().is_symlink() && std::fs::read_to_string(&beside).unwrap() == as_it_was.1);
    std::fs::remove_file(&via).unwrap();
    std::fs::remove_file(&beside).unwrap();
    assert_eq!(settings_in(&s.kh), vec!["settings.json".to_string()]);
    // A second name of the same contents in another directory (a hard link) is another file: kfk writes a file by
    // putting a new one in its place, which the second name does not follow. It is a file that is there already,
    // and it is taken, as any file that says the same is; nothing is lost, and the link leads to it.
    let hard = temp();
    hard.set_cfg("max_agents", "6").unwrap();
    let second = format!("{}/second/settings.json", hard.kh);
    std::fs::create_dir(format!("{}/second", hard.kh)).unwrap();
    std::fs::hard_link(settings_path(&hard.kh), &second).unwrap();
    assert_eq!((hard.keep_settings_at(&second).unwrap(), kept_at(&hard.kh), hard.cfgi("max_agents")), (Moved::Taken, Some(real(&second)), 6));
    // (and a second name of the file that the settings are kept in is not that file: the link is left as it is)
    let third = format!("{}/third.json", hard.kh);
    std::fs::hard_link(&second, &third).unwrap();
    assert_eq!(hard.keep_settings_at(&third).unwrap(), Moved::Elsewhere(real(&second)));
    // (nor is a second name beside it known to be that file)
    let fourth = format!("{}/second/fourth.json", hard.kh);
    std::fs::hard_link(&second, &fourth).unwrap();
    assert_eq!((hard.keep_settings_at(&fourth).unwrap(), std::fs::read_link(settings_path(&hard.kh)).unwrap().to_str()), (Moved::Elsewhere(real(&second)), Some(second.as_str())));
    // A data home that has no file yet has nothing to be told by. Its own file is then told from where the two
    // directories really are: by its own name, and through a link to the data home. There is nothing to do, and
    // nothing is made.
    let bare = temp();
    let _ = std::fs::remove_file(settings_path(&bare.kh));
    let gone = |name: &str| std::fs::symlink_metadata(name).is_err();
    let bare_alias = format!("{}-alias", bare.kh);
    std::os::unix::fs::symlink(&bare.kh, &bare_alias).unwrap();
    for name in [settings_path(&bare.kh), format!("{bare_alias}/settings.json")] {
        assert_eq!((bare.keep_settings_at(&name).unwrap(), gone(&settings_path(&bare.kh))), (Moved::There, true), "{name}");
    }
    // In letters of the other case its name is another file where the disk tells them apart, and the settings are
    // kept there. Where the disk does not, what kfk wrote there turns out to be the data home's own file: it is
    // taken away again, so that the data home has no file, as before, and kfk says why nothing is moved.
    let upper = format!("{}/SETTINGS.JSON", bare.kh);
    let folds = std::fs::metadata(format!("{}/KFK.DB", bare.kh)).is_ok();
    match bare.keep_settings_at(&upper).map_err(|e| e.to_string()) {
        Err(got) => {
            let refused = format!("{upper} leads to {}, the data home's own file: kept there, the file would be a link to itself. Name another file, or take away the link at {upper} if there is one", settings_path(&bare.kh));
            assert_eq!((got, folds, gone(&upper), gone(&settings_path(&bare.kh))), (refused, true, true, true));
        }
        moved => assert_eq!((moved, folds, kept_at(&bare.kh)), (Ok(Moved::Moved), false, Some(real(&upper)))),
    }
    // With the settings kept elsewhere, the place they are kept in has more than one name as well, and a link
    // to it is one of them: there is nothing to do, and the link in the data home is left as it is.
    let conf = format!("{}/conf/settings.json", s.kh);
    assert_eq!(s.keep_settings_at(&conf).unwrap(), Moved::Moved);
    let led = format!("{}/led.json", s.kh);
    std::os::unix::fs::symlink(&conf, &led).unwrap();
    assert_eq!((s.keep_settings_at(&led).unwrap(), std::fs::read_link(&path).unwrap().to_str(), s.cfgi("max_agents")), (Moved::There, Some(conf.as_str()), 3));
    // and the data home's own name, by another road, still brings the file home
    assert_eq!(s.keep_settings_at(&format!("{alias}/settings.json")).unwrap(), Moved::Home(real(&conf)));
    assert_eq!(whole(&s), as_it_was);
}

#[test]
fn a_link_at_the_place_is_a_file_that_is_there_and_a_data_home_without_a_file_is_kept_there_too() {
    // A link there that leads to another file: what it leads to is taken where it says the same, and the link
    // stays a link.
    let s = temp();
    s.set_cfg("max_agents", "3").unwrap();
    let (dotfiles, via) = (format!("{}/dotfiles.json", s.kh), format!("{}/via.json", s.kh));
    std::fs::write(&dotfiles, "{\"max_agents\": 3}").unwrap();
    std::os::unix::fs::symlink(&dotfiles, &via).unwrap();
    assert_eq!((s.keep_settings_at(&via).unwrap(), kept_at(&s.kh), s.cfgi("max_agents")), (Moved::Taken, Some(real(&dotfiles)), 3));
    assert!(std::fs::symlink_metadata(&via).unwrap().file_type().is_symlink());
    assert_eq!((std::fs::read_to_string(&dotfiles).unwrap().as_str(), std::fs::read_link(settings_path(&s.kh)).unwrap().to_str()), ("{\"max_agents\": 3}", Some(via.as_str())));
    // One that leads nowhere is not written over: kfk says what it is, and it stays as it is.
    let other = temp();
    other.set_cfg("max_agents", "4").unwrap();
    let (gone, nowhere) = (format!("{}/gone.json", other.kh), format!("{}/nowhere.json", other.kh));
    std::os::unix::fs::symlink(&gone, &nowhere).unwrap();
    assert_eq!(other.keep_settings_at(&nowhere).unwrap_err().to_string(), format!("{nowhere} is a link to {gone} that leads nowhere: take it away, or name another file"));
    assert_eq!((std::fs::read_link(&nowhere).unwrap().to_str(), std::path::Path::new(&gone).exists(), file(&other).as_str()), (Some(gone.as_str()), false, "{\n  \"max_agents\": 4\n}\n"));
    // A data home whose file was moved away has set nothing. Its settings are kept elsewhere all the same: in
    // a new file that names nothing, or in the file that is there.
    let bare = temp();
    let _ = std::fs::remove_file(settings_path(&bare.kh));
    let conf = format!("{}/conf/settings.json", bare.kh);
    assert_eq!((bare.keep_settings_at(&conf).unwrap(), std::fs::read_to_string(&conf).unwrap().as_str(), kept_at(&bare.kh)), (Moved::Moved, "{}\n", Some(real(&conf))));
    let taken = temp();
    let _ = std::fs::remove_file(settings_path(&taken.kh));
    let theirs = format!("{}/theirs.json", taken.kh);
    std::fs::write(&theirs, "{\"max_agents\": 6}").unwrap();
    assert_eq!((taken.keep_settings_at(&theirs).unwrap(), taken.cfgi("max_agents"), kept_at(&taken.kh)), (Moved::Taken, 6, Some(real(&theirs))));
}

#[test]
fn the_file_is_not_moved_while_another_kfk_of_the_data_home_writes() {
    let s = temp();
    s.set_cfg("max_agents", "3").unwrap();
    let (kh, path, conf) = (s.kh.clone(), settings_path(&s.kh), format!("{}/conf/settings.json", s.kh));
    // The kfk that moves the file has the store open before the other takes it: opening a store writes to it,
    // and would wait for that. What waits below is the move itself.
    let mover = Store::open(&kh).unwrap();
    // a second hand has the store, as a kfk that is setting something has it
    let holder = rusqlite::Connection::open(format!("{kh}/kfk.db")).unwrap();
    holder.execute_batch("begin immediate").unwrap();
    let to = conf.clone();
    let moves = std::thread::spawn(move || mover.keep_settings_at(&to).map_err(|e| e.to_string()));
    std::thread::sleep(std::time::Duration::from_millis(300));
    // nothing is moved meanwhile: no file there, and the data home's file is its own
    assert!(!std::path::Path::new(&conf).exists() && std::fs::symlink_metadata(&path).unwrap().file_type().is_file());
    holder.execute_batch("commit").unwrap();
    assert_eq!((moves.join().unwrap(), std::fs::read_link(&path).unwrap().to_str(), s.cfgi("max_agents")), (Ok(Moved::Moved), Some(conf.as_str()), 3));
}

#[test]
fn the_last_note_of_every_ticket_is_read_at_once() {
    let s = temp();
    assert!(s.noted().unwrap().is_empty());
    s.event(Some(7), "note", "first");
    s.event(Some(7), "note", "second");
    s.event(Some(8), "requeued", "not a note");
    s.event(None, "note", "on no ticket");
    s.event(Some(9), "note", "on another ticket");
    // each event gets a time of its own, in the order they were written
    s.c.execute("update events set ts=id*10", []).unwrap();
    let first = s.c.query_row("select min(id) from events where kind='note'", [], |r| r.get::<_, f64>(0)).unwrap() * 10.0;
    assert_eq!(s.noted().unwrap().into_iter().collect::<Vec<_>>(), [(7, first + 10.0), (9, first + 40.0)]);
}
