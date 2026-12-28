//! Asking the accounts how full they are, and the account a node is put on.
//!
//! One small request on a node's model (`kfk_engine::probe`, about 400 input tokens) says how an account stands
//! for that model, the window of the model's own family included, which a node's status line never shows. kfk asks
//! every account before it places a node (`place`), and diwan asks while nodes run (`sweep`). The choice itself is
//! `kfk_usage::pick_node`; agents are placed by `kfk_usage::pick`, which none of this changes.
use crate::prelude::*;
use kfk_engine::{probe_many, Question, KEPT_OUT_S};
use kfk_store::Account;
use kfk_usage::{fam, fmt_for, pick_node, standing, Choice, Need, NodeCand, Said, Tier, FAMILIES};
use kfk_util::{reset_at, until};
use std::time::Duration;

/// how many accounts are asked at the same time
pub const AT_ONCE: usize = 8;
/// how long one question may take
pub const EACH: Duration = Duration::from_secs(30);
/// how long all the questions of one round may take together
pub const ALL: Duration = Duration::from_secs(60);
/// A node at its limit has its account asked again when its last answer is older than this, in seconds: an answer
/// that was refused, or none, cost nothing. Not an answer that was served while the limit was on the node's screen,
/// nor one that was served at node_max_util or above: those cost tokens, and are taken until they are as old as
/// probe_fresh_s.
pub const RECHECK_S: f64 = 60.0;

/// What the questions about one model family found.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Asked {
    pub fam: String,
    /// how many accounts were asked
    pub asked: usize,
    /// answered, and below node_max_util for the family
    pub room: usize,
    /// answered, and at node_max_util or refused for a limit
    pub full: usize,
    /// their token was refused
    pub signin: usize,
    /// gave no answer
    pub failed: usize,
    /// why the first of those gave none
    pub why: String,
    /// were not asked at all: the time for all the questions was over before their turn came. Nothing is put on
    /// record for them, so they are asked the next time, and they do not count among those that were asked.
    pub unasked: usize,
    /// why they were not asked
    pub late: String,
}

impl Asked {
    /// `asked 3 accounts about fable: 2 have room, 1 is full`; and `; 6 were not asked (<why>)` after it
    pub fn line(&self) -> String {
        let n = |n: usize, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
        let said = [(self.room, "has room", "have room"), (self.full, "is full", "are full"), (self.signin, "needs a sign-in", "need a sign-in"), (self.failed, "gave no answer", "gave no answer")];
        let mut parts: Vec<String> = said.iter().filter(|x| x.0 > 0).map(|x| n(x.0, x.1, x.2)).collect();
        if let Some(last) = parts.last_mut().filter(|_| self.failed > 0) {
            *last += &format!(" ({})", self.why);
        }
        let head = format!("asked {} about {}", n(self.asked, "account", "accounts"), self.fam);
        let said = if parts.is_empty() { head } else { format!("{head}: {}", parts.join(", ")) };
        let unasked = if self.unasked > 0 { format!("; {} ({})", n(self.unasked, "was not asked", "were not asked"), self.late) } else { String::new() };
        format!("{said}{unasked}")
    }
}

/// What one round of questions found.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Warmed {
    /// by model family, in the order the families were given
    pub fams: Vec<Asked>,
    /// the token store could not be read, and why: nobody was asked
    pub vault: Option<String>,
}

impl Warmed {
    /// a line for each family that something was asked about, and one for a token store that cannot be read
    pub fn lines(&self) -> Vec<String> {
        let mut out: Vec<String> = self.vault.iter().map(|e| format!("no account was asked: the token store cannot be read ({e})")).collect();
        out.extend(self.fams.iter().map(Asked::line));
        out
    }
    /// why no account answered about the family of `model`, as these questions say it
    fn why(&self, model: &str) -> Option<&str> {
        self.fams.iter().find(|x| x.fam == fam(model) && !x.why.is_empty()).map(|x| x.why.as_str())
    }
}

