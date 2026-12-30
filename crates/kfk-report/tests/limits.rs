//! the accounts' usage limits along time, from the readings that are kept
use kfk_report::{limits, Used};
use kfk_store::Store;
use kfk_usage::{Win, Wins, LOGIN};

const HOUR: f64 = 3600.0;
/// three columns of two hours, the first of them half an hour longer (as where a day begins in the middle of an hour);
/// now is a quarter past the hour with which the last column's second one begins
const FIRST: f64 = 400_000.0 * HOUR; // (long ago: what is removed ends now, by the clock)
const NOW: f64 = FIRST + 5.25 * HOUR;
fn starts() -> [f64; 3] {
    [FIRST - 0.5 * HOUR, FIRST + 2.0 * HOUR, FIRST + 4.0 * HOUR]
}
/// what an account says of its weekly limit, so many hours after the first column began
fn said(s: &Store, slot: i64, hours: f64, util: f64, ends: f64) {
    noted(s, slot, "seven_day", hours, util, Some(FIRST + ends * HOUR));
}
fn noted(s: &Store, slot: i64, win: &str, hours: f64, util: f64, reset: Option<f64>) {
    let said = Wins::from([(win.to_string(), Win { util: Some(util), reset, status: None })]);
    s.note_limits(slot, &said, "opus", FIRST + hours * HOUR, false).unwrap();
}
fn used(most: f64, average: f64) -> Option<Used> {
    Some(Used { most, average })
}
fn weekly(s: &Store) -> (Vec<Option<Used>>, Option<Used>) {
    limits(s, "seven_day", &starts(), NOW).unwrap()
}

#[test]
fn nothing_read_is_nothing_known() {
    let s = Store::temp();
    s.put_account(1, "a@b", "").unwrap();
    assert_eq!(weekly(&s), (vec![None; 3], None));
}

#[test]
fn a_reading_holds_until_the_next_or_until_the_limit_begins_anew() {
    let s = Store::temp();
    s.put_account(1, "a@b", "").unwrap();
    // 40 in the second hour; up to 90 in the third, in which it begins anew; 10 in the fourth, and nothing after that
    for (hours, util, ends) in [(1.0, 40.0, 2.5), (2.2, 90.0, 2.5), (3.0, 10.0, 4.9)] {
        said(&s, 1, hours, util, ends);
    }
    // hours 1 | 2, 3 | 4, 5: 40 | 90, 10 | 10, and 0 once it has begun anew
    assert_eq!(weekly(&s), (vec![used(40.0, 40.0), used(90.0, 50.0), used(10.0, 5.0)], used(90.0, 30.0)));
    // the other limit is another matter
    assert_eq!(limits(&s, "five_hour", &starts(), NOW).unwrap().1, None);
}

#[test]
fn what_was_read_before_the_period_holds_in_it() {
    let s = Store::temp();
    s.put_account(1, "a@b", "").unwrap();
    said(&s, 1, -30.0, 100.0, -20.0);
    said(&s, 1, -3.0, 60.0, 4.0);
    assert_eq!(weekly(&s).0, [used(60.0, 60.0), used(60.0, 60.0), used(0.0, 0.0)]);
}

#[test]
fn an_idle_account_draws_the_average_down_and_one_that_is_off_does_not() {
    let s = Store::temp();
    for slot in [1, 2, 3] {
        s.put_account(slot, "a@b", "").unwrap();
    }
    said(&s, 1, 0.0, 80.0, 100.0);
    said(&s, 2, 0.0, 20.0, 2.0); // begins anew with the second column, and is not used again
    said(&s, 3, 0.0, 50.0, 2.0); // the same, but it is off by now
    s.set_off(3, true).unwrap();
    assert_eq!(weekly(&s).0, [used(80.0, 50.0), used(80.0, 40.0), used(80.0, 40.0)]);
}

#[test]
fn without_a_pool_the_saved_login_counts() {
    let s = Store::temp();
    said(&s, LOGIN, 0.0, 30.0, 2.0);
    assert_eq!(weekly(&s).0, [used(30.0, 30.0), used(0.0, 0.0), used(0.0, 0.0)]);
    s.put_account(1, "a@b", "").unwrap();
    assert_eq!(weekly(&s).0, [used(30.0, 30.0), None, None]);
    // (with none of the pool on, work goes to the login again)
    s.set_off(1, true).unwrap();
    assert_eq!(weekly(&s).0, [used(30.0, 30.0), used(0.0, 0.0), used(0.0, 0.0)]);
}

#[test]
fn a_reading_that_names_no_end_holds_no_longer_than_such_a_limit_lasts() {
    let s = Store::temp();
    for slot in [1, 2] {
        s.put_account(slot, "a@b", "").unwrap();
    }
    s.set_off(1, true).unwrap();
    for win in ["five_hour", "seven_day"] {
        noted(&s, 1, win, -3.0, 100.0, None);
    }
    // read in the hour from -3 to -2: five hours after that is 3
    assert_eq!(limits(&s, "five_hour", &starts(), NOW).unwrap().0, [used(100.0, 100.0), used(100.0, 100.0), None]);
    assert_eq!(weekly(&s).0, [used(100.0, 100.0); 3]);
}

/// A slot that was emptied and is filled again: the time between is nobody's, and draws no average down.
#[test]
fn an_empty_slot_has_not_used_nothing() {
    let s = Store::temp();
    for slot in [1, 2] {
        s.put_account(slot, "a@b", "").unwrap();
    }
    said(&s, 1, 0.0, 80.0, 100.0);
    said(&s, 2, 0.0, 20.0, 2.0);
    s.del_account(2).unwrap();
    s.put_account(2, "c@d", "").unwrap();
    assert_eq!(weekly(&s).0, [used(80.0, 50.0), used(80.0, 80.0), used(80.0, 80.0)]);
    said(&s, 2, 5.0, 0.0, 100.0);
    assert_eq!(weekly(&s).0[2], used(80.0, 160.0 / 3.0));
}

/// Where a day begins in the middle of an hour, the hour under way at midnight is the new day's.
#[test]
fn the_hour_under_way_is_in_the_last_column() {
    let s = Store::temp();
    s.put_account(1, "a@b", "").unwrap();
    said(&s, 1, 0.6, 50.0, 100.0);
    let (midnight, now) = (FIRST + 0.5 * HOUR, FIRST + 0.7 * HOUR);
    assert_eq!(limits(&s, "seven_day", &[midnight - 24.0 * HOUR, midnight], now).unwrap().0, [None, used(50.0, 50.0)]);
    assert_eq!(limits(&s, "seven_day", &[midnight], now).unwrap().1, used(50.0, 50.0));
}
