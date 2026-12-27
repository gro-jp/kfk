//! what agents do on an API key is paid by use: its owner's yes to that, up to an amount
use crate::{
    model::{Account, Paid, Run},
    Store,
};
use anyhow::{bail, Result};
use kfk_usage as usage;
use kfk_util::{dollars, now};
use rusqlite::params;

/// What a token costs where Claude Code gave no cost, in US dollars for each input-token equivalent (`Run::weighted`): 10
/// dollars a million, the dearest input price of a model that is served (the price list of Anthropic, 2026-12-28; an
/// output token costs five times its model's, and a cache write 1.25 times, as `weighted` has it).
const TOKEN_USD: f64 = 10.0 / 1_000_000.0;

/// The output tokens that are counted for each message besides, there: a message is on record as it begins, with next to
/// nothing of its output. (An agent's step has some hundreds.)
const UNSEEN_OUT: i64 = 1000;

/// What an attempt counts for of which nothing is known, in US dollars: one that is at work, and one that was cut off
/// before it said anything. So as many begin at once on a key as its amount has dollars left, and no more.
const AT_WORK_USD: f64 = 1.0;

/// Where an attempt goes that no subscription has room for (`Store::pick_key`).
pub(crate) enum Key {
    /// to the API key in this slot
    Slot(i64),
    /// to one whose amount is spoken for by what is at work on it: once some of that has ended
    Later,
    /// there is none for it
    None,
}

/// The price of what Claude Code gave no cost for: so many input-token equivalents, in so many messages.
pub fn priced(weighted: i64, messages: i64) -> f64 {
    (weighted + kfk_util::weighted(0, 0, 0, messages * UNSEEN_OUT)) as f64 * TOKEN_USD
}

/// Whether an address is one that kfk may keep and show: http(s), with no user, password or query in it.
pub fn is_plain(to: &str) -> bool {
    (to.starts_with("https://") || to.starts_with("http://")) && !to.contains(['@', '?', '#']) && !to.contains(char::is_whitespace)
}

impl Store {
    /// The owner's yes to paying for what agents do on the API key in a slot, up to `usd` dollars for the attempts that
    /// begin from now on; `to` is the address that the key may be sent to. One that was given before is replaced: the
    /// amount begins anew, and attempts at work belong to the yes that they began under. `false`: the slot holds no API key. (An address with a password or a query in it is refused: it is shown, and stands in the
    /// argument list of every agent.)
    pub fn pay(&self, slot: i64, usd: f64, to: &str) -> Result<bool> {
        if !(usd.is_finite() && usd > 0.0) {
            bail!("an amount in US dollars above 0 is needed");
        }
        if !is_plain(to) {
            bail!("the address that a key is sent to is http(s)://<host>, with no user, password or query in it");
        }
        let yes = "update accounts set paid_after=(select coalesce(max(id),0) from runs), paid_usd=?2, paid_to=?3, unpaid=null where slot=?1 and kind='key'";
        Ok(self.c.execute(yes, params![slot, usd, to])? == 1)
    }
    /// Its owner takes the yes back: no agent is started on the key from now on. `false`: the slot holds no API key.
    pub fn unpay(&self, slot: i64) -> Result<bool> {
        let no = "update accounts set off=1, paid_after=null, paid_usd=null, paid_to=null, unpaid=null where slot=?1 and kind='key'";
        Ok(self.c.execute(no, [slot])? == 1)
    }
    /// kfk takes the yes back, and keeps why: at an attempt that found the key unfit. Not one that was given after that
    /// attempt had begun: its owner has seen to the key since. `true`: the key was on, and is off now.
    pub fn stop_paying(&self, run: &Run, why: &str) -> Result<bool> {
        self.take_back(run.slot, run.id, run.task, why)
    }
    /// The yes to the key in a slot ends if it was given before run `before`: found at an attempt of `task`.
    fn take_back(&self, slot: i64, before: i64, task: i64, why: &str) -> Result<bool> {
        let stop = "update accounts set paid_after=null, paid_usd=null, paid_to=null, unpaid=?3 where slot=?1 and kind='key' and paid_after<?2";
        let was_on = self.c.execute(stop, params![slot, before, why])? == 1;
        if was_on {
            self.event(Some(task), "off", &format!("slot {slot}, an API key, by kfk: {why}"));
        }
        Ok(was_on)
    }
    /// What agents have cost on the API key in a slot since its owner's yes, in US dollars; 0 where there is none.
    ///
    /// Of each attempt what Claude Code gave as its cost (its own estimate at list price). One that was cut off before
    /// it gave any is counted by its tokens, on the high side (`priced`). One of which nothing is known counts a dollar:
    /// it is at work, or was cut off before it said anything. One that was refused before it did anything, or that
    /// started no agent, cost nothing.
    pub fn spent(&self, slot: i64) -> Result<f64> {
        let Some(paid) = self.account(slot)?.and_then(|a| a.paid) else { return Ok(0.0) };
        self.used(slot, &paid).map(|(over, at_work)| over + at_work)
    }
    /// The same in two parts: what is known to be spent, and what is counted for attempts at work of which nothing is
    /// known yet.
    fn used(&self, slot: i64, paid: &Paid) -> Result<(f64, f64)> {
        let runs = self.list("select * from runs where slot=?1 and id>?2", params![slot, paid.after], crate::rows::run)?;
        let (open, over): (Vec<&Run>, Vec<&Run>) = runs.iter().partition(|r| r.status == "running" && r.cost <= 0.0 && r.weighted() == 0);
        // (from 0 on: Rust's sum of nothing is a minus zero, which would be shown as one)
        let sum = |runs: Vec<&Run>| runs.into_iter().map(cost).fold(0.0, |a, b| a + b);
        Ok((sum(over), sum(open)))
    }
    /// The API key that an attempt of `task` goes to when no subscription has room for it (`pick_slot`): of those that
    /// their owner said yes to, the first that is not one of `exclude`, is not kept out for `model` by a mark, and has
    /// something left of its amount. One whose amount is spent loses its yes here, so this is asked in a transaction
    /// that is kept whatever it finds.
    pub(crate) fn pick_key(&self, task: i64, model: &str, exclude: &[i64]) -> Result<Key> {
        let mut found = Key::None;
        for a in self.pool()? {
            let Some(paid) = &a.paid else { continue };
            let (over, at_work) = self.used(a.slot, paid)?;
            if over >= paid.usd {
                self.take_back(a.slot, i64::MAX, task, &format!("the {} of its owner's yes are spent", dollars(paid.usd)))?;
            } else if exclude.contains(&a.slot) || usage::util(&a.wins, model, now()).0.is_some_and(|u| u >= 100.0) {
                continue;
            } else if over + at_work < paid.usd {
                return Ok(Key::Slot(a.slot));
            } else {
                found = Key::Later;
            }
        }
        Ok(found)
    }
}

/// The accounts of the pool that agents may run on: the subscriptions that are on, and the API keys that their owner said
/// yes to. (A node runs on none of the latter: `Account::off` holds for them.)
pub fn for_agents(pool: Vec<Account>) -> Vec<Account> {
    pool.into_iter().filter(|a| !a.off || a.paid.is_some()).collect()
}

/// what one attempt on an API key counts for (`Store::spent`)
fn cost(run: &Run) -> f64 {
    let begun = run.status == "running" || run.work.is_some() && run.status != "limit";
    match run.weighted() {
        _ if run.cost > 0.0 => run.cost,
        used if used > 0 => priced(used, run.turns),
        _ if begun => AT_WORK_USD,
        _ => 0.0,
    }
}