/// Ask every question (`AT_ONCE` at a time, each for at most `EACH`, all for at most `all`), put every answer on
/// record, and count what they said, by family. A question that the time for all of them cut off before it was
/// put is not put on record: nothing is known of that account, and it is asked the next time. Never inside a
/// transaction of the store: this takes seconds.
fn ask(s: &Store, asks: &[Question], all: Duration) -> Result<Vec<Asked>> {
    let lim = s.cfgi("node_max_util") as f64;
    let mut out: Vec<Asked> = vec![];
    for (q, a) in asks.iter().zip(probe_many(asks, AT_ONCE, EACH, all)) {
        let f = fam(&q.model);
        if !out.iter().any(|x| x.fam == f) {
            out.push(Asked { fam: f.to_string(), ..Default::default() });
        }
        let x = out.iter_mut().find(|x| x.fam == f).expect("its family was just added");
        if !a.asked {
            x.unasked += 1;
            if x.late.is_empty() {
                x.late = a.why.strip_prefix("not asked: ").unwrap_or(&a.why).to_string();
            }
            continue;
        }
        s.record_probe(q.slot, &q.model, a.state, &a.wins)?;
        // (and what the model takes there: a node that starts on the account takes its session up only where it fits)
        s.window_seen(&q.model, q.slot, a.window)?;
        x.asked += 1;
        match a.state {
            // as the account now stands on record for the family: served, and at the limit for nodes, is full too
            Said::Ok | Said::Full if s.account(q.slot)?.and_then(|acct| usage::util(&acct.wins, &q.model, now()).0).unwrap_or(0.0) < lim => x.room += 1,
            Said::Ok | Said::Full => x.full += 1,
            Said::Auth => x.signin += 1,
            Said::Failed => {
                x.failed += 1;
                if x.why.is_empty() {
                    x.why = a.why;
                }
            }
        }
    }
    Ok(out)
}

/// The accounts of `pool` that are on, each with its token; one that holds none is left out. An error: the token
/// store cannot be read, which is not that no account holds a token.
fn tokens(vault: &dyn Vault, pool: Vec<Account>) -> Result<Vec<(Account, Token)>> {
    let mut out = vec![];
    for a in pool.into_iter().filter(|a| !a.off) {
        if let Some(tok) = token_of(vault, a.slot)? {
            out.push((a, tok));
        }
    }
    Ok(out)
}

/// Ask every account that is on and holds a token about each model family of `models` whose last question to it
/// is older than `max_age` seconds, whatever it said then, and put every answer on record.
pub fn warm(s: &Store, vault: &dyn Vault, models: &[&str], max_age: f64) -> Result<Warmed> {
    warm_within(s, vault, models, max_age, ALL)
}

/// `warm`, with `all` for all the questions together (`ALL` there)
pub fn warm_within(s: &Store, vault: &dyn Vault, models: &[&str], max_age: f64, all: Duration) -> Result<Warmed> {
    let mut one: Vec<&str> = vec![];
    for m in models.iter().copied() {
        if !one.iter().any(|x| fam(x) == fam(m)) {
            one.push(m);
        }
    }
    let toks = match tokens(vault, s.pool()?) {
        Ok(toks) => toks,
        Err(e) => return Ok(Warmed { fams: vec![], vault: Some(e.to_string()) }),
    };
    let t = now();
    let mut asks = vec![];
    for (a, tok) in &toks {
        for m in one.iter().filter(|m| a.probed_for(m).is_none_or(|p| t - p.at > max_age)) {
            asks.push(Question { slot: a.slot, tok: Some(tok.clone()), model: m.to_string() });
        }
    }
    Ok(Warmed { fams: ask(s, &asks, all)?, vault: None })
}

/// Where a seat was put, and why.
#[derive(Debug, Clone, PartialEq)]
pub struct Placed {
    /// the slot it is on now; `None`: it has none yet, and is given one as its node starts
    pub slot: Option<i64>,
    /// the slot it was on
    pub was: Option<i64>,
    /// how the account it is on stands for its model; `None`: there was nothing to choose from
    pub tier: Option<Tier>,
    /// where it is and why, in one line
    pub why: String,
    /// worth telling the owner: it moved, or it is on an account that is not known to have room for it
    pub note: bool,
    /// at least one account that is on and holds a token has answered about the seat's model family lately (since
    /// `Need::known_since`): how full it is, is known
    pub known: bool,
    /// Nothing can be started on the accounts that are on, and why: nothing was changed, and no node is to be started
    /// on this. `why` says so too.
    pub barred: Option<Barred>,
}

impl Placed {
    pub fn moved(&self) -> bool {
        self.slot != self.was
    }
}

/// `slot 0`, or `the saved login`
fn on(slot: i64) -> String {
    if slot == LOGIN { "the saved login".to_string() } else { format!("slot {slot}") }
}

