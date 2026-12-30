//! the time along a chart: the columns of a period, and what each is called
use crate::i18n::format::{date, day, day_short};
use crate::i18n::msg;
pub use kfk_report::Step;
use kfk_util::stamp;

const DAY: f64 = 86400.0;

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
/// with: as many days, or whole weeks where the columns are weeks.
pub fn period(days: u64, now: f64) -> (Time, f64) {
    let (step, starts) = kfk_report::columns(days as f64, now);
    let back = if step == Step::Week { 7 * days.div_ceil(7) } else { days };
    (Time { step, starts }, back as f64 * DAY)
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
