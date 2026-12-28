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

/// Whether the hand-off on record is an older one once the session the seat has is given up: it stays as it was
/// where the seat has no session; it is that session's own where it was written in it; and otherwise a session
/// goes that wrote none, so what is on record is from before it.
pub(crate) const OLDER: &str = "case when sid is null then coalesce(handoff_old,0) when handoff_sid is sid then 0 else 1 end";

impl Store {
    /// The session the seat has now was compacted once more. In the middle of a turn (`idle` false) it counts
    /// against the session, which is replaced for it; returns how often that was by now. Between turns it is only
    /// put on record with the session: Claude Code compacts a long conversation that was left alone, and the
    /// session goes on from the summary.
    pub fn seat_compacted(&self, name: &str, idle: bool) -> Result<i64> {
        let col = if idle { "idle_compactions" } else { "compactions" };
        self.c.execute(&format!("update sessions set {col}=coalesce({col},0)+1 where sid=(select sid from seats where seat=?1)"), [name])?;
        let n = if idle { "coalesce(compactions,0)" } else { "coalesce(compactions,0)+1" };
        Ok(self.c.query_row(&format!("update seats set compactions={n} where seat=?1 returning compactions"), [name], |r| r.get(0))?)
    }
    /// A turn of the seat's node begins or ends: the compactions of its session up to here are not counted against
    /// the turn that comes (`Seat::compactions_seen`).
    pub fn seat_turn(&self, name: &str) -> Result<()> {
        self.c.execute("update seats set compactions_seen=coalesce(compactions,0) where seat=?1", [name])?;
        Ok(())
    }
    /// A turn of the seat's node is open (since now, if none was), or none is any more: what `kfk down` waits for
    /// before it stops the node.
    pub fn seat_in_turn(&self, name: &str, open: bool) -> Result<()> {
        self.c.execute("update seats set turn=case when ?1 then coalesce(turn, ?2) end where seat=?3", params![open, now(), name])?;
        Ok(())
    }
    /// the seat's node was told, in the middle of a turn, of the hold on the fleet that was set at `since`
    pub fn seat_wound(&self, name: &str, since: f64) -> Result<()> {
        self.c.execute("update seats set wound=?1 where seat=?2", params![since, name])?;
        Ok(())
    }
    /// where the replacement of the seat's session stands now (`stage`); `why` is kept when one is given
    pub fn seat_renew(&self, name: &str, stage: i64, why: Option<&str>) -> Result<()> {
        self.c.execute("update seats set renew=?1, renew_why=coalesce(?2, renew_why) where seat=?3", params![stage, why, name])?;
        Ok(())
    }
    /// What the seat's session leaves for the one after it; it is on record as written in the session the seat has
    /// now. `ends`: the node wrote it itself in a session that is due for a new one, which therefore ends with the
    /// turn, for this reason (a reason on record already stays, and so does a session whose turn has ended already).
    pub fn seat_handoff(&self, name: &str, text: &str, ends: Option<&str>) -> Result<()> {
        self.c.execute("update seats set handoff=?1, handoff_at=?2, handoff_sid=sid, handoff_old=0 where seat=?3", params![text, now(), name])?;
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
    /// stays on its account, and what its last session left for the next one stays too; where the session that goes
    /// wrote no hand-off, the one on record is an older one from now on (`Seat::handoff_old`).
    pub fn seat_renewed(&self, name: &str, why: &str) -> Result<()> {
        self.renewed(name, why, None).map(|_| ())
    }
    /// The same, only while the replacement of the seat's session still stands at `at`: a turn that began in the
    /// node since it was looked at has moved it on, and nothing is changed then. True when the session was given up.
    pub fn seat_renewed_from(&self, name: &str, why: &str, at: i64) -> Result<bool> {
        self.renewed(name, why, Some(at))
    }
    fn renewed(&self, name: &str, why: &str, at: Option<i64>) -> Result<bool> {
        let sql = format!("update seats set handoff_old={OLDER}, sid=null, ctx=null, ctx0=null, acted_ctx=null, compactions=0, compactions_seen=0, renew=0, renew_why=?1, pid=null, since=?4 where seat=?2 and (?3 is null or coalesce(renew,0)=?3)");
        Ok(self.c.execute(&sql, params![why, name, at, now()])? == 1)
    }
    /// The seat is given to a node with other work: what the node that had the name left for a next session is not
    /// for this one.
    pub fn seat_forget(&self, name: &str) -> Result<()> {
        self.c.execute("update seats set compactions=0, compactions_seen=0, renew=0, renew_why=null, handoff=null, handoff_at=null, handoff_sid=null, handoff_old=0, said=null, said_at=null, told=null, told_at=null where seat=?1", [name])?;
        Ok(())
    }
}