/// `cos stays on slot 0`; a seat without a slot gets one as it starts, and so does one whose slot holds no account
/// of `pool` any more
fn stays(name: &str, slot: Option<i64>, pool: &[Account]) -> String {
    match slot {
        None => format!("{name} gets an account as it starts"),
        Some(n) if n != LOGIN && !pool.iter().any(|a| a.slot == n) => format!("{name} was on slot {n}, which holds no account any more; it gets one as it starts"),
        Some(n) => format!("{name} stays on {}", on(n)),
    }
}

/// an answer from before this moment is too old for a node to be placed by: probe_fresh_s ago, and two minutes
fn known_since(s: &Store, t: f64) -> f64 {
    t - s.cfgi("probe_fresh_s") as f64 - 120.0
}

/// ` until Sat 18:00`, or nothing when it is not known
fn till(reset: Option<f64>) -> String {
    reset.map(|r| format!(" until {}", until(Some(r)))).unwrap_or_default()
}

/// Put a seat on the account that suits its node best now (`kfk_usage::pick_node`), after asking every account
/// about the seat's model whose answer is older than the setting probe_fresh_s: so the choice is made on fresh
/// answers. `away`: the seat is to leave the account it is on, for one of this tier or better. See `place_asked`.
pub fn place(s: &Store, vault: &dyn Vault, name: &str, away: Option<Tier>) -> Result<Placed> {
    let seat = s.seat(name)?.ok_or_else(|| anyhow!("no seat {name} (kfk seat ls)"))?;
    let asked = warm(s, vault, &[&seat.model], s.cfgi("probe_fresh_s") as f64)?;
    place_asked(s, vault, name, away, &asked)
}

/// `place`, on what is on record: nobody is asked here. `asked` is what was asked just before, which says why no
/// account answered, where none did.
///
/// The candidates are the accounts that are on and hold a token; an account counts the other nodes that are up on
/// it. A new slot is put on record, with a `swap` event, and a seat that was pinned and has to leave its account
/// is pinned no longer. When no account is on the seat is put on the saved login (`ensure_slot`), and with `away` it
/// stays where it is. When the token store cannot be read, or none of the accounts that are on holds a token, nothing
/// is changed, and `barred` says that no node is to be started on this. (With `away`, a seat whose account is still in
/// the pool only stays where it is where no other holds a token, and `barred` is not set.)
pub fn place_asked(s: &Store, vault: &dyn Vault, name: &str, away: Option<Tier>, asked: &Warmed) -> Result<Placed> {
    let p = put(s, vault, name, away, asked)?;
    if p.tier.is_some() && p.moved() {
        s.event(None, "swap", &p.why);
    }
    Ok(p)
}

/// `place_asked` without its `swap` event: the caller says where the seat went
fn put(s: &Store, vault: &dyn Vault, name: &str, away: Option<Tier>, asked: &Warmed) -> Result<Placed> {
    let seat = s.seat(name)?.ok_or_else(|| anyhow!("no seat {name} (kfk seat ls)"))?;
    let (pool, f, t) = (s.pool()?, fam(&seat.model).to_string(), now());
    let here = |why: String, note: bool| Placed { slot: seat.slot, was: seat.slot, tier: None, why, note, known: false, barred: None };
    let no_start = |b: Barred| Placed { barred: Some(b.clone()), ..here(format!("{b}; {}", stays(name, seat.slot, &pool)), true) };
    let toks = match tokens(vault, pool.clone()) {
        Ok(toks) => toks,
        Err(e) => return Ok(no_start(Barred::Unread(e.to_string()))),
    };
    // (to leave an account of the pool there has to be another; a seat whose account was removed has none to leave)
    if toks.is_empty() && away.is_some() && pool.iter().any(|a| Some(a.slot) == seat.slot) {
        return Ok(here(format!("no other account is on and holds a token; {}", stays(name, seat.slot, &pool)), true));
    }
    if toks.is_empty() {
        if let Some(b) = barred(vault, &pool) {
            return Ok(no_start(b));
        }
        let slot = ensure_slot(s, vault, &seat)?;
        let to = if Some(slot) == seat.slot { stays(name, Some(slot), &pool) } else { format!("{name} goes to {}", on(slot)) };
        return Ok(Placed { slot: Some(slot), why: format!("no account in the pool is on; {to}"), note: !pool.is_empty(), ..here(String::new(), false) });
    }
    let seats = s.seats()?;
    let others = |slot: i64| seats.iter().filter(|x| x.seat != name && x.state == "up" && x.slot == Some(slot)).count();
    let cands: Vec<NodeCand> = toks.iter().map(|(a, _)| NodeCand { slot: a.slot, wins: a.wins.clone(), probed: a.probed_for(&seat.model), others: others(a.slot) }).collect();
    let need = Need { model: &seat.model, cur: seat.slot, pinned: seat.pinned, lim: s.cfgi("node_max_util") as f64, known_since: known_since(s, t), now: t, away: away.is_some(), worst: away };
    let known = cands.iter().any(|c| standing(c, &need).tier.known());
    let Some(c) = pick_node(&cands, &need) else {
        return Ok(Placed { known, ..here(format!("no other account is known to have room for {f}; {}", stays(name, seat.slot, &pool)), true) });
    };
    let why = said(&seat, &c, &cands, &need, asked, &pool);
    if !c.kept {
        s.seat_slot(name, c.slot)?;
        if seat.pinned {
            s.seat_pin(name, false)?;
        }
    }
    Ok(Placed { slot: Some(c.slot), was: seat.slot, tier: Some(c.tier), why, note: !c.kept || !c.tier.has_room(), known, barred: None })
}

