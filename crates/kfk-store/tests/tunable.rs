//! the list of number settings that a page shows holds every one of them, once, with its default
use kfk_store::tunable::{default_of, goes_by, Group, AT_LEAST_ONE, GROUPS, TUNABLES};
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
fn kfk_goes_by_no_less_than_one_of_a_time_limit_a_pause_between_checks_and_the_wait_between_rounds() {
    let of = |key: &str, n: i64| goes_by(TUNABLES.iter().find(|t| t.key == key).unwrap_or_else(|| panic!("{key} is not listed")), n);
    // the four whose readers put 1 under the number that is written
    assert_eq!(AT_LEAST_ONE, ["timeout_s", "check_timeout_s", "check_retry_s", "diwan_every"]);
    for key in AT_LEAST_ONE {
        assert_eq!((of(key, -5), of(key, 0), of(key, 1), of(key, 90)), (1, 1, 1, 90), "{key}");
    }
    // every other setting is gone by as it is written, nothing and less than nothing too
    for t in TUNABLES.iter().filter(|t| !AT_LEAST_ONE.contains(&t.key)) {
        assert_eq!((goes_by(t, -5), goes_by(t, 0), goes_by(t, 7)), (-5, 0, 7), "{}", t.key);
    }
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
