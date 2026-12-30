//! how full the usage limits of the accounts were, kept hour by hour: the record of an account (`Account::wins`) holds
//! only what it said last
use crate::Store;
use anyhow::Result;
use kfk_usage::{merge, win_parts, Wins};
use rusqlite::params;

/// what one limit of one account was in an hour, in per cent of it: the highest and the last reading
#[derive(Debug, Clone, PartialEq)]
pub struct LimitHour {
    /// the slot of the account; a number of its own below -1 for each account that was removed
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
    ///
    /// `asked`: the account was asked just now. Everything else can be older than what is kept: an agent's last reading
    /// is written when the agent has ended, and the status line of an idle node repeats what its last answer said. So
    /// it does not lower what is kept of the same window, which only fills.
    pub fn note_limits(&self, slot: i64, wins: &Wins, model: &str, at: f64, asked: bool) -> Result<()> {
        let mut keyed = Wins::new();
        merge(&mut keyed, wins, model);
        for (win, w) in keyed.iter().filter(|(win, w)| win_parts(win).is_some() && w.reset.is_none_or(|end| end > at)) {
            let util = if w.status.as_deref() == Some("rejected") { Some(100.0) } else { w.util };
            self.c.execute(
                "with kept as (select last, resets from limits where win=?2 and slot=?1 order by hour desc limit 1),
                   read as (select case when ?6 then ?4 else max(?4, coalesce((select last from kept where abs(resets-?5)<60), 0)) end as util)
                 insert into limits(slot,win,hour,high,last,resets) select ?1,?2,?3,util,util,?5 from read where util is not null
                 on conflict(slot,win,hour) do update set high=max(high,excluded.high), last=excluded.last, resets=excluded.resets",
                params![slot, win, (at / 3600.0) as i64, util, w.reset, asked],
            )?;
        }
        Ok(())
    }
    /// The account of a slot is another one from now on: what was read of it holds no longer. (A reading that named no
    /// end held for as long as such a limit lasts, as `kfk_report::limits` takes it: one of long ago does not hold until
    /// now.)
    pub(crate) fn limits_end(&self, slot: i64) -> Result<()> {
        self.c.execute(
            "update limits set resets=min(?2, coalesce(resets, (hour+1)*3600.0 + iif(win like 'five_hour%', 5, 7*24)*3600.0))
             where slot=?1 and coalesce(resets,?2+1)>?2",
            params![slot, kfk_util::now()],
        )?;
        Ok(())
    }
    /// The account of a slot was removed. What was read of it holds no longer, and goes under a number of its own: the
    /// next account in the slot begins with its own first reading, and the time between the two is nobody's.
    pub(crate) fn limits_leave(&self, slot: i64) -> Result<()> {
        self.limits_end(slot)?;
        let gone: i64 = self.c.query_row("select min(-1, coalesce(min(slot), -1)) - 1 from limits", [], |r| r.get(0))?;
        self.c.execute("update limits set slot=?2 where slot=?1", params![slot, gone])?;
        Ok(())
    }
    /// whether any account ever named this limit since they are kept: not every account has every one
    pub fn limit_named(&self, win: &str) -> Result<bool> {
        Ok(self.c.query_row("select exists(select 1 from limits where win=?1)", [win], |r| r.get(0))?)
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