/// the line that says where a seat is put and why
fn said(seat: &Seat, c: &Choice, cands: &[NodeCand], need: &Need, asked: &Warmed, pool: &[Account]) -> String {
    let (name, f) = (seat.seat.as_str(), fam(&seat.model));
    let wins = |slot: i64| pool.iter().find(|a| a.slot == slot).map(|a| fmt_for(&a.wins, &seat.model, need.now)).filter(|w| w != "-").unwrap_or_else(|| "nothing known yet".to_string());
    let verb = if c.kept { "stays on" } else { "goes to" };
    let pin = if seat.pinned && c.kept { "; it is pinned there" } else { "" };
    let was = if c.kept { String::new() } else { left(seat, c, pool, need) };
    if !c.known {
        let by = if c.kept { String::new() } else { format!(", by what was known before ({})", wins(c.slot)) };
        // (every token refused: a sign-in is what is missing, and nothing that the question could say)
        if cands.iter().all(|x| standing(x, need).tier == Tier::SignIn) {
            let slots: Vec<i64> = cands.iter().map(|x| x.slot).collect();
            return format!("every account's token was refused ({}); {name} {verb} slot {}{by}{pin}{was}", sign_in(&slots), c.slot);
        }
        let why = asked.why(&seat.model).map_or_else(|| " when it was last asked".to_string(), |w| format!(" ({w})"));
        return format!("no account answered about {f}{why}; {name} {verb} slot {}{by}{pin}{was}", c.slot);
    }
    match c.tier {
        Tier::Own | Tier::Shared | Tier::Tight => format!("{name} {verb} slot {} ({}){pin}{was}", c.slot, wins(c.slot)),
        Tier::Unread => {
            let none = if pin.is_empty() { format!("no account is known to have room for {f}; ") } else { String::new() };
            format!("{none}{name} {verb} slot {}, which has not answered about {f}{pin}{was}", c.slot)
        }
        // (a sign-in that is needed everywhere is known nowhere: that is said above)
        Tier::Full | Tier::SignIn => {
            let all = if cands.iter().all(|x| standing(x, need).tier == Tier::Full) { "every account is full" } else { "no account has room" };
            format!("{all} for {f}; {name} {verb} slot {}, the first to reset ({}){pin}{was}", c.slot, until(c.reset))
        }
    }
}

/// `; it was on slot 0, which is full for fable until Sat 18:00`: the account a seat leaves, and how it stood
fn left(seat: &Seat, c: &Choice, pool: &[Account], need: &Need) -> String {
    let f = fam(&seat.model);
    let Some(slot) = seat.slot else { return String::new() };
    let how = match (slot, c.was, pool.iter().find(|a| a.slot == slot)) {
        (LOGIN, ..) => "it was on the saved login".to_string(),
        (_, Some(st), Some(a)) => match st.tier {
            Tier::Full => format!("it was on slot {slot}, which is full for {f}{}", till(st.reset)),
            Tier::SignIn => format!("it was on slot {slot}, whose token was refused (kfk auth {slot})"),
            Tier::Unread => format!("it was on slot {slot}, which has not answered about {f}"),
            Tier::Own | Tier::Shared | Tier::Tight => format!("it was on slot {slot} ({})", fmt_for(&a.wins, &seat.model, need.now)),
        },
        (_, _, None) => format!("slot {slot}, where it was, holds no account any more"),
        (_, _, Some(a)) if a.off => format!("it was on slot {slot}, which is off"),
        _ => format!("it was on slot {slot}, which holds no token"),
    };
    format!("; {how}{}", if seat.pinned { "; it was pinned there, and is not any more" } else { "" })
}

