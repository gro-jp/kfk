mod common;
use common::*;

#[test]
fn a_trouble_is_due_once_it_has_lasted_and_is_said_once_while_it_lasts() {
    let s = temp();
    // a round at `t` that sees the trouble, or does not: whether it is due
    let round = |sees: bool, t: f64| s.notices_seen(if sees { &["node:o3"] } else { &[] }, t, 180.0).unwrap() == ["node:o3"];
    // a round every 30 seconds from `from` to `to`, each of which sees the trouble: whether it was due in any
    let lasts = |from: f64, to: f64| {
        let (mut due, mut t) = (false, from);
        while t <= to {
            due |= round(true, t);
            t += 30.0;
        }
        due
    };
    let on_record = || s.notice("node:o3").unwrap().map(|n| (n.since, n.seen, n.sent, n.tried));
    // seen for the first time, it has not lasted yet; nor in the rounds after, until three minutes are over
    assert!(!round(false, 970.0) && on_record().is_none() && !lasts(1000.0, 1170.0));
    assert_eq!(s.notice("node:o3").unwrap(), Some(Notice { what: "node:o3".into(), since: Some(1000.0), seen: 1150.0, sent: None, tried: None }));
    assert!(round(true, 1180.0));
    // What could not be said is due again, and tried again no sooner than five minutes after the last try.
    s.notice_tried("node:o3", 1180.0).unwrap();
    assert!(!lasts(1210.0, 1479.0) && round(true, 1480.0));
    // Once it was said it is not said again, however long it lasts.
    s.notice_tried("node:o3", 1480.0).unwrap();
    s.notice_sent("node:o3", 1480.0).unwrap();
    assert!(!lasts(1510.0, 8680.0));
    assert_eq!(on_record(), Some((Some(1000.0), 8680.0, Some(1480.0), Some(1480.0))));
    // A trouble that a round does not see has ended. Seen again it is a new one, which has to last again before
    // it is said: two short sightings are not one long trouble.
    assert!(!round(false, 8710.0));
    assert_eq!(on_record(), Some((None, 8680.0, Some(1480.0), Some(1480.0))));
    assert!(!lasts(8740.0, 8900.0) && !round(false, 8920.0) && !lasts(8950.0, 9100.0) && round(true, 9130.0));
    assert_eq!(on_record().map(|n| n.0), Some(Some(8950.0)));
    // One that comes back within the hour after it was said is not said again before that hour is over.
    s.notice_sent("node:o3", 9130.0).unwrap();
    assert!(!round(false, 9160.0) && !lasts(9190.0, 9130.0 + 3599.0) && round(true, 9130.0 + 3600.0));
    s.notice_sent("node:o3", 9130.0 + 3600.0).unwrap();
    // One that no round looked at for ten minutes has ended too (diwan was stopped): the first round after that
    // does not find a trouble that has lasted all the while.
    let back = 9130.0 + 3600.0 + 7200.0;
    assert!(!lasts(back, back + 170.0) && on_record().map(|n| n.0) == Some(Some(back)));
    let later = back + 170.0 + NOTICE_GAP_S + 1.0;
    assert!(!round(true, later) && on_record().map(|n| n.0) == Some(Some(later)) && !lasts(later + 30.0, later + 150.0) && round(true, later + 180.0));
    s.notice_sent("node:o3", later + 180.0).unwrap();
    // each trouble by itself, and one that need not last is due at once
    assert_eq!(s.notices_seen(&["fleet", "node:o3", "limit"], later + 210.0, 0.0).unwrap(), ["fleet", "limit"]);
    assert_eq!(s.notice("limit").unwrap().map(|n| n.since), Some(Some(later + 210.0)));
}

/// A round to which tmux gave no answer could not see whether anything else had ended: what was wrong before goes on, and
/// is due when it would have been. It ends once nobody has looked for long. A round that tmux answered did look, also
/// where one node is out of its sight.
#[test]
fn a_round_that_could_not_look_ends_no_trouble() {
    let s = Store::temp();
    let round = |found: &[&str], t: f64| s.notices_seen(found, t, 180.0).unwrap();
    assert!(round(&["node:o3"], 1000.0).is_empty());
    assert!(round(&["silent"], 1060.0).is_empty());
    assert_eq!(round(&["node:o3"], 1190.0), ["node:o3"]);
    assert!(round(&["silent"], 1200.0).is_empty(), "the silence itself is a trouble like any: it had ended meanwhile");
    assert_eq!(round(&["silent"], 1390.0), ["silent"]);
    assert!(round(&["limit"], 2000.0).is_empty() && round(&["silent"], 2050.0).is_empty() && round(&["limit"], 2700.0).is_empty(), "too long ago");
    assert!(round(&["tmux", "node:o4"], 5000.0).is_empty() && round(&["tmux"], 5100.0).is_empty());
    assert_eq!(round(&["tmux", "node:o4"], 5200.0), ["tmux"], "o4 was well in between");
}
