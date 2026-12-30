//! how full the accounts' usage limits were, as it is kept hour by hour
use kfk_store::{LimitHour, Store};
use kfk_usage::{Said, Win, Wins};

const WEEK: f64 = 7.0 * 86400.0;

fn win(util: f64, reset: f64) -> Win {
    Win { util: Some(util), reset: Some(reset), status: Some("allowed".into()) }
}
fn wins(of: &[(&str, Win)]) -> Wins {
    of.iter().map(|(name, w)| (name.to_string(), w.clone())).collect()
}
fn hour(at: f64) -> i64 {
    (at / 3600.0) as i64
}
fn kept(s: &Store, win: &str) -> Vec<LimitHour> {
    s.limit_hours(win, 0).unwrap()
}

#[test]
fn an_hour_keeps_the_highest_and_the_last_reading_of_each_limit() {
    let s = Store::temp();
    s.put_account(1, "a@b", "").unwrap();
    let (at, end) = (1_000_000.0 * 3600.0, 1_000_100.0 * 3600.0);
    for (minute, util) in [(1.0, 40.0), (20.0, 90.0), (50.0, 3.0)] {
        s.note_limits(1, &wins(&[("five_hour", win(util, end)), ("seven_day", win(60.0, end + WEEK))]), "opus", at + minute * 60.0).unwrap();
    }
    s.note_limits(1, &wins(&[("five_hour", win(7.0, end))]), "opus", at + 3600.0).unwrap();
    let line = |hour, high, last| LimitHour { slot: 1, hour, high, last, resets: Some(end) };
    assert_eq!(kept(&s, "five_hour"), [line(1_000_000, 90.0, 3.0), line(1_000_001, 7.0, 7.0)]);
    assert_eq!(kept(&s, "seven_day").len(), 1);
    // from an hour on, with the last one before it: by that is known how full the account was until it says so again
    assert_eq!(s.limit_hours("five_hour", 1_000_001).unwrap().len(), 2);
    assert_eq!(s.limit_hours("five_hour", 1_000_002).unwrap(), [line(1_000_001, 7.0, 7.0)]);
}

#[test]
fn a_limit_that_refused_is_full_and_what_says_nothing_of_one_is_not_kept() {
    let s = Store::temp();
    s.put_account(1, "a@b", "").unwrap();
    let at = 1_000_000.0 * 3600.0;
    let refused = Win { util: Some(98.0), reset: None, status: Some("rejected".into()) };
    let silent = Win { util: None, reset: Some(at + 60.0), status: Some("allowed".into()) };
    let over = win(80.0, at - 1.0); // (this one has begun anew since it was read)
    s.note_limits(1, &wins(&[("seven_day", refused), ("five_hour", silent), ("seven_day_opus", over), ("blocked", win(100.0, at + 60.0))]), "opus", at).unwrap();
    assert_eq!(kept(&s, "seven_day"), [LimitHour { slot: 1, hour: 1_000_000, high: 100.0, last: 100.0, resets: None }]);
    assert_eq!(s.c.query_row("select count(*) from limits", [], |r| r.get::<_, i64>(0)).unwrap(), 1);
}

/// Whatever puts windows on the record of an account keeps them for the past too: what a session or an agent said, and
/// what an account answered when it was asked.
#[test]
fn what_goes_on_the_record_of_an_account_is_kept_with_its_hour() {
    let s = Store::temp();
    s.put_account(1, "a@b", "").unwrap();
    s.put_account(2, "c@d", "").unwrap();
    let now = kfk_util::now();
    let said = |util: f64| wins(&[("five_hour", win(util, now + 3600.0)), ("seven_day_overage", win(util, now + WEEK))]);
    s.record_windows(1, &said(30.0), "fable").unwrap();
    s.record_probe(2, "opus", Said::Ok, &said(50.0)).unwrap();
    s.record_probe(2, "opus", Said::Failed, &said(99.0)).unwrap(); // (it did not answer: it said nothing of its limits)
    s.record_windows(3, &said(70.0), "opus").unwrap(); // (no account is in that slot)
    let last: Vec<(i64, f64)> = kept(&s, "five_hour").iter().map(|h| (h.slot, h.last)).collect();
    assert_eq!(last, [(1, 30.0), (2, 50.0)]);
    assert!(kept(&s, "five_hour").iter().all(|h| (hour(now)..=hour(now) + 1).contains(&h.hour)));
    // a limit of one model family is kept under that family
    assert_eq!((kept(&s, "seven_day_overage@fable").len(), kept(&s, "seven_day_overage@opus").len()), (1, 1));
}

/// What was read of an account says nothing of the one that takes its slot, and nothing of a slot that is empty.
#[test]
fn a_new_sign_in_and_a_removal_end_what_was_known() {
    let s = Store::temp();
    let now = kfk_util::now();
    for slot in [1, 2, 3] {
        s.put_account(slot, "a@b", "").unwrap();
        s.record_windows(slot, &wins(&[("seven_day", win(80.0, now + WEEK))]), "opus").unwrap();
    }
    s.put_account(1, "c@d", "").unwrap();
    s.del_account(2).unwrap();
    let ends: Vec<bool> = kept(&s, "seven_day").iter().map(|h| h.resets.unwrap() <= kfk_util::now()).collect();
    assert_eq!(ends, [true, true, false]);
}