/// Ask one account about `model` now and put the answer on record. Whether it answered (`ok` or `full`), and the
/// line that says what it said: an account that holds no token, or whose token cannot be read, is not asked, and
/// gives no answer.
fn ask_one(s: &Store, vault: &dyn Vault, slot: i64, model: &str) -> Result<(bool, Option<String>)> {
    let Ok(Some(tok)) = token_of(vault, slot) else { return Ok((false, None)) };
    let asked = ask(s, &[Question { slot, tok: Some(tok), model: model.to_string() }], ALL)?;
    Ok((asked[0].room + asked[0].full > 0, Some(asked[0].line())))
}

/// What `off_limit` did about a node.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct OffLimit {
    /// a line for diwan's log when accounts were asked about the node: what they said, and why they were asked
    pub said: Option<String>,
    /// why the node is moved, and where it was put (on record already); `None`: it stays
    pub moved: Option<(String, Placed)>,
}

/// The slot a node runs on: that of its open session, which its process put on record as it started. A seat can be
/// given another slot while its node runs (`kfk seat set`, `kfk swap --no-restart`), for its next start. Without
/// an open session, the seat's slot.
pub fn running_slot(s: &Store, seat: &Seat) -> Result<Option<i64>> {
    let open = match seat.sid.as_deref() {
        Some(sid) => s.session(sid)?.filter(|x| x.ended.is_none()).and_then(|x| x.slot),
        None => None,
    };
    Ok(open.or(seat.slot))
}

/// A node's screen shows a limit that is new there, and the account it ran on (`run`: `running_slot` as the round began,
/// as the node may be swapped meanwhile), asked about the node's model in this round (from `since` on: `off_limit`),
/// gave no answer: then nothing is on record that keeps other work off that account, and a node
/// that left it would be sent back. So it is marked as full for the family of the node's model, as an account that
/// refused an agent and named no window is (`blocked`), until the limit resets by what the screen says, or for
/// `KEPT_OUT_S` where that cannot be read. An answer about the family takes the mark off (`Store::record_probe`).
/// Not where the notice names another family: the account was not asked about that one. Nor the saved login, which no
/// question of diwan's is put to. Nor for a limit that was on the screen before: its time may have passed since. What was marked is said, for diwan's log.
pub fn mark_full(s: &Store, seat: &Seat, run: Option<i64>, notice: &LimitNotice, since: f64) -> Result<Option<String>> {
    let (f, named) = (fam(&seat.model), notice.name.as_deref().unwrap_or_default().to_lowercase());
    let not_it = seat.note == Wait::Limit.note() || named != f && FAMILIES.contains(&named.as_str());
    let Some(slot) = run.filter(|x| *x != LOGIN && !not_it) else { return Ok(None) };
    let probed = s.account(slot)?.and_then(|a| a.probed_for(&seat.model));
    if !probed.is_some_and(|p| p.at >= since && p.state == Said::Failed) {
        return Ok(None);
    }
    let end = notice.resets.as_deref().and_then(|said| reset_at(said, now())).unwrap_or(now() + KEPT_OUT_S);
    let mark = Win { util: Some(100.0), status: Some("rejected".into()), reset: Some(end) };
    s.record_windows(slot, &[("blocked".to_string(), mark)].into_iter().collect(), &seat.model)?;
    // (one that stood there and ends later still stands)
    let stands = s.account(slot)?.and_then(|a| a.wins.get(&format!("blocked@{f}"))?.reset);
    Ok(Some(format!("{} is left alone for {f}{}: {} is at a limit there, and the account gave no answer", on(slot), till(stands), seat.seat)))
}

