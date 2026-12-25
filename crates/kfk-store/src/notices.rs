//! notices: what diwan has found wrong with the fleet as a whole, and when it said so to the owner
use crate::Store;
use anyhow::Result;
use rusqlite::{params, OptionalExtension};

/// A trouble that was not seen for this long has ended: seen again, it is a new one.
pub const NOTICE_GAP_S: f64 = 600.0;
/// Nothing is said of the same trouble twice within this time, however often it ends and comes back.
pub const NOTICE_AGAIN_S: f64 = 3600.0;
/// What could not be said is tried again no sooner than this.
pub const NOTICE_RETRY_S: f64 = 300.0;

/// One trouble as it is on record: since when it lasts, when a round last saw it, and when it was said and tried.
#[derive(Debug, Clone, PartialEq)]
pub struct Notice {
    pub what: String,
    pub since: f64,
    pub seen: f64,
    pub sent: Option<f64>,
    pub tried: Option<f64>,
}

impl Store {
    /// A trouble is there at `t`: it is put on record, and this says whether it is due to be said now. It is once it
    /// has lasted `after` seconds (a node that is started again in the next round is no trouble), if it was not
    /// said since it began, nothing was said of the same trouble in the last `NOTICE_AGAIN_S`, and the last try to
    /// say it is `NOTICE_RETRY_S` old.
    pub fn notice_seen(&self, what: &str, t: f64, after: f64) -> Result<bool> {
        let was = self.notice(what)?;
        let since = was.as_ref().filter(|w| t - w.seen <= NOTICE_GAP_S).map_or(t, |w| w.since);
        self.c.execute("insert into notices(what, since, seen) values(?1, ?2, ?3) on conflict(what) do update set since=?2, seen=?3", params![what, since, t])?;
        let (sent, tried) = was.map_or((None, None), |w| (w.sent, w.tried));
        Ok(t - since >= after && sent.is_none_or(|at| at < since && t - at >= NOTICE_AGAIN_S) && tried.is_none_or(|at| t - at >= NOTICE_RETRY_S))
    }
    /// kfk tries to say it at `t`
    pub fn notice_tried(&self, what: &str, t: f64) -> Result<()> {
        self.c.execute("update notices set tried=?1 where what=?2", params![t, what])?;
        Ok(())
    }
    /// it was said at `t`
    pub fn notice_sent(&self, what: &str, t: f64) -> Result<()> {
        self.c.execute("update notices set sent=?1 where what=?2", params![t, what])?;
        Ok(())
    }
    pub fn notice(&self, what: &str) -> Result<Option<Notice>> {
        let row = |r: &rusqlite::Row| Ok(Notice { what: r.get(0)?, since: r.get(1)?, seen: r.get(2)?, sent: r.get(3)?, tried: r.get(4)? });
        Ok(self.c.query_row("select what, since, seen, sent, tried from notices where what=?1", [what], row).optional()?)
    }
}
