use kfk_spend::*;

fn line(ts: &str, mid: &str, u: [i64; 4]) -> String {
    format!(r#"{{"type":"assistant","timestamp":"{ts}","message":{{"id":"{mid}","usage":{{"input_tokens":{},"cache_creation_input_tokens":{},"cache_read_input_tokens":{},"output_tokens":{}}}}}}}"#, u[0], u[1], u[2], u[3])
}

#[test]
fn only_assistant_lines_with_usage_count() {
    assert!(usage_of("not json").is_none());
    assert!(usage_of(r#"{"type":"user","timestamp":"2026-11-22T10:00:00Z"}"#).is_none());
    assert!(usage_of(r#"{"timestamp":"2026-11-22T10:00:00Z"}"#).is_none());
    assert!(usage_of(r#"{"type":"assistant","timestamp":"2026-11-22T10:00:00Z"}"#).is_none());
    assert!(usage_of(r#"{"type":"assistant","timestamp":"2026-11-22T10:00:00Z","message":{"id":"m"}}"#).is_none());
    assert!(usage_of(r#"{"type":"assistant","message":{"id":"m","usage":{}}}"#).is_none());
    assert!(usage_of(r#"{"type":"assistant","timestamp":"yesterday","message":{"id":"m","usage":{}}}"#).is_none());
    assert!(usage_of(r#"{"type":"assistant","timestamp":"2026-11-22T10:00:00Z","message":{"usage":{}}}"#).is_none());
    let (hour, mid, u) = usage_of(&line("1970-01-01T02:30:00.000Z", "m1", [1, 2, 3, 4])).unwrap();
    assert_eq!((hour, mid.as_str(), u), (2, "m1", [1, 2, 3, 4]));
    assert_eq!(usage_of(r#"{"type":"assistant","timestamp":"1970-01-01T00:00:00Z","message":{"id":"m","usage":{}}}"#).unwrap().2, [0; 4]);
}

#[test]
fn a_repeated_message_counts_once_at_its_latest_usage() {
    let text = [line("1970-01-01T01:00:00Z", "a", [10, 0, 100, 1]), line("1970-01-01T01:00:01Z", "a", [10, 0, 100, 7]), line("1970-01-01T01:59:00Z", "b", [5, 5, 5, 5]), "noise".into(), line("1970-01-01T02:00:00Z", "c", [1, 1, 1, 1])].join("\n");
    let mut last = Last::default();
    let b = fold(&text, &mut last);
    assert_eq!(b, vec![Bucket { hour: 1, u: [15, 5, 105, 12], turns: 2 }, Bucket { hour: 2, u: [1, 1, 1, 1], turns: 1 }]);
    assert_eq!(last, Last { mid: "c".into(), u: [1, 1, 1, 1], before: vec![("a".into(), [10, 0, 100, 7]), ("b".into(), [5, 5, 5, 5])] });
}

#[test]
fn the_cursor_carries_a_message_across_chunks() {
    let mut last = Last::default();
    assert_eq!(fold(&line("1970-01-01T01:00:00Z", "a", [10, 0, 0, 1]), &mut last)[0].u, [10, 0, 0, 1]);
    let b = fold(&line("1970-01-01T01:00:02Z", "a", [10, 0, 0, 9]), &mut last);
    assert_eq!(b, vec![Bucket { hour: 1, u: [0, 0, 0, 8], turns: 0 }]);
    assert!(fold("", &mut last).is_empty());
}

/// The lines of two messages can come between each other: each counts once, at its latest usage, also across chunks;
/// and what kfk before v0.0.12 kept between rounds is read as it was.
#[test]
fn interleaved_messages_count_once() {
    let at = |mid: &str, u| line("1970-01-01T01:00:00Z", mid, u);
    let mut last = Last::default();
    let b = fold(&[at("m1", [0, 0, 100, 2]), at("m2", [0, 0, 100, 3]), at("m1", [0, 0, 100, 9])].join("\n"), &mut last);
    assert_eq!(b, vec![Bucket { hour: 1, u: [0, 0, 200, 12], turns: 2 }]);
    assert_eq!(fold(&at("m2", [0, 0, 100, 5]), &mut last)[0], Bucket { hour: 1, u: [0, 0, 0, 2], turns: 0 });
    // and again, back and forth: each still counts once, at its latest usage
    let b = fold(&[at("m1", [0, 0, 100, 11]), at("m2", [0, 0, 100, 6]), at("m1", [0, 0, 100, 12])].join("\n"), &mut last);
    assert_eq!(b, vec![Bucket { hour: 1, u: [0, 0, 0, 4], turns: 0 }]);
    let mut old: Last = serde_json::from_str(r#"{"mid":"m1","u":[0,0,100,9]}"#).unwrap();
    assert_eq!(fold(&at("m1", [0, 0, 100, 10]), &mut old)[0].u, [0, 0, 0, 1]);
    // only so many are kept: one seen long before counts again
    let many: Vec<String> = (0..40).map(|n| at(&format!("x{n}"), [1, 0, 0, 0])).collect();
    let mut last = Last::default();
    fold(&many.join("\n"), &mut last);
    assert_eq!((last.before.len(), last.before[0].0.as_str()), (32, "x7"));
    assert_eq!(fold(&at("x0", [1, 0, 0, 0]), &mut last)[0].turns, 1);
}