/// A node whose screen shows a usage limit (`screen`), or whose account is at node_max_util for its model by what
/// is on record; its account is the one it runs on (`running_slot`). That account is asked about the node's model
/// first: always when the limit is on the screen for the first time (the note of the round before is not that
/// one), and after that when its last answer is older than `RECHECK_S`, or older than the setting probe_fresh_s
/// when it was served while the limit was on the screen, or served at node_max_util or above. The node is moved
/// when the account is at the limit after that, and on the screen alone only when the account gave no answer (the
/// words on a screen are no proof). A limit that stays on the screen after its account
/// answered that it has room is a question on the screen that nobody has answered.
///
/// It goes to an account that answered with room and has no other node on it, or other nodes (tiers 1 and 2);
/// when there is none, it stays. Moved on the screen alone, when no account has answered about the node's family
/// lately (its own included), it goes where it went before: to the account with the most headroom by what is on
/// record, of those that hold a token and whose token was not refused lately. (What is on record alone moves it to
/// no account that has not answered.) A node that runs on another slot than its seat's, which was set for its next
/// start, goes where it would go if it started now (`place_asked`): to that slot while it has room, if it is pinned.
///
/// When it finds no place, and every other account that is on and holds a token has said lately how it stands for
/// the model (or that its token is refused), the seat is marked (`Store::seat_stuck`): they are asked for it again,
/// and it is placed again, only once probe_every_s has passed since (0: not by this), or when a limit is on its
/// screen for the first time. An account that was not asked in time, or gave no answer, may have room: while there
/// is one, the seat is not marked, and that account is asked again as any is (at once, or once its answer is older
/// than probe_fresh_s). The mark is taken off when its node starts or moves, and when its account answers that it
/// is below the limit.
///
/// What was asked on the way is said in a line for diwan's log, also when the node stays.
pub fn off_limit(s: &Store, vault: &dyn Vault, seat: &Seat, screen: bool) -> Result<OffLimit> {
    off_limit_within(s, vault, seat, screen, ALL)
}

