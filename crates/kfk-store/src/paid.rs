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

/// What an attempt counts for that was cut off before it said anything, in US dollars.
const UNKNOWN_USD: f64 = 1.0;

/// For how long after an attempt's end what it cost may still be on its way to its record, in seconds: whoever stops one
/// ends it on record first, and reads what it used once its agent has gone.
const SETTLES_S: f64 = 60.0;

/// Less than this is no money, in US dollars: Claude Code is given a limit in whole cents, and this would be none.
const NOTHING: f64 = 0.005;

/// How an owner's yes to an API key stands (`Store::stand`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stand {
    /// what agents have cost since it was given, in US dollars
    pub spent: f64,
    /// how many attempts are at work, whose cost nobody knows yet
    pub at_work: usize,
    /// what is set aside of the amount for them, in US dollars
    pub aside: f64,
    /// what is spent has come to the amount: no agent is started any more, though the yes may stand until that is noticed
    pub used_up: bool,
}

/// Up to how much one attempt on an API key may cost (`Store::allowed`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Allowed {
    pub usd: f64,
    /// that is what was left of the amount, and less than an attempt is given otherwise
    pub rest: bool,
}

/// what a task says that waits for a place on the API key in a slot (`Gate::Spoken`)
pub fn spoken(slot: i64) -> String {
    format!("{SPOKEN} for the API key in slot {slot}, beside what is set aside for the agents at work on it, is less than one may cost")
}
const SPOKEN: &str = "waiting: what is left of the amount";

/// Where an attempt goes that no subscription has room for (`Store::pick_key`).
pub(crate) enum Key {
    /// to the API key in this slot, where it may cost so many US dollars
    Slot(i64, f64),
    /// to the one in this slot, once some of what is at work there has ended: beside what is set aside for that, too little
    /// is left
    Later(i64),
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
        if !(usd.is_finite() && usd >= 0.01) {
            bail!("an amount in US dollars is needed, of 0.01 at the least");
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
    /// How the yes to the key of an account stands; nothing spent and nothing at work where there is none.
    ///
    /// Of each attempt since the yes what Claude Code gave as its cost (its own estimate at list price). One that was cut
    /// off before it gave any is counted by its tokens (`priced`): mostly more than it cost, and less where its last steps
    /// were long. One that was cut off before it said anything counts as a dollar; one that was refused before it did
    /// anything, or that started no agent, cost nothing. For one at work as much is set aside as it was given to spend
    /// (`allowed`), as Claude Code ends it there: whatever `key_run_usd` is by now. So attempts that are at work together
    /// come to no more than the amount, but for the last step of each.
    pub fn stand(&self, a: &Account) -> Result<Stand> {
        let Some(paid) = &a.paid else { return Ok(Stand { spent: 0.0, at_work: 0, aside: 0.0, used_up: false }) };
        let (spent, open) = self.used(a.slot, paid)?;
        Ok(Stand { spent, at_work: open.len(), aside: open.iter().sum::<f64>() + 0.0, used_up: paid.usd - spent < NOTHING })
    }
    /// Up to how much an attempt on a key may cost, as it was found when it began (`pick_key`) and is on record with it.
    pub fn allowed(&self, run: &Run) -> Allowed {
        let each = self.key_run_usd();
        let usd = run.allowed.unwrap_or(each);
        Allowed { usd, rest: usd < each }
    }
    fn key_run_usd(&self) -> f64 {
        self.goes_by("key_run_usd") as f64
    }
    /// What is known to be spent since a yes, and what each attempt was given to spend whose cost is not known yet: of those
    /// at work, and those that were stopped a moment ago.
    fn used(&self, slot: i64, paid: &Paid) -> Result<(f64, Vec<f64>)> {
        let runs = self.list("select * from runs where slot=?1 and id>?2", params![slot, paid.after], crate::rows::run)?;
        let settled = now() - SETTLES_S;
        let open = |r: &&Run| r.cost <= 0.0 && r.weighted() == 0 && (r.status == "running" || r.work.is_some() && r.status != "limit" && r.ended.is_some_and(|end| end > settled));
        let (open, over): (Vec<&Run>, Vec<&Run>) = runs.iter().partition(open);
        // (from 0 on: Rust's sum of nothing is a minus zero, which would be shown as one)
        Ok((over.into_iter().map(cost).fold(0.0, |a, b| a + b), open.into_iter().map(|r| self.allowed(r).usd).collect()))
    }
    /// The yes to the key in a slot is over once its amount is used: found at an attempt of `task`. `true`: it was on, and
    /// is off now. (Not one that was given while this looked: that is another yes, with an amount of its own.)
    pub fn settle(&self, slot: i64, task: i64) -> Result<bool> {
        let Some(paid) = self.account(slot)?.and_then(|a| a.paid) else { return Ok(false) };
        Ok(paid.usd - self.used(slot, &paid)?.0 < NOTHING && self.take_back(slot, paid.after + 1, task, &format!("the {} that its owner said yes to are used up", dollars(paid.usd)))?)
    }
    /// The API key that an attempt of `task` goes to when no subscription has room for it (`pick_slot`), and up to how much
    /// it may cost there: of those that their owner said yes to, the first that is not one of `exclude`, is not kept out
    /// for `model` by a mark, and has `key_run_usd` left of its amount that is not set aside. Where less is left on each, an
    /// attempt begins on one of them only if nothing else is at work there: then it is the last of the amount. Else what is
    /// at work may well leave more than that, and an agent that is ended half-way has cost money for nothing. A key whose
    /// amount is used loses its yes here, so this is asked in a transaction that is kept whatever it finds.
    pub(crate) fn pick_key(&self, task: i64, model: &str, exclude: &[i64]) -> Result<Key> {
        let (each, mut found) = (self.key_run_usd(), Key::None);
        for a in self.pool()? {
            let Some(usd) = a.paid.as_ref().map(|p| p.usd) else { continue };
            if self.settle(a.slot, task)? || exclude.contains(&a.slot) || usage::util(&a.wins, model, now()).0.is_some_and(|u| u >= 100.0) {
                continue;
            }
            let stand = self.stand(&a)?;
            let left = usd - stand.spent - stand.aside;
            found = match found {
                _ if left + NOTHING >= each => return Ok(Key::Slot(a.slot, each)),
                Key::Slot(..) => found,
                _ if stand.at_work == 0 && left >= NOTHING => Key::Slot(a.slot, left),
                Key::None => Key::Later(a.slot),
                Key::Later(_) => found,
            };
        }
        Ok(found)
    }
    /// The tasks that wait for a place on an API key (`spoken`). (`result` is what a task says now: one that was put back in
    /// the queue as it waited has lost that, and keeps `said`.)
    pub fn spoken_tasks(&self) -> Result<Vec<i64>> {
        self.list("select id from tasks where status='running' and result=said and substr(said,1,length(?1))=?1", [SPOKEN], |r| r.get(0))
    }
}

/// The accounts of the pool that agents may run on: the subscriptions that are on, and the API keys that their owner said
/// yes to. (A node runs on none of the latter: `Account::off` holds for them.)
pub fn for_agents(pool: Vec<Account>) -> Vec<Account> {
    pool.into_iter().filter(|a| !a.off || a.paid.is_some()).collect()
}

/// what one attempt on an API key counts for that is over (`Store::stand`)
fn cost(run: &Run) -> f64 {
    match run.weighted() {
        _ if run.cost > 0.0 => run.cost,
        used if used > 0 => priced(used, run.turns),
        _ if run.work.is_some() && run.status != "limit" => UNKNOWN_USD,
        _ => 0.0,
    }
}
