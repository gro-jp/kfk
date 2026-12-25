//! A seat's session is replaced by a new one before it grows old: what the store keeps of that. The rules are in
//! `kfk_diwan::renew`; docs/sessions.md says how it goes.
use crate::Store;
use anyhow::Result;
use kfk_util::now;
use rusqlite::params;

/// Where the replacement of a seat's session stands (`seats.renew`), in the order it goes through them. A session
/// that starts is at `NONE`.
pub mod stage {
    pub const NONE: i64 = 0;
    /// a new session was asked for (`kfk fresh`): the node is asked for its hand-off as its turn ends
    pub const DUE: i64 = 1;
    /// the node was asked for its hand-off, and its turn goes on
    pub const ASKED: i64 = 2;
    /// the node wrote its hand-off: its session ends with the turn
    pub const HANDED: i64 = 3;
    /// the turn has ended: diwan starts the new session
    pub const READY: i64 = 4;
}

/// how long a hand-off may be, in characters
pub const HANDOFF_MAX: usize = 6000;
/// how much is kept of what a node last said, in characters
pub const SAID_MAX: usize = 600;
/// how much is kept of what a node was last told, in characters
pub const TOLD_MAX: usize = 1000;

impl Store {
    /// the session the seat has now was compacted once more; returns how often by now
    pub fn seat_compacted(&self, name: &str) -> Result<i64> {
        Ok(self.c.query_row("update seats set compactions=coalesce(compactions,0)+1 where seat=?1 returning compactions", [name], |r| r.get(0))?)
    }
    /// where the replacement of the seat's session stands now (`stage`); `why` is kept when one is given
    pub fn seat_renew(&self, name: &str, stage: i64, why: Option<&str>) -> Result<()> {
        self.c.execute("update seats set renew=?1, renew_why=coalesce(?2, renew_why) where seat=?3", params![stage, why, name])?;
        Ok(())
    }
    /// What the seat's session leaves for the one after it. `ends`: the node wrote it itself in a session that is
    /// due for a new one, which therefore ends with the turn, for this reason (a reason on record already stays,
    /// and so does a session whose turn has ended already).
    pub fn seat_handoff(&self, name: &str, text: &str, ends: Option<&str>) -> Result<()> {
        self.c.execute("update seats set handoff=?1, handoff_at=?2 where seat=?3", params![text, now(), name])?;
        if let Some(why) = ends {
            self.c.execute("update seats set renew=?1, renew_why=coalesce(renew_why, ?2) where seat=?3 and coalesce(renew,0)<?1", params![stage::HANDED, why, name])?;
        }
        Ok(())
    }
    /// what the seat's node said last as a turn ended, cut to `SAID_MAX` characters
    pub fn seat_said(&self, name: &str, text: &str) -> Result<()> {
        let text: String = text.chars().take(SAID_MAX).collect();
        self.c.execute("update seats set said=?1, said_at=?2 where seat=?3", params![text, now(), name])?;
        Ok(())
    }
    /// what the seat's node was told last as a turn began, cut to `TOLD_MAX` characters
    pub fn seat_told(&self, name: &str, text: &str) -> Result<()> {
        let text: String = text.chars().take(TOLD_MAX).collect();
        self.c.execute("update seats set told=?1, told_at=?2 where seat=?3", params![text, now(), name])?;
        Ok(())
    }
    /// The seat's next start is a new session, which is told why and picks the work up from the store. The seat
    /// stays on its account, and what its last session left for the next one stays too.
    pub fn seat_renewed(&self, name: &str, why: &str) -> Result<()> {
        self.c.execute("update seats set sid=null, ctx=null, compactions=0, renew=0, renew_why=?1 where seat=?2", params![why, name])?;
        Ok(())
    }
    /// The seat is given to a node with other work: what the node that had the name left for a next session is not
    /// for this one.
    pub fn seat_forget(&self, name: &str) -> Result<()> {
        self.c.execute("update seats set compactions=0, renew=0, renew_why=null, handoff=null, handoff_at=null, said=null, said_at=null, told=null, told_at=null where seat=?1", [name])?;
        Ok(())
    }
}
