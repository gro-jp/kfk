//! days and weeks as the calendar has them, by this machine's clock
use chrono::{Datelike, Days, Local, NaiveDate, NaiveDateTime, TimeZone};

/// When each of the last `count` spans of `days` days began, oldest first: days (1), or weeks (7), which begin on
/// Monday. The last one is not over yet.
pub fn day_starts(now: f64, days: u64, count: u64) -> Vec<f64> {
    let at = |t: NaiveDateTime| Local.from_local_datetime(&t).earliest().map(|t| t.timestamp() as f64);
    let today = Local.timestamp_opt(now as i64, 0).unwrap().date_naive();
    day_starts_by(&at, today, days, count)
}

/// The same by any clock. `moment` says when that clock shows a time, and `None` for a time it skips. Counted in days
/// of the calendar and never in seconds: the day on which the clocks change has 23 hours, or 25. (The clock is taken
/// as `&dyn`: one function whoever asks, so that the coverage gate counts its lines once.)
pub fn day_starts_by(moment: &dyn Fn(NaiveDateTime) -> Option<f64>, today: NaiveDate, days: u64, count: u64) -> Vec<f64> {
    let into = if days == 7 { u64::from(today.weekday().num_days_from_monday()) } else { 0 };
    // (where the clocks go forward at midnight there is no 00:00 on that day: it begins at 01:00)
    let first = |day: NaiveDate| (0..24).filter_map(|hour| day.and_hms_opt(hour, 0, 0)).find_map(moment).unwrap_or_default();
    (0..count).rev().map(|back| first(today - Days::new(into + back * days))).collect()
}
