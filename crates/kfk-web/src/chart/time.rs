//! the time along a chart: the columns of a period, and what each is called
use crate::i18n::format::{date, day, day_short};
use crate::i18n::msg;
use kfk_util::{day_starts, stamp};

const DAY: f64 = 86400.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    Hour,
    Day,
    Week,
}

/// the periods that can be looked at, in days; the page opens with `USUAL`
pub const PERIODS: [u64; 4] = [1, 7, 30, 90];
pub const USUAL: u64 = 7;

/// The columns of a period: when each begins, oldest first. Each ends where the next begins; the last is not over yet.
#[derive(Debug, PartialEq)]
pub struct Time {
    pub step: Step,
    pub starts: Vec<f64>,
}

/// The columns of the last `days` days, and how many seconds earlier the stretch of time lies that they are compared
/// with: hours for one day, days for a week or a month, weeks for more. (Hours are the ones the store keeps, counted
/// from the epoch: in a zone that is half an hour off, they begin at half past.)
pub fn period(days: u64, now: f64) -> (Time, f64) {
    let hour = |back: u32| ((now / 3600.0).floor() - f64::from(back)) * 3600.0;
    let weeks = days.div_ceil(7);
    match days {
        1 => (Time { step: Step::Hour, starts: (0..24).rev().map(hour).collect() }, DAY),
        7 | 30 => (Time { step: Step::Day, starts: day_starts(now, 1, days) }, days as f64 * DAY),
        _ => (Time { step: Step::Week, starts: day_starts(now, 7, weeks) }, (7 * weeks) as f64 * DAY),
    }
}

impl Time {
    /// the column that has its label at every width: midnight among hours, else the newest
    pub fn anchor(&self) -> usize {
        let midnight = self.starts.iter().position(|t| self.step == Step::Hour && stamp(*t, "%H") == "00");
        midnight.unwrap_or(self.starts.len() - 1)
    }
    /// a column on the axis: an hour by its time, midnight and everything longer by its day
    pub fn label(&self, i: usize) -> String {
        let at = self.starts[i];
        if self.step == Step::Hour && stamp(at, "%H") != "00" { stamp(at, "%H:%M") } else { day_short(at) }
    }
    /// a column in the table, and so beside the pointer
    pub fn name(&self, i: usize) -> String {
        let at = self.starts[i];
        let name = match self.step {
            Step::Hour => date(at),
            Step::Day => day(at),
            Step::Week => msg("Week from {date}", &[("date", &day(at))]),
        };
        if i + 1 == self.starts.len() { msg("{when}, so far", &[("when", &name)]) } else { name }
    }
}
