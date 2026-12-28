//! the list of number settings that a page shows holds every one of them, once, with its default
use kfk_store::tunable::{default_of, goes_by, Group, GROUPS, LEAST, TUNABLES};
use kfk_store::{Store, DEFAULTS};
use std::collections::BTreeSet;

#[test]
fn every_number_setting_but_the_port_is_listed_once_under_a_heading() {
    // a setting is a number where its default is one (`settings::value_of` tells the kind the same way)
    let numbers: BTreeSet<&str> = DEFAULTS.iter().filter(|d| d.1.parse::<f64>().is_ok()).map(|d| d.0).collect();
    let listed: Vec<&str> = TUNABLES.iter().map(|t| t.key).collect();
    assert_eq!(listed.iter().copied().collect::<BTreeSet<_>>().len(), listed.len(), "a key is listed twice");
    let mut expected = numbers.clone();
    assert!(expected.remove("pg_port"), "pg_port is a number, and names a socket");
    assert_eq!(listed.iter().copied().collect::<BTreeSet<_>>(), expected, "a number setting is not listed, or a listed key is no number setting");
    // each has the default that kfk goes by, a whole number that is not below nothing
    for t in TUNABLES {
        let d = default_of(t);
        assert_eq!(Some(d), DEFAULTS.iter().find(|x| x.0 == t.key).map(|x| x.1), "{}", t.key);
        assert!(d.parse::<u64>().is_ok(), "{}: {d}", t.key);
    }
    // What a page may set: the default lies within it, and 0 is named beside it only where it is below the lower
    // end. No page can set a number below the least that kfk goes by for the setting (`LEAST`).
    for t in TUNABLES {
        let d = default_of(t).parse::<u64>().unwrap();
        assert!(t.from <= d && d <= t.to && (!t.zero || t.from > 0), "{}: {} to {}, default {d}", t.key, t.from, t.to);
        for n in [t.from as i64, t.to as i64].into_iter().chain(t.zero.then_some(0)) {
            assert_eq!(goes_by(t.key, n), n, "{} at {n}", t.key);
        }
    }
    // the switch that lets a page change them is no number: no page can turn itself on
    assert_eq!(DEFAULTS.iter().find(|d| d.0 == "web_settings").map(|d| d.1), Some("off"));
    // the headings: each once, each with settings under it, and the settings of one heading stand together
    assert_eq!(GROUPS.iter().map(|g| format!("{g:?}")).collect::<BTreeSet<_>>().len(), GROUPS.len());
    let order: Vec<Group> = TUNABLES.iter().map(|t| t.group).fold(Vec::new(), |mut seen, g| {
        if seen.last() != Some(&g) {
            seen.push(g);
        }
        seen
    });
    assert_eq!(order, GROUPS);
}

#[test]
fn kfk_goes_by_no_less_than_the_least_of_a_setting_that_has_one() {
    // a second for the two time limits, for the pause between two runs of a check and for the wait between two
    // rounds; no time for how long a check may go on saying "not yet"
    assert_eq!(LEAST, [("timeout_s", 1), ("check_timeout_s", 1), ("check_retry_s", 1), ("check_wait_s", 0), ("diwan_every", 1), ("key_run_usd", 1)]);
    for (key, least) in LEAST {
        assert!(TUNABLES.iter().any(|t| t.key == key), "{key} is not listed");
        assert_eq!((goes_by(key, -5), goes_by(key, least - 1), goes_by(key, least), goes_by(key, 90)), (least, least, least, 90), "{key}");
    }
    // goes_by leaves every other number as it is
    for t in TUNABLES.iter().filter(|t| LEAST.iter().all(|l| l.0 != t.key)) {
        assert_eq!((goes_by(t.key, -5), goes_by(t.key, 0), goes_by(t.key, 7)), (-5, 0, 7), "{}", t.key);
    }
    // the store answers of what the file says: its whole part, and no less than the least
    let s = Store::temp();
    for (key, value, n) in [("check_retry_s", "0.5", 1), ("check_wait_s", "-5", 0), ("diwan_every", "0", 1), ("timeout_s", "90.5", 90), ("max_agents", "-1.5", -1)] {
        s.set_cfg(key, value).unwrap();
        assert_eq!(s.goes_by(key), n, "{key} at {value}");
    }
    assert_eq!((s.goes_by("check_timeout_s"), s.goes_by("no_such_key")), (900, 0));
}

#[test]
fn a_setting_is_set_where_the_file_names_it_also_at_its_default() {
    let s = Store::temp();
    assert!(!s.is_set("max_agents") && s.cfg("max_agents") == "8");
    // named at the default: set all the same, since a later default would not move it
    s.set_cfg("max_agents", "8").unwrap();
    assert!(s.is_set("max_agents") && !s.is_set("timeout_s"));
    // the file is looked at again each time: written by another kfk, or by hand
    std::fs::write(kfk_store::settings::settings_path(&s.kh), r#"{"timeout_s": 900}"#).unwrap();
    assert!(s.is_set("timeout_s") && !s.is_set("max_agents"));
    s.unset_cfg("timeout_s").unwrap();
    assert!(!s.is_set("timeout_s") && !s.is_set("no_such_key"));
}
