//! who an event is written down as doing. One test in its own file: it changes the process's environment, and the
//! suite itself is run by a seat (KFK_SEAT set) as often as by the owner (not set), so neither case may be left to
//! the caller's environment.
use kfk_store::Store;

#[test]
fn an_event_names_the_seat_that_did_it_and_the_owner_when_there_is_none() {
    let s = Store::temp();
    std::env::set_var("KFK_SEAT", "o7");
    s.event(None, "note", "from a seat");
    std::env::remove_var("KFK_SEAT");
    s.event(None, "note", "from a shell");
    let who: Vec<(String, String)> = s.events(None, &["note"], 9).unwrap().into_iter().map(|e| (e.1, e.3)).collect();
    assert_eq!(who, [("o7".to_string(), "from a seat".to_string()), ("owner".to_string(), "from a shell".to_string())]);
}
