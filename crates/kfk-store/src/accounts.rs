//! the account pool and its usage windows
use crate::{model::Account, rows, Store};
use anyhow::{bail, Result};
use kfk_usage::{self as usage, Cand, Probed, Said, Wins};
use kfk_util::now;
use rusqlite::{params, OptionalExtension};
use std::collections::HashMap;

impl Store {
    pub fn pool(&self) -> Result<Vec<Account>> {
        self.list("select * from accounts where slot>=0 order by slot", [], rows::account)
    }
    pub fn account(&self, slot: i64) -> Result<Option<Account>> {
        Ok(self.c.query_row("select * from accounts where slot=?1", [slot], rows::account).optional()?)
    }
    /// A new sign-in for a slot. What was known of the account that was there (its windows, what it last said when
    /// it was asked, what each model takes on it, and what a node that is placed there said its model takes) is
    /// not known of this one. A node that found no place at its limit looks again (`seat_stuck`).
    pub fn put_account(&self, slot: i64, label: &str, minted: &str) -> Result<()> {
        self.put("sub", slot, label, minted)
    }
    /// An API key for a slot: one that is new there, or another in place of the one it holds. The column `off` is 1
    /// for it, for a kfk from before the kinds, which goes by that column alone (`rows::account`). Its owner's yes to
    /// paying (`pay`) was for the key that was there: this one starts without.
    pub fn put_key(&self, slot: i64, label: &str, minted: &str) -> Result<()> {
        self.put("key", slot, label, minted)
    }
    /// (A slot does not change its kind.)
    fn put(&self, kind: &str, slot: i64, label: &str, minted: &str) -> Result<()> {
        if let Some(a) = self.account(slot)?.filter(|a| a.kind != kind) {
            bail!("slot {slot} holds {}, and a slot does not change its kind", if a.is_key() { "an API key" } else { "an account that was signed in" });
        }
        self.c.execute(
            "insert into accounts(slot,label,minted,kind,off) values(?1,?2,?3,?4,?4='key') on conflict(slot) do update set label=excluded.label, minted=excluded.minted, off=max(off, excluded.off), windows='{}', probed='{}', paid_after=null, paid_usd=null, paid_to=null, unpaid=null",
            params![slot, label, minted, kind],
        )?;
        self.c.execute("delete from model_windows where slot=?1", [slot])?;
        self.limits_end(slot)?;
        self.c.execute("update seats set window=null where slot=?1", [slot])?;
        self.c.execute("update seats set stuck=null", [])?;
        Ok(())
    }
    /// An account of `kind` (`sub` or `key`) for a slot that is chosen now. `pick` is given the slots that hold accounts
    /// and says which one this account takes; `store` then puts its secret there. All of it is one write transaction: of
    /// two accounts that are added at once, the second waits and finds the first one's slot taken; and when `pick` or
    /// `store` fails, no account is left behind. An account that is there is never written over this way. (`&dyn`: one
    /// function whoever calls, so that the coverage gate counts its lines together.)
    pub fn add_account(&self, kind: &str, label: &str, minted: &str, pick: &dyn Fn(&[i64]) -> Result<i64>, store: &dyn Fn(i64) -> Result<()>) -> Result<i64> {
        self.tx(|| {
            let taken: Vec<i64> = self.pool()?.iter().map(|a| a.slot).collect();
            let slot = pick(&taken)?;
            if taken.contains(&slot) {
                bail!("slot {slot} holds an account");
            }
            self.put(kind, slot, label, minted)?;
            store(slot)?;
            Ok(slot)
        })
    }
    /// Another label for the account in a slot, and nothing else of it: what is known of its usage, the day it was
    /// signed in and whether it is off stay as they are (`put_account` is a new sign-in and starts those over).
    /// `false`: the slot holds no account. The saved login is not an account of the pool and keeps its name.
    pub fn set_label(&self, slot: i64, label: &str) -> Result<bool> {
        Ok(self.c.execute("update accounts set label=?1 where slot=?2 and slot>=0", params![label, slot])? == 1)
    }
    /// An account is turned off, or on again: a node that found no place at its limit then looks again (`seat_stuck`).
    /// One on an API key is on for agents only, and by its owner's yes to paying (`pay`), which this takes back.
    pub fn set_off(&self, slot: i64, off: bool) -> Result<bool> {
        if self.account(slot)?.is_some_and(|a| a.is_key()) {
            return if off { self.unpay(slot) } else { bail!("slot {slot} holds an API key, which is turned on with the amount that it may cost") };
        }
        if !off {
            self.c.execute("update seats set stuck=null", [])?;
        }
        Ok(self.c.execute("update accounts set off=?1 where slot=?2 and slot>=0", params![off as i64, slot])? == 1)
    }
    /// Take an account out of the pool. A seat that was pinned to it is pinned no longer: it has to go elsewhere,
    /// and where is kfk's to choose again.
    pub fn del_account(&self, slot: i64) -> Result<bool> {
        self.tx(|| {
            let gone = self.c.execute("delete from accounts where slot=?1 and slot>=0", [slot])? == 1;
            if gone {
                self.c.execute("update seats set pinned=0 where slot=?1", [slot])?;
                self.limits_leave(slot)?;
            }
            Ok(gone)
        })
    }
    /// Fold windows into those on an account's record (`usage::merge`). On the saved login a new mark of kfk's own takes
    /// the place of the one that stands, also when it ends sooner: its owner signs it in again without kfk, so that
    /// nothing takes the hour of a refused sign-in off there.
    pub fn record_windows(&self, slot: i64, wins: &Wins, model: &str) -> Result<()> {
        self.fold(slot, wins, model, false)
    }
    /// The same for what an account answered just now (`kfk check`): it stands also where it is lower than what is kept
    /// of the hours before (`note_limits`).
    pub fn record_answer(&self, slot: i64, wins: &Wins, model: &str) -> Result<()> {
        self.fold(slot, wins, model, true)
    }
    fn fold(&self, slot: i64, wins: &Wins, model: &str, asked: bool) -> Result<()> {
        if wins.is_empty() {
            return Ok(());
        }
        self.tx(|| {
            let cur: Option<String> = self.c.query_row("select windows from accounts where slot=?1", [slot], |r| r.get(0)).optional()?;
            let Some(cur) = cur else { return Ok(()) };
            let mut w = usage::parse(&cur);
            if slot == usage::LOGIN && wins.contains_key("blocked") {
                w.remove(&format!("blocked@{}", usage::fam(model)));
            }
            usage::merge(&mut w, wins, model);
            self.c.execute("update accounts set windows=?1, asof=?2 where slot=?3", params![serde_json::to_string(&w)?, now(), slot])?;
            self.note_limits(slot, wins, model, now(), asked)
        })
    }
    /// What an account said when it was asked with one small request on `model` (`kfk_engine::probe`), in one
    /// write: when it was asked and what it said, under the model's family.
    ///
    /// An account that answered (`ok`, `full`) has said how it stands for that family now: every window on record
    /// for the family, the `blocked` mark of an earlier refusal among them, gives way to the windows it reported,
    /// and a general window that it reported takes the place of the one on record. The windows of other families,
    /// and a general window that it did not report, stay. An account that did not (`auth`, `failed`) has said
    /// nothing of its windows: they stay as they are, with the time they were learned.
    ///
    /// A slot that holds no account is not written. Beside an answer, how full the account then was for the family
    /// is kept (`Probed::util`).
    pub fn record_probe(&self, slot: i64, model: &str, state: Said, wins: &Wins) -> Result<()> {
        let (fam, at) = (usage::fam(model), now());
        self.tx(|| {
            let cur = self.c.query_row("select windows, probed from accounts where slot=?1", [slot], |r| Ok((r.get::<_, Option<String>>(0)?, r.get::<_, Option<String>>(1)?))).optional()?;
            let Some((windows, probed)) = cur else { return Ok(()) };
            let mut util = None;
            if state.answered() {
                let mut w = usage::parse(&windows.unwrap_or_default());
                w.retain(|k, _| k.split_once('@').map(|scope| scope.1) != Some(fam));
                usage::merge(&mut w, wins, model);
                util = usage::util(&w, model, at).0;
                self.c.execute("update accounts set windows=?1, asof=?2 where slot=?3", params![serde_json::to_string(&w)?, at, slot])?;
                self.note_limits(slot, wins, model, at, true)?;
            }
            let mut p = usage::probes(&probed.unwrap_or_default());
            p.insert(fam.to_string(), Probed { at, state, util });
            self.c.execute("update accounts set probed=?1 where slot=?2", params![serde_json::to_string(&p)?, slot])?;
            Ok(())
        })
    }
    /// the account with the most headroom for `model`, counting live agents and seats as load
    pub fn pick_slot(&self, model: &str, exclude: &[i64], limit: f64, spread: &HashMap<i64, f64>) -> Result<Option<i64>> {
        let cands: Vec<Cand> = self.pool()?.into_iter().map(|a| Cand { slot: a.slot, off: a.off, wins: a.wins }).collect();
        let mut load = spread.clone();
        for s in self.list(&format!("select slot from runs where {}", crate::claim::AGENTS), [], |r| r.get::<_, i64>(0))? {
            *load.entry(s).or_default() += 3.0;
        }
        for s in self.list("select slot from seats where state='up' and slot is not null", [], |r| r.get::<_, i64>(0))? {
            *load.entry(s).or_default() += 5.0;
        }
        Ok(usage::pick(&cands, model, exclude, limit, &load, now()))
    }
}
