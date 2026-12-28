//! seats: the long-lived nodes (cos, orchestrators) and the account each is on
use crate::{model::Seat, rows, Store};
use anyhow::Result;
use kfk_util::now;
use rusqlite::{params, OptionalExtension};

/// for how long after a session started the size its status line gives is taken as what it started with
pub const SEEN_START_S: f64 = 600.0;

/// every ticket above each ticket of an owner that has a given status (`union`: a loop of parents ends)
const ABOVE: &str = "with recursive above(leaf, id) as (select id, parent from tasks where owner=?1 and status=?2 and parent is not null union select above.leaf, t.parent from above join tasks t on t.id=above.id where t.parent is not null)";

impl Store {
    pub fn seats(&self) -> Result<Vec<Seat>> {
        self.list("select * from seats order by (seat!='cos'), length(seat), seat", [], rows::seat)
    }
    pub fn seat(&self, name: &str) -> Result<Option<Seat>> {
        Ok(self.c.query_row("select * from seats where seat=?1", [name], rows::seat).optional()?)
    }
    pub fn put_seat(&self, name: &str, role: &str, model: &str, effort: &str) -> Result<()> {
        self.c.execute(
            "insert into seats(seat,role,model,effort) values(?1,?2,?3,?4) on conflict(seat) do update set model=excluded.model, effort=excluded.effort",
            [name, role, model, effort],
        )?;
        Ok(())
    }
    /// the lowest free orchestrator name o1..oN: one never used, else one that is stopped
    pub fn free_orch(&self, cap: i64) -> Result<Option<String>> {
        let seats = self.seats()?;
        let names: Vec<String> = (1..=cap).map(|i| format!("o{i}")).collect();
        Ok(names.iter().find(|n| !seats.iter().any(|s| &s.seat == *n)).or_else(|| names.iter().find(|n| seats.iter().any(|s| &s.seat == *n && s.state != "up"))).cloned())
    }
    /// The seat is put on a slot: it is not stuck there (`seat_stuck`).
    pub fn seat_slot(&self, name: &str, slot: i64) -> Result<()> {
        self.c.execute("update seats set slot=?1, since=?2, stuck=null where seat=?3", params![slot, now(), name])?;
        Ok(())
    }
    /// Since when its node, at its limit, has found no other place when every account was asked (`None`: it is not
    /// stuck). Taken off as the node starts or is put on another slot, and as an account is signed in or turned on.
    pub fn seat_stuck(&self, name: &str, since: Option<f64>) -> Result<()> {
        self.c.execute("update seats set stuck=?1 where seat=?2", params![since, name])?;
        Ok(())
    }
    /// Pin a seat to the slot it is on, or take the pin off. A seat is pinned when its owner names the slot for it:
    /// kfk then leaves it there while that account is not full. `false`: there is no such seat.
    pub fn seat_pin(&self, name: &str, pinned: bool) -> Result<bool> {
        Ok(self.c.execute("update seats set pinned=?1 where seat=?2", params![pinned as i64, name])? == 1)
    }
    /// A seat that starts anew: no session to take up, no account, and no pin. Its account is kfk's to choose.
    pub fn seat_fresh(&self, name: &str) -> Result<()> {
        self.c.execute("update seats set sid=null, slot=null, pinned=0 where seat=?1", [name])?;
        Ok(())
    }
    /// The node's window was just asked to start: up, no pid yet, and the clock that gives it time to come up. `was` is
    /// the process it had before that: where another one is on record by now, the node is up already, and stays so. (So
    /// does the one it had, given none: tmux has the order, and has not said that it got to it.)
    pub fn seat_starting(&self, name: &str, was: Option<i64>) -> Result<()> {
        self.c.execute("update seats set state='up', since=?1, pid=case when state='up' and pid is not ?3 then pid end where seat=?2", params![now(), name, was])?;
        Ok(())
    }
    /// The node is up on this session. A session other than the one the seat had starts with nothing counted against
    /// it: no compaction, and no replacement under way (`renew`); and where the one it had wrote no hand-off, the one
    /// on record is an older one from now on. A session that is taken up again keeps what it had, but for this: the
    /// turn in which it was asked for its hand-off was cut short by the restart, so it is asked again as its next
    /// turn ends (`stage::DUE`). A node that starts is in no turn.
    pub fn seat_started(&self, name: &str, sid: &str, pid: i64) -> Result<()> {
        let kept = |col: &str, same: &str, none: &str| format!("{col}=case when sid is ?1 then {same} else {none} end");
        let asked_again = format!("case when renew={} then {} else renew end", crate::stage::ASKED, crate::stage::DUE);
        let sql = format!(
            "update seats set {}, {}, {}, {}, {}, {}, {}, sid=?1, pid=?2, born=?5, since=?3, ctx=null, cap=null, state='up', idle_since=null, note='', stuck=null, turn=null where seat=?4",
            kept("compactions", "compactions", "0"), kept("compactions_seen", "compactions_seen", "0"), kept("renew", &asked_again, "0"), kept("renew_why", "renew_why", "null"), kept("handoff_old", "handoff_old", crate::renew::OLDER), kept("ctx0", "ctx0", "null"),
            kept("acted_ctx", "acted_ctx", "null")
        );
        self.c.execute(&sql, params![sid, pid, now(), name, kfk_util::started(pid)])?;
        Ok(())
    }
    /// Since when the process of a node has been running is put on record where it is not: a kfk before v0.0.55 started
    /// the node. For one that was just seen at work.
    pub fn seat_born(&self, seat: &Seat) -> Result<()> {
        let Some(pid) = seat.pid.filter(|_| seat.born.is_none()) else { return Ok(()) };
        self.c.execute("update seats set born=?1 where seat=?2 and pid=?3", params![kfk_util::started(pid), seat.seat, pid])?;
        Ok(())
    }
    pub fn seat_exited(&self, name: &str, pid: i64) -> Result<()> {
        self.c.execute("update seats set pid=null where seat=?1 and pid=?2", params![name, pid])?;
        Ok(())
    }
    pub fn seat_state(&self, name: &str, state: &str) -> Result<()> {
        self.c.execute("update seats set state=?1, pid=case when ?1='up' then pid else null end where seat=?2", [state, name])?;
        Ok(())
    }
    /// How large the context of the seat's node is now, what its model takes at most (`window`), and what its Claude
    /// Code was started to compact at (`cap`), as its status line says; 0: not said, and what was known stays. The
    /// first size seen of a session is kept, with the seat and with the session.
    pub fn seat_ctx(&self, name: &str, ctx: i64, window: i64, cap: i64) -> Result<()> {
        self.c.execute(
            "update seats set ctx=?1, ctx0=coalesce(ctx0, nullif(?1, 0)), window=case when ?2>0 then ?2 else window end, cap=case when ?3>0 then ?3 else cap end where seat=?4",
            params![ctx, window, cap, name],
        )?;
        // (with the session only where it is seen as it starts: a session that was running before kfk kept this did
        // not start with what it holds now)
        self.c.execute("update sessions set ctx0=?1 where ctx0 is null and ?1>0 and ?2-started<?3 and sid=(select sid from seats where seat=?4)", params![ctx, now(), SEEN_START_S, name])?;
        Ok(())
    }
    /// The seat's node takes a step on the work itself (it writes to a ticket, or starts or waits for work). The
    /// first one of a session is put on record: when, and how large the context was by then. Against what the
    /// session started with, that is what picking the work up cost it; and what the session has grown by is
    /// measured from there, so that what it read to pick the work up does not count as growth.
    pub fn seat_acted(&self, name: &str) -> Result<()> {
        self.c.execute("update sessions set acted=?1, acted_ctx=(select ctx from seats where seat=?2) where acted is null and sid=(select sid from seats where seat=?2)", params![now(), name])?;
        self.c.execute("update seats set acted_ctx=coalesce(ctx, ctx0, 0) where seat=?1 and acted_ctx is null and sid is not null", [name])?;
        Ok(())
    }
    /// `model` takes `window` tokens at most on the account in `slot`: a node that runs it there says so with its
    /// status line, and the account itself when it is asked about the model (`kfk_engine::probe`). Kept under the
    /// name the model was started or asked with (a seat's `model`), and not for its family: two models of one
    /// family can take different sizes. 0: it was not said, and nothing changes. Written only where it is news: a
    /// status line comes with every answer.
    pub fn window_seen(&self, model: &str, slot: i64, window: i64) -> Result<()> {
        if window > 0 && self.window_of(model, slot)? != Some(window) {
            self.c.execute("insert into model_windows(model,slot,window) values(?1,?2,?3) on conflict(model,slot) do update set window=excluded.window", params![model, slot, window])?;
        }
        Ok(())
    }
    /// what `model` takes at most on the account in `slot`, where that was said (`window_seen`)
    pub fn window_of(&self, model: &str, slot: i64) -> Result<Option<i64>> {
        Ok(self.c.query_row("select window from model_windows where model=?1 and slot=?2", params![model, slot], |r| r.get(0)).optional()?)
    }
    pub fn seat_restarts(&self, name: &str, r: &[f64]) -> Result<()> {
        self.c.execute("update seats set restarts=?1 where seat=?2", params![serde_json::to_string(r)?, name])?;
        Ok(())
    }
    pub fn seat_note(&self, name: &str, note: &str) -> Result<()> {
        self.c.execute("update seats set note=?1 where seat=?2", [note, name])?;
        Ok(())
    }
    pub fn seat_idle(&self, name: &str, since: Option<f64>) -> Result<()> {
        self.c.execute("update seats set idle_since=?1 where seat=?2", params![since, name])?;
        Ok(())
    }
    /// does this seat own work that is still open (see `open_counts`)?
    pub fn busy(&self, owner: &str) -> Result<bool> {
        let (running, todo, blocked) = self.open_counts(owner)?;
        Ok(running + todo + blocked > 0)
    }
    /// What an owner still has open: (running, waiting to start, blocked). Work that was left open under a ticket
    /// closed above it (done with `--force`, or dropped) is not waiting for anything: no agent will run it, so it
    /// does not keep its orchestrator up. What is running is counted wherever it is.
    pub fn open_counts(&self, owner: &str) -> Result<(i64, i64, i64)> {
        let one = |st: &str, shut: &str| -> Result<i64> { Ok(self.c.query_row(&format!("{ABOVE} select count(*) from tasks x where x.owner=?1 and x.status=?2 {shut}"), [owner, st], |r| r.get(0))?) };
        let live = "and not exists(select 1 from above join tasks a on a.id=above.id where above.leaf=x.id and a.status in ('done','cancelled'))";
        Ok((one("running", "")?, one("todo", live)?, one("blocked", live)?))
    }
}
