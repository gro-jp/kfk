//! how full the usage limits of the accounts were, kept hour by hour: the record of an account (`Account::wins`) holds
//! only what it said last
use crate::Store;
use anyhow::Result;
use kfk_usage::{merge, win_parts, Wins};
use rusqlite::params;

/// what one limit of one account was in an hour, in per cent of it: the highest and the last reading
#[derive(Debug, Clone, PartialEq)]
pub struct LimitHour {
    pub slot: i64,
    /// whole hours since the epoch
    pub hour: i64,
    pub high: f64,
    pub last: f64,
    /// when the limit begins anew, by the last reading. `None`: the account did not say
    pub resets: Option<f64>,
}

impl Store {
    /// Keep what windows say of an account at `at`. (Whoever puts them on its record does this in the same write.) A
    /// limit that refused a request is full, whatever number it came with. The mark of kfk's own (`blocked`) is no
    /// limit of the account, and a window that ended before `at` says nothing of now.
    pub fn note_limits(&self, slot: i64, wins: &Wins, model: &str, at: f64) -> Result<()> {
        let mut keyed = Wins::new();
        merge(&mut keyed, wins, model);
        for (win, w) in keyed.iter().filter(|(win, w)| win_parts(win).is_some() && w.reset.is_none_or(|end| end > at)) {
            let util = if w.status.as_deref() == Some("rejected") { Some(100.0) } else { w.util };
            self.c.execute(
                "insert into limits(slot,win,hour,high,last,resets) select ?1,?2,?3,?4,?4,?5 where ?4 is not null
                 on conflict(slot,win,hour) do update set high=max(high,excluded.high), last=excluded.last, resets=excluded.resets",
                params![slot, win, (at / 3600.0) as i64, util, w.reset],
            )?;
        }
        Ok(())
    }
    /// The account of a slot is another one from now on, or none: what was read of it holds no longer.
    pub(crate) fn limits_end(&self, slot: i64) -> Result<()> {
        self.c.execute("update limits set resets=?2 where slot=?1 and coalesce(resets,?2+1)>?2", params![slot, kfk_util::now()])?;
        Ok(())
    }
    /// What is kept of one limit (`seven_day`, `five_hour`) from an hour on, account by account and hour by hour, and
    /// before that the last hour that was kept of each account: how full it was then holds until it says so again.
    pub fn limit_hours(&self, win: &str, from: i64) -> Result<Vec<LimitHour>> {
        self.list(
            "select slot, hour, high, last, resets from limits where win=?1 and hour>=?2
             union all select slot, max(hour), high, last, resets from limits where win=?1 and hour<?2 group by slot order by 1, 2",
            params![win, from],
            |r| Ok(LimitHour { slot: r.get(0)?, hour: r.get(1)?, high: r.get(2)?, last: r.get(3)?, resets: r.get(4)? }),
        )
    }
}