/// `off_limit`, with `all` for all the questions to the other accounts together (`ALL` there)
pub fn off_limit_within(s: &Store, vault: &dyn Vault, seat: &Seat, screen: bool, all: Duration) -> Result<OffLimit> {
    let (lim, name, f, fresh) = (s.cfgi("node_max_util") as f64, seat.seat.as_str(), fam(&seat.model), s.cfgi("probe_fresh_s") as f64);
    let run = running_slot(s, seat)?;
    let slot = run.unwrap_or(LOGIN);
    let util = || -> Result<(Option<f64>, Option<f64>)> { Ok(s.account(slot)?.map_or((None, None), |a| usage::util(&a.wins, &seat.model, now()))) };
    // (below the limit: not stuck, whatever it was)
    let below = || -> Result<OffLimit> {
        if seat.stuck.is_some() {
            s.seat_stuck(name, None)?;
        }
        Ok(OffLimit::default())
    };
    if !screen && !util()?.0.is_some_and(|u| u >= lim) {
        return below();
    }
    let mut lines: Vec<String> = vec![];
    let probed = s.account(slot)?.and_then(|a| a.probed_for(&seat.model));
    // (A limit that is on the screen for the first time has its account asked, whatever it said before. After that,
    // an answer that was served is taken until it is as old as probe_fresh_s when it was given while the limit was
    // on the screen (a limit that stays on the screen of a node whose account has room is a question nobody has
    // answered), or when it was at the limit itself: a question that is served costs tokens. Any other is taken for
    // RECHECK_S: a refused one cost nothing, and an account that was served below the limit, and is at it now by
    // what came after (a node's status line), is asked whether it is.)
    let first = screen && seat.note != Wait::Limit.note();
    let long = probed.is_some_and(|p| p.state == Said::Ok && (screen || p.util.is_some_and(|u| u >= lim)));
    let last = probed.filter(|p| !first && now() - p.at <= if long { fresh } else { RECHECK_S });
    let answered = match last {
        Some(p) => p.state.answered(),
        None => {
            let (answered, line) = ask_one(s, vault, slot, &seat.model)?;
            lines.extend(line);
            answered
        }
    };
    let because = if screen { "whose screen shows a usage limit" } else { "whose account is at the limit for nodes by what is on record" };
    let said = |lines: &[String]| (!lines.is_empty()).then(|| format!("{} (for {name}, {because})", lines.join("; ")));
    let (u, reset) = util()?;
    let why = match u {
        Some(u) if u >= lim => format!("its account reached {}% of a usage window for {f}", u as i64),
        _ if screen && !answered => "its screen shows a usage limit, and its account gave no answer".to_string(),
        _ => return Ok(OffLimit { said: said(&lines), ..below()? }),
    };
    let every = s.cfgi("probe_every_s") as f64;
    if !first && seat.stuck.is_some_and(|at| every <= 0.0 || now() - at < every) {
        return Ok(OffLimit { said: said(&lines), moved: None });
    }
    let asked = warm_within(s, vault, &[&seat.model], fresh, all)?;
    lines.extend(asked.lines());
    // (an account has said how it stands lately: it answered, or its token was refused)
    let since = known_since(s, now());
    let said_lately = |a: &Account| a.probed_for(&seat.model).is_some_and(|p| p.at >= since && p.state != Said::Failed);
    // (No place found. Marked only when every other account that is on and holds a token has said how it stands:
    // one that was not asked in time, or gave no answer, is asked again as any is, and may have room.)
    let stuck = |lines: &[String]| -> Result<OffLimit> {
        let unsaid = s.pool()?.into_iter().filter(|a| !a.off && Some(a.slot) != run && !said_lately(a)).any(|a| holds_token(vault, a.slot));
        if !unsaid && asked.fams.iter().all(|x| x.unasked == 0) {
            s.seat_stuck(name, Some(now()))?;
        }
        Ok(OffLimit { said: said(lines), moved: None })
    };
    // (a store that cannot be read says nothing of the accounts; where none of them holds a token, there is no place)
    let nowhere = |why: &Barred, mut lines: Vec<String>| match why {
        Barred::Unread(_) => Ok(OffLimit { said: said(&lines), moved: None }),
        Barred::NoToken(_) => {
            lines.push(format!("{why}; {name} stays on {}", on(slot)));
            stuck(&lines)
        }
    };
    if run != seat.slot {
        let p = put(s, vault, name, None, &asked)?;
        if let Some(b) = &p.barred {
            return nowhere(b, lines);
        }
        let Some(new) = p.slot.filter(|x| Some(*x) != run) else { return stuck(&lines) };
        let ran = match u {
            Some(u) if u >= lim => format!("which is full for {f}{}", till(reset)),
            _ => "which gave no answer".to_string(),
        };
        let line = if Some(new) == seat.slot {
            format!("{name} goes to {}, which was set for it; it ran on {}, {ran}", on(new), on(slot))
        } else {
            // (the seat leaves the slot that was set for it: that is a swap, and a pin there is taken off)
            let wins = s.account(new)?.map(|a| fmt_for(&a.wins, &seat.model, now())).unwrap_or_default();
            let set = seat.slot.map(|x| format!(" and not to {}, which was set for it", on(x))).unwrap_or_default();
            let pin = seat.slot.filter(|_| seat.pinned).map(|x| format!("; it was pinned to {}, and is not any more", on(x))).unwrap_or_default();
            let line = format!("{name} goes to {} ({wins}){set}; it ran on {}, {ran}{pin}", on(new), on(slot));
            s.event(None, "swap", &line);
            line
        };
        return Ok(OffLimit { said: said(&lines), moved: Some((why, Placed { slot: Some(new), was: run, why: line, note: true, ..p })) });
    }
    let p = place_asked(s, vault, name, Some(Tier::Shared), &asked)?;
    if p.moved() {
        return Ok(OffLimit { said: said(&lines), moved: Some((why, p)) });
    }
    // (a seat whose account is in the pool stays there, whatever is to be said of the others: `place_asked`)
    if let Some(b) = p.barred.clone().or_else(|| barred(vault, &s.pool().ok()?).filter(|b| matches!(b, Barred::NoToken(_)))) {
        return nowhere(&b, lines);
    }
    if answered || !screen || p.known {
        return stuck(&lines);
    }
    // (none has answered with room or full lately, so what is left out besides is one whose token was refused)
    let without: Vec<i64> = s.pool()?.iter().filter(|a| Some(a.slot) == run || !holds_token(vault, a.slot) || said_lately(a)).map(|a| a.slot).collect();
    let Some(new) = s.pick_slot(&seat.model, &without, (lim - 15.0).max(1.0), &HashMap::new())?.filter(|x| *x != LOGIN) else { return stuck(&lines) };
    s.seat_slot(name, new)?;
    s.seat_pin(name, false)?;
    let line = format!("{name} goes to slot {new}, by what was known before ({}); it was on {}, which gave no answer", s.account(new)?.map(|a| fmt_for(&a.wins, &seat.model, now())).unwrap_or_default(), on(slot));
    s.event(None, "swap", &line);
    Ok(OffLimit { said: said(&lines), moved: Some((why, Placed { slot: Some(new), was: run, tier: None, why: line, note: true, known: false, barred: None })) })
}

