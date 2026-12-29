use chrono::{NaiveDate, NaiveDateTime, TimeZone};
use kfk_util::*;

fn day(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).unwrap()
}
/// what a clock shows that is `hours` ahead of UTC, in seconds since the epoch
fn ahead(t: NaiveDateTime, hours: i64) -> f64 {
    (t.and_utc().timestamp() - hours * 3600) as f64
}
fn utc(t: NaiveDateTime) -> Option<f64> {
    Some(ahead(t, 0))
}
const HOUR: f64 = 3600.0;

#[test]
fn weeks_begin_on_monday_and_days_at_midnight() {
    // (29 December 2026 is a Tuesday)
    let days = day_starts_by(&utc, day(2026, 12, 29), 1, 7);
    assert_eq!(days.len(), 7);
    assert_eq!((days[0], days[6]), (utc(day(2026, 12, 23).into()).unwrap(), utc(day(2026, 12, 29).into()).unwrap()));
    let weeks = day_starts_by(&utc, day(2026, 12, 29), 7, 3);
    assert_eq!(weeks, [day(2026, 12, 14), day(2026, 12, 21), day(2026, 12, 28)].map(|d| utc(d.into()).unwrap()));
    assert_eq!(day_starts_by(&utc, day(2026, 12, 28), 7, 1), [weeks[2]], "a Monday is in the week that it begins");
}

#[test]
fn a_day_on_which_the_clocks_change_has_23_or_25_hours() {
    // Berlin: an hour ahead of UTC in winter and two in summer
    let berlin = |t: NaiveDateTime| {
        let summer = t >= day(2026, 3, 29).and_hms_opt(3, 0, 0).unwrap() && t < day(2026, 10, 25).and_hms_opt(3, 0, 0).unwrap();
        Some(ahead(t, 1 + i64::from(summer)))
    };
    let hours = |today: NaiveDate| {
        let starts = day_starts_by(&berlin, today, 1, 2);
        (starts[1] - starts[0]) / HOUR
    };
    assert_eq!([hours(day(2026, 3, 29)), hours(day(2026, 3, 30)), hours(day(2026, 10, 26))], [24.0, 23.0, 25.0]);
}

#[test]
fn a_day_without_a_midnight_begins_at_its_first_hour() {
    let skips = |t: NaiveDateTime| (t != day(2026, 4, 24).into()).then(|| ahead(t, 2));
    let starts = day_starts_by(&skips, day(2026, 4, 25), 1, 3);
    assert_eq!(starts[1], ahead(day(2026, 4, 24).and_hms_opt(1, 0, 0).unwrap(), 2));
    assert_eq!((starts[1] - starts[0], starts[2] - starts[1]), (25.0 * HOUR, 23.0 * HOUR));
}

#[test]
fn the_last_day_of_this_machine_is_today() {
    let t = now();
    let starts = day_starts(t, 1, 3);
    let midnight = chrono::Local.timestamp_opt(t as i64, 0).unwrap().date_naive();
    assert_eq!(starts.len(), 3);
    assert!(starts[2] <= t && t - starts[2] < 25.0 * HOUR && starts[0] < starts[1] && starts[1] < starts[2]);
    assert_eq!(stamp(starts[2], "%Y-%m-%d"), midnight.to_string());
    assert_eq!(stamp(day_starts(t, 7, 1)[0], "%a"), "Mon");
}
