mod common;
use common::*;

#[test]
fn config_defaults_and_overrides() {
    let s = temp();
    assert_eq!(s.cfgi("max_agents"), 8);
    s.set_cfg("max_agents", "3").unwrap();
    assert_eq!(s.cfg("max_agents"), "3");
    assert!(s.set_cfg("nope", "1").is_err());
    assert_eq!(s.cfg("nope"), "");
    let again = Store::open(&s.kh).unwrap();
    assert_eq!(again.cfgi("max_agents"), 3);
}

#[test]
fn a_value_set_under_a_renamed_key_is_kept() {
    let s = temp();
    s.c.execute("insert into config(k,v) values('mizan_every','5')", []).unwrap();
    let again = Store::open(&s.kh).unwrap();
    assert_eq!(again.cfgi("diwan_every"), 5);
    assert_eq!(again.c.query_row("select count(*) from config where k='mizan_every'", [], |r| r.get::<_, i64>(0)).unwrap(), 0);
}