/// What diwan asks in a round while a node is up: the account each running node runs on (`running_slot`), when its
/// answer for the node's family is older than the setting probe_fresh_s; and every other account that is on, for
/// the families of the running nodes, when its answer is older than probe_every_s (0: never). The oldest first, and
/// no more than `AT_ONCE` in a round; an account that holds no token is not asked. A line for diwan's log when
/// something was asked, or when the token store cannot be read.
pub fn sweep(s: &Store, vault: &dyn Vault) -> Result<Option<String>> {
    let mut up: Vec<(Seat, Option<i64>)> = vec![];
    for x in s.seats()?.into_iter().filter(|x| x.state == "up") {
        let run = running_slot(s, &x)?;
        up.push((x, run));
    }
    let (t, fresh, every) = (now(), s.cfgi("probe_fresh_s") as f64, s.cfgi("probe_every_s") as f64);
    let mut due: Vec<(f64, i64, String)> = vec![];
    for a in s.pool()? {
        for (x, run) in &up {
            let max = if *run == Some(a.slot) { fresh } else if every > 0.0 && !a.off { every } else { continue };
            let at = a.probed_for(&x.model).map_or(f64::NEG_INFINITY, |p| p.at);
            if t - at > max && !due.iter().any(|d| d.1 == a.slot && fam(&d.2) == fam(&x.model)) {
                due.push((at, a.slot, x.model.clone()));
            }
        }
    }
    due.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut asks = vec![];
    for (_, slot, model) in due {
        if asks.len() == AT_ONCE {
            break;
        }
        match token_of(vault, slot) {
            Ok(Some(tok)) => asks.push(Question { slot, tok: Some(tok), model }),
            Ok(None) => {}
            Err(e) => return Ok(Some(format!("no account was asked: the token store cannot be read ({e})"))),
        }
    }
    if asks.is_empty() {
        return Ok(None);
    }
    Ok(Some(Warmed { fams: ask(s, &asks, ALL)?, vault: None }.lines().join("; ")))
}

/// `kfk check --model`: ask each slot with one small request on `model` now, put the answers on record, and say
/// each in a line, with whether the account is ok: `slot 2: ok | wk 20%, wk fable 5%`, `slot 3: full for fable
/// until Sat 18:00`, `slot 4: REJECTED (mint again: kfk auth 4)`, `slot 5: call failed (<why>)`. A slot whose
/// token is not there, or cannot be read, is not asked (`slot 6: not asked: <why>`), nor one whose turn did not
/// come before the time for all the questions was over; the saved login (`LOGIN`) is asked as it is.
pub fn check_model(s: &Store, vault: &dyn Vault, slots: &[i64], model: &str) -> Result<Vec<(String, bool)>> {
    check_model_within(s, vault, slots, model, ALL)
}

/// `check_model`, with `all` for all the questions together (`ALL` there)
pub fn check_model_within(s: &Store, vault: &dyn Vault, slots: &[i64], model: &str, all: Duration) -> Result<Vec<(String, bool)>> {
    let toks: Vec<(i64, std::result::Result<Option<Token>, String>)> = slots.iter().map(|&n| (n, token_of(vault, n).map_err(|e| e.to_string()))).collect();
    let asks: Vec<Question> = toks.iter().filter(|(n, tok)| *n == LOGIN || matches!(tok, Ok(Some(_)))).map(|(n, tok)| Question { slot: *n, tok: tok.clone().ok().flatten(), model: model.to_string() }).collect();
    let mut got = asks.iter().zip(probe_many(&asks, AT_ONCE, EACH, all));
    let mut out = vec![];
    for (n, tok) in toks {
        let name = if n == LOGIN { "login".to_string() } else { n.to_string() };
        match tok {
            Err(e) => out.push((format!("slot {name}: not asked: the token store cannot be read ({e})"), false)),
            Ok(None) if n != LOGIN => out.push((format!("slot {name}: not asked: it holds no token (kfk auth {n})"), false)),
            Ok(_) => {
                let (q, a) = got.next().expect("an answer for each question");
                if !a.asked {
                    out.push((format!("slot {name}: {}", a.why), false));
                    continue;
                }
                s.record_probe(q.slot, model, a.state, &a.wins)?;
                s.window_seen(model, q.slot, a.window)?;
                let mut w = Wins::new();
                usage::merge(&mut w, &a.wins, model);
                out.push(match a.state {
                    Said::Ok => (format!("slot {name}: ok | {}", fmt_for(&w, model, now())), true),
                    Said::Full => (format!("slot {name}: full for {}{}", fam(model), till(usage::util(&w, model, now()).1)), false),
                    Said::Auth => (format!("slot {name}: {}", usage::refused(n, &a.why)), false),
                    Said::Failed => (format!("slot {name}: call failed ({})", a.why), false),
                });
            }
        }
    }
    Ok(out)
}
