//! where a period of so many days begins, for all that speaks of one: `kfk report`, `kfk status` and the web view
use kfk_util::day_starts;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    Hour,
    Day,
    Week,
}

/// The columns of the last `days` days: when each begins, oldest first. Each ends where the next begins; the last is
/// not over yet. Hours for a day and for a part of one, days for up to 31, weeks (from Monday) for more. (Hours are the
/// ones the store keeps, counted from the epoch: in a zone that is half an hour off, they begin at half past.)
pub fn columns(days: f64, now: f64) -> (Step, Vec<f64>) {
    let days = days.clamp(0.0, 36500.0);
    if days <= 1.0 || days.fract() != 0.0 {
        // (a number that is none comes out as 0, and there is always the hour under way)
        let hours = ((days * 24.0).ceil() as i64).max(1);
        return (Step::Hour, (0..hours).rev().map(|back| ((now / 3600.0).floor() - back as f64) * 3600.0).collect());
    }
    let days = days as u64;
    if days <= 31 { (Step::Day, day_starts(now, 1, days)) } else { (Step::Week, day_starts(now, 7, days.div_ceil(7))) }
}

/// when the last `days` days begin, by their first column
pub fn begins(days: f64, now: f64) -> f64 {
    columns(days, now).1[0]
}
