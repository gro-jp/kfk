//! Asking the accounts how full they are, and the account a node is put on.
//!
//! One small request on a node's model (`kfk_engine::probe`, about 400 input tokens) says how an account stands
//! for that model, the window of the model's own family included, which a node's status line never shows. kfk asks
//! every account before it places a node (`place`), and diwan asks while nodes run (`sweep`). The choice itself is
//! `kfk_usage::pick_node`; agents are placed by `kfk_usage::pick`, which none of this changes.
use crate::prelude::*;
use kfk_engine::{probe_many, Question};
use kfk_store::Account;
use kfk_usage::{fam, fmt_for, pick_node, standing, Choice, Need, NodeCand, Said, Tier};
use kfk_util::until;
use std::time::Duration;

/// how many accounts are asked at the same time
pub const AT_ONCE: usize = 8;
/// how long one question may take
pub const EACH: Duration = Duration::from_secs(30);
/// how long all the questions of one round may take together
pub const ALL: Duration = Duration::from_secs(60);
/// a node that shows a limit has its account asked again when what is known of it is older than this, in seconds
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
fn tokens(vault: &dyn Vault, pool: Vec<Account>) -> Result<Vec<(Account, String)>> {
    let mut out = vec![];
    for a in pool.into_iter().filter(|a| !a.off) {
        if let Some(tok) = vault.read(a.slot)? {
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
    /// The token store could not be read, and why: nothing was changed, and no node is to be started on this (it
    /// would start without its token, on the saved login). `why` says so too.
    pub unreadable: Option<String>,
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
/// is pinned no longer. When no account is on and holds a token the seat is given an account as before
/// (`ensure_slot`: the saved login while the pool is empty), and with `away` it stays where it is. When the token
/// store cannot be read nothing is changed (that is not a pool without tokens), and `unreadable` says that no node
/// is to be started on this.
pub fn place_asked(s: &Store, vault: &dyn Vault, name: &str, away: Option<Tier>, asked: &Warmed) -> Result<Placed> {
    let seat = s.seat(name)?.ok_or_else(|| anyhow!("no seat {name} (kfk seat ls)"))?;
    let (pool, f, t) = (s.pool()?, fam(&seat.model).to_string(), now());
    let here = |why: String, note: bool| Placed { slot: seat.slot, was: seat.slot, tier: None, why, note, known: false, unreadable: None };
    let toks = match tokens(vault, pool.clone()) {
        Ok(toks) => toks,
        Err(e) => return Ok(Placed { unreadable: Some(e.to_string()), ..here(format!("the token store cannot be read ({e}); {}", stays(name, seat.slot, &pool)), true) }),
    };
    // (to leave an account of the pool there has to be another; a seat whose account was removed has none to leave)
    if toks.is_empty() && away.is_some() && pool.iter().any(|a| Some(a.slot) == seat.slot) {
        return Ok(here(format!("no other account is on and holds a token; {}", stays(name, seat.slot, &pool)), true));
    }
    if toks.is_empty() {
        let slot = ensure_slot(s, vault, &seat)?;
        let to = if Some(slot) == seat.slot { stays(name, Some(slot), &pool) } else { format!("{name} goes to {}", on(slot)) };
        return Ok(Placed { slot: Some(slot), why: format!("no account in the pool is on and holds a token; {to}"), note: !pool.is_empty(), ..here(String::new(), false) });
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
        s.event(None, "swap", &why);
    }
    Ok(Placed { slot: Some(c.slot), was: seat.slot, tier: Some(c.tier), why, note: !c.kept || !c.tier.has_room(), known, unreadable: None })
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
            let slots: Vec<String> = cands.iter().map(|x| x.slot.to_string()).collect();
            return format!("every account's token was refused (kfk auth {}); {name} {verb} slot {}{by}{pin}{was}", slots.join(","), c.slot);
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
    let Ok(Some(tok)) = vault.read(slot) else { return Ok((false, None)) };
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

/// A node whose screen shows a usage limit (`screen`), or whose account is at node_max_util for its model by what
/// is on record. Its account is asked about the node's model first when what is known of it is older than
/// `RECHECK_S`: the node is moved when the account is at the limit after that, and on the screen alone only when
/// the account gave no answer (the words on a screen are no proof: a node may quote them). A limit that stays on the
/// screen after its account answered that it has room is a question on the screen that nobody has answered: from
/// then on that account is asked again only when its answer is older than the setting probe_fresh_s.
///
/// It goes to an account that answered with room and has no other node on it, or other nodes (tiers 1 and 2);
/// when there is none, it stays. Moved on the screen alone, when no account has answered about the node's family
/// lately (its own included), it goes where it went before: to the account with the most headroom by what is on
/// record, of those that hold a token and whose token was not refused lately. (What is on record alone moves it to
/// no account that has not answered.)
///
/// What was asked on the way is said in a line for diwan's log, also when the node stays.
pub fn off_limit(s: &Store, vault: &dyn Vault, seat: &Seat, screen: bool) -> Result<OffLimit> {
    let (lim, slot, name, f) = (s.cfgi("node_max_util") as f64, seat.slot.unwrap_or(LOGIN), seat.seat.as_str(), fam(&seat.model));
    let util = || -> Result<Option<f64>> { Ok(s.account(slot)?.and_then(|a| usage::util(&a.wins, &seat.model, now()).0)) };
    if !screen && !util()?.is_some_and(|u| u >= lim) {
        return Ok(OffLimit::default());
    }
    let mut lines: Vec<String> = vec![];
    let probed = s.account(slot)?.and_then(|a| a.probed_for(&seat.model));
    // (a limit that was on the screen in the round before as well, on an account that has answered since that it
    // has room, is a question nobody has answered yet: its account is asked as often as any under a node, no more)
    let waits = screen && seat.note == Wait::Limit.note() && probed.is_some_and(|p| p.state == Said::Ok);
    let recheck = if waits { s.cfgi("probe_fresh_s") as f64 } else { RECHECK_S };
    let last = probed.filter(|p| now() - p.at <= recheck);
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
    let why = match util()? {
        Some(u) if u >= lim => format!("its account reached {}% of a usage window for {f}", u as i64),
        _ if screen && !answered => "its screen shows a usage limit, and its account gave no answer".to_string(),
        _ => return Ok(OffLimit { said: said(&lines), moved: None }),
    };
    let asked = warm(s, vault, &[&seat.model], s.cfgi("probe_fresh_s") as f64)?;
    lines.extend(asked.lines());
    let p = place_asked(s, vault, name, Some(Tier::Shared), &asked)?;
    if p.moved() || answered || !screen || p.known || p.unreadable.is_some() {
        return Ok(OffLimit { said: said(&lines), moved: p.moved().then_some((why, p)) });
    }
    // (none has answered with room or full lately, so what is left out besides is one whose token was refused)
    let since = known_since(s, now());
    let said_lately = |a: &Account| a.probed_for(&seat.model).is_some_and(|p| p.at >= since && p.state != Said::Failed);
    let without: Vec<i64> = s.pool()?.iter().filter(|a| Some(a.slot) == seat.slot || vault.get(a.slot).is_none() || said_lately(a)).map(|a| a.slot).collect();
    let Some(new) = s.pick_slot(&seat.model, &without, (lim - 15.0).max(1.0), &HashMap::new())?.filter(|x| *x != LOGIN) else { return Ok(OffLimit { said: said(&lines), moved: None }) };
    s.seat_slot(name, new)?;
    s.seat_pin(name, false)?;
    let line = format!("{name} goes to slot {new}, by what was known before ({}); it was on {}, which gave no answer", s.account(new)?.map(|a| fmt_for(&a.wins, &seat.model, now())).unwrap_or_default(), on(slot));
    s.event(None, "swap", &line);
    Ok(OffLimit { said: said(&lines), moved: Some((why, Placed { slot: Some(new), was: seat.slot, tier: None, why: line, note: true, known: false, unreadable: None })) })
}

/// What diwan asks in a round while a node is up: the account under each running node, when its answer for the
/// node's family is older than the setting probe_fresh_s; and every other account that is on, for the families of
/// the running nodes, when its answer is older than probe_every_s (0: never). The oldest first, and no more than
/// `AT_ONCE` in a round; an account that holds no token is not asked. A line for diwan's log when something was
/// asked, or when the token store cannot be read.
pub fn sweep(s: &Store, vault: &dyn Vault) -> Result<Option<String>> {
    let up: Vec<Seat> = s.seats()?.into_iter().filter(|x| x.state == "up").collect();
    let (t, fresh, every) = (now(), s.cfgi("probe_fresh_s") as f64, s.cfgi("probe_every_s") as f64);
    let mut due: Vec<(f64, i64, String)> = vec![];
    for a in s.pool()? {
        for x in &up {
            let max = if x.slot == Some(a.slot) { fresh } else if every > 0.0 && !a.off { every } else { continue };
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
        match vault.read(slot) {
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
    let toks: Vec<(i64, std::result::Result<Option<String>, String>)> = slots.iter().map(|&n| (n, vault.read(n).map_err(|e| e.to_string()))).collect();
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
                let mut w = Wins::new();
                usage::merge(&mut w, &a.wins, model);
                out.push(match a.state {
                    Said::Ok => (format!("slot {name}: ok | {}", fmt_for(&w, model, now())), true),
                    Said::Full => (format!("slot {name}: full for {}{}", fam(model), till(usage::util(&w, model, now()).1)), false),
                    Said::Auth => (format!("slot {name}: REJECTED (mint again: kfk auth {n})"), false),
                    Said::Failed => (format!("slot {name}: call failed ({})", a.why), false),
                });
            }
        }
    }
    Ok(out)
}
