mod common;
use common::*;

#[test]
fn a_trouble_is_due_once_it_has_lasted_and_is_said_once_while_it_lasts() {
    let s = temp();
    let seen = |t: f64| s.notice_seen("node:o3", t, 180.0).unwrap();
    // a round every 30 seconds from `from` to `to`, each of which sees the trouble: whether it was due in any
    let lasts = |from: f64, to: f64| {
        let (mut due, mut t) = (false, from);
        while t <= to {
            due |= seen(t);
            t += 30.0;
        }
        due
    };
    // seen for the first time, it has not lasted yet; nor in the rounds after, until three minutes are over
    assert!(!lasts(1000.0, 1170.0));
    assert_eq!(s.notice("node:o3").unwrap(), Some(Notice { what: "node:o3".into(), since: 1000.0, seen: 1150.0, sent: None, tried: None }));
    assert!(seen(1180.0));
    // What could not be said is due again, and tried again no sooner than five minutes after the last try.
    s.notice_tried("node:o3", 1180.0).unwrap();
    assert!(!lasts(1210.0, 1479.0) && seen(1480.0));
    // Once it was said it is not said again, however long it lasts.
    s.notice_tried("node:o3", 1480.0).unwrap();
    s.notice_sent("node:o3", 1480.0).unwrap();
    assert!(!lasts(1510.0, 8680.0));
    assert_eq!(s.notice("node:o3").unwrap().map(|n| (n.since, n.seen, n.sent, n.tried)), Some((1000.0, 8680.0, Some(1480.0), Some(1480.0))));
    // A trouble that no round has seen for ten minutes has ended: seen again it is a new one, which has to last
    // again before it is said.
    let again = 8680.0 + 601.0;
    assert!(!lasts(again, again + 179.0) && seen(again + 180.0));
    assert_eq!(s.notice("node:o3").unwrap().map(|n| n.since), Some(again));
    // One that comes back within the hour after it was said is not said again before that hour is over.
    let said = again + 180.0;
    s.notice_sent("node:o3", said).unwrap();
    assert!(!lasts(said + 700.0, said + 3599.0) && seen(said + 3600.0));
    assert_eq!(s.notice("node:o3").unwrap().map(|n| n.since), Some(said + 700.0));
    // each trouble by itself, and one that need not last is due at once
    assert!(s.notice_seen("fleet", 5.0, 0.0).unwrap() && s.notice("limit").unwrap().is_none());
}
