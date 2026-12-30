//! how much of the accounts' usage limits was used along time: in each column the fullest account, and all of them on
//! average
use anyhow::Result;
use kfk_store::{LimitHour, Store};
use kfk_usage::LOGIN;
use std::collections::BTreeMap;

/// how full one limit of the accounts was in a stretch of time, in per cent
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Used {
    /// of the fullest account, at the most
    pub most: f64,
    /// of all accounts, on average over the hours
    pub average: f64,
}

/// One limit (`seven_day`, `five_hour`) in each of the columns that begin at `starts` and last until `now`, and in all
/// of them together. `None`: nothing is known of any account.
///
/// An account counts from its first reading on, hour by hour. In an hour it was read in, by the highest reading; in one
/// without, by the last there was, until the limit begins anew (or as long as such a limit lasts, where the account did
/// not say when that is). From then on it has used nothing of it that kfk knows of: 0, where the account is one that
/// kfk uses now, and one that is off or gone counts no longer. That it is on is asked as of now, for the past too.
///
/// An hour stands in the column in which it ends, so that the one under way is in the last: in a time zone that is a
/// part of an hour off, a day begins in the middle of one.
pub fn limits(s: &Store, win: &str, starts: &[f64], now: f64) -> Result<(Vec<Option<Used>>, Option<Used>)> {
    let on = in_use(s)?;
    let (first, last) = ((starts[0] / 3600.0) as i64, (now / 3600.0) as i64);
    // (`Store::limits_end` goes by the same)
    let lasts = if win.starts_with("five_hour") { 5.0 } else { 7.0 * 24.0 } * 3600.0;
    let mut by_slot: BTreeMap<i64, Vec<LimitHour>> = BTreeMap::new();
    for hour in s.limit_hours(win, first)? {
        by_slot.entry(hour.slot).or_default().push(hour);
    }
    let mut columns = vec![Sum::default(); starts.len()];
    for (slot, read) in by_slot {
        for hour in first.max(read[0].hour)..=last {
            let at = &read[read.partition_point(|r| r.hour <= hour) - 1];
            let holds = at.resets.unwrap_or((at.hour + 1) as f64 * 3600.0 + lasts) > hour as f64 * 3600.0;
            let used = if at.hour == hour { Some(at.high) } else if holds { Some(at.last) } else { on.contains(&slot).then_some(0.0) };
            let column = starts.partition_point(|start| *start < (hour + 1) as f64 * 3600.0) - 1;
            used.into_iter().for_each(|used| columns[column].add(used));
        }
    }
    let whole = columns.iter().fold(Sum::default(), |a, b| Sum { most: a.most.max(b.most), sum: a.sum + b.sum, hours: a.hours + b.hours });
    Ok((columns.iter().map(Sum::used).collect(), whole.used()))
}

/// the accounts that kfk uses now: those of the pool that are on, and the saved login where none of them is
fn in_use(s: &Store) -> Result<Vec<i64>> {
    let on: Vec<i64> = s.pool()?.iter().filter(|a| !a.off).map(|a| a.slot).collect();
    Ok(if on.is_empty() { vec![LOGIN] } else { on })
}

/// hours of accounts, as they are added up
#[derive(Clone, Default)]
struct Sum {
    most: f64,
    sum: f64,
    hours: i64,
}

impl Sum {
    fn add(&mut self, used: f64) {
        self.most = self.most.max(used);
        self.sum += used;
        self.hours += 1;
    }
    fn used(&self) -> Option<Used> {
        (self.hours > 0).then(|| Used { most: self.most, average: self.sum / self.hours as f64 })
    }
}
