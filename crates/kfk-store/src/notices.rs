//! notices: what diwan has found wrong with the fleet as a whole, and when it said so to the owner
use crate::Store;
use anyhow::Result;
use rusqlite::{params, OptionalExtension};

/// A trouble that no round has looked at for this long has ended too: diwan was not running, and what it saw
/// before says nothing of now.
pub const NOTICE_GAP_S: f64 = 600.0;
/// Nothing is said of the same trouble twice within this time, however often it ends and comes back.
pub const NOTICE_AGAIN_S: f64 = 3600.0;
/// What could not be said is tried again no sooner than this.
pub const NOTICE_RETRY_S: f64 = 300.0;

/// One trouble as it is on record: since when it lasts (`None`: it has ended), when a round last saw it, and when
/// it was last said and last tried to be.
#[derive(Debug, Clone, PartialEq)]
pub struct Notice {
    pub what: String,
    pub since: Option<f64>,
    pub seen: f64,
    pub sent: Option<f64>,
    pub tried: Option<f64>,
}

impl Store {
    /// What a round of diwan found wrong at `t` is put on record, and this says which of it is due to be said now.
    ///
    /// A trouble lasts from the round that first saw it for as long as every round sees it: one that a round does
    /// not see has ended, and seen again it is a new one. (So two short sightings of a node that was started
    /// again twice are not one long trouble. A round to which tmux did not show the nodes, `tmux`, ends none of the
    /// others: it could not look.) One that no round looked at for `NOTICE_GAP_S` has ended as well:
    /// a diwan that was stopped for an hour does not find, in its first round, a trouble that has lasted an hour.
    /// It is due once it has lasted `after` seconds, if it was not said since it began, nothing was said of the
    /// same trouble in the last `NOTICE_AGAIN_S`, and the last try to say it is `NOTICE_RETRY_S` old.
    pub fn notices_seen(&self, found: &[&str], t: f64, after: f64) -> Result<Vec<String>> {
        self.tx(|| {
            let marks = vec!["?"; found.len()].join(",");
            // (a round to which tmux did not show the nodes has not seen that anything else ended)
            if !found.contains(&"tmux") {
                self.c.execute(&format!("update notices set since=null where what not in ({marks})"), rusqlite::params_from_iter(found.iter()))?;
            }
            let mut due = vec![];
            for what in found {
                let was = self.notice(what)?;
                let since = was.as_ref().filter(|w| t - w.seen <= NOTICE_GAP_S).and_then(|w| w.since).unwrap_or(t);
                self.c.execute("insert into notices(what, since, seen) values(?1, ?2, ?3) on conflict(what) do update set since=?2, seen=?3", params![what, since, t])?;
                let (sent, tried) = was.map_or((None, None), |w| (w.sent, w.tried));
                if t - since >= after && sent.is_none_or(|at| at < since && t - at >= NOTICE_AGAIN_S) && tried.is_none_or(|at| t - at >= NOTICE_RETRY_S) {
                    due.push(what.to_string());
                }
            }
            Ok(due)
        })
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
