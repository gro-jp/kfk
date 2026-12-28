//! usage windows per account, and the choice of an account: for a request (`pick`) and for a node (`pick_node`)
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

pub const LOGIN: i64 = -1; // pseudo-slot: the login saved in ~/.claude (no token injected)
pub const FAMILIES: [&str; 4] = ["fable", "opus", "sonnet", "haiku"]; // of models; a window of one binds that one
pub const GENERAL: [&str; 2] = ["seven_day", "five_hour"]; // these bind every model; any other window is model-scoped

/// How the words for a refused credential begin where no new sign-in mends it (`kfk_stream::Parsed::refusal`): a key
/// that Claude Code's settings give it was refused,
pub const OWN_KEY: &str = "the key from ";
/// or the account's plan or organization does not allow the sign-in it has.
pub const NOT_ALLOWED: &str = "its plan or organization does not allow this sign-in";

/// What to say of an account whose credential was refused, with what puts it right: a new token for an account of
/// the pool. The login Claude Code has is not kfk's to mend: for it, what is known of the refusal (`said`), which
/// names what to do ("Please run /login", "Fix external API key"); where nothing is, its sign-in. Where the account
/// may not sign in this way at all, no new sign-in is asked for.
pub fn refused(slot: i64, said: &str) -> String {
    match slot {
        _ if said.starts_with(NOT_ALLOWED) => format!("REJECTED ({said})"),
        LOGIN if said.is_empty() => "REJECTED (sign in: run claude, then /login)".to_string(),
        LOGIN => format!("REJECTED ({said})"),
        _ => format!("REJECTED (mint again: kfk auth {slot})"),
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Win {
    pub util: Option<f64>,
    pub reset: Option<f64>,
    pub status: Option<String>,
}
pub type Wins = BTreeMap<String, Win>;

pub fn fam(model: &str) -> &str {
    FAMILIES.into_iter().find(|f| model.contains(f)).unwrap_or(model)
}

pub fn parse(json: &str) -> Wins {
    serde_json::from_str(json).unwrap_or_default()
}

/// Fold freshly seen windows into the stored ones; a model-scoped window is keyed `<name>@<family>`. Of two marks of
/// kfk's own for a family (`blocked`), the one that ends later stands: one may be a guess of a quarter of an hour, and the
/// other the time that a node's screen named.
pub fn merge(cur: &mut Wins, new: &Wins, model: &str) {
    for (name, w) in new {
        let key = if GENERAL.contains(&name.as_str()) || name.contains('@') { name.clone() } else { format!("{name}@{}", fam(model)) };
        if !(key.starts_with("blocked@") && cur.get(&key).is_some_and(|had| had.reset > w.reset)) {
            cur.insert(key, w.clone());
        }
    }
}

/// A window binds a request on `model` when it binds every model (no `@<family>` in its name), or is of the
/// model's family. A model that is named by nothing (empty) is bound by every window.
pub fn binds(key: &str, model: &str) -> bool {
    let (f, scope) = (fam(model), key.split_once('@').map(|p| p.1).unwrap_or(""));
    scope.is_empty() || f.is_empty() || scope == f
}

/// (worst live utilisation in percent, its reset) for a request on `model`; None when nothing is known. Of two
/// windows that are as full, the reset is the later one: the account is not free before that one is (a window
/// whose reset is not known counts as the later).
pub fn util(w: &Wins, model: &str, now: f64) -> (Option<f64>, Option<f64>) {
    let mut worst: (Option<f64>, Option<f64>) = (None, None);
    let later = |r: Option<f64>| r.unwrap_or(f64::INFINITY);
    for (k, x) in w {
        if !binds(k, model) {
            continue;
        }
        if x.reset.map(|r| r < now).unwrap_or(false) {
            continue;
        }
        let u = if x.status.as_deref() == Some("rejected") { Some(100.0) } else { x.util };
        if let Some(u) = u {
            if worst.0.map(|c| u > c || (u == c && later(x.reset) > later(worst.1))).unwrap_or(true) {
                worst = (Some(u), x.reset);
            }
        }
    }
    worst
}

pub struct Cand {
    pub slot: i64,
    pub off: bool,
    pub wins: Wins,
}

/// The account with the most headroom for `model`: lowest utilisation, then least load. `None` when every account
/// is at its limit or is one of `exclude`.
///
/// With no account that is on, it is the saved login (`LOGIN`), whatever is on record for it: that is the one
/// login Claude Code has, and no reading of kfk's keeps work from it. Whoever asks can leave it out, as any
/// account: a task whose attempt was just refused there is not given it again at once.
pub fn pick(cands: &[Cand], model: &str, exclude: &[i64], limit: f64, load: &HashMap<i64, f64>, now: f64) -> Option<i64> {
    let live: Vec<&Cand> = cands.iter().filter(|c| !c.off).collect();
    if live.is_empty() {
        return (!exclude.contains(&LOGIN)).then_some(LOGIN);
    }
    let mut best: Option<(f64, i64)> = None;
    for c in live {
        if exclude.contains(&c.slot) {
            continue;
        }
        let u = util(&c.wins, model, now).0;
        if u.map(|u| u >= limit).unwrap_or(false) {
            continue;
        }
        let score = u.unwrap_or(30.0) + load.get(&c.slot).copied().unwrap_or(0.0);
        if best.map(|b| score < b.0).unwrap_or(true) {
            best = Some((score, c.slot));
        }
    }
    best.map(|b| b.1)
}

/// Which stretch of time a usage window counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Span {
    Week,
    FiveHours,
}

impl Span {
    pub fn short(self) -> &'static str {
        match self {
            Span::Week => "wk",
            Span::FiveHours => "5h",
        }
    }
}

/// The parts of a window's name, as it is stored: the time it counts, and the model family it binds (empty: every
/// model). `seven_day` and `five_hour` are the general windows; `seven_day_<anything>@<family>` and
/// `five_hour_<anything>@<family>` are those of one family, and what stands for `<anything>` is not looked at: it
/// is whatever Claude Code calls the window. `None`: any other name.
pub fn win_parts(key: &str) -> Option<(Span, &str)> {
    [("seven_day", Span::Week), ("five_hour", Span::FiveHours)].into_iter().find_map(|(name, span)| {
        let rest = key.strip_prefix(name)?;
        if rest.is_empty() { Some((span, "")) } else { rest.strip_prefix('_')?.split_once('@').filter(|(_, fam)| !fam.is_empty()).map(|(_, fam)| (span, fam)) }
    })
}

/// A window's short name: `wk`, `5h`, `wk fable`, `5h opus`; any other name as it is.
pub fn win_name(key: &str) -> String {
    match win_parts(key) {
        Some((span, "")) => span.short().to_string(),
        Some((span, fam)) => format!("{} {fam}", span.short()),
        None => key.to_string(),
    }
}

pub fn fmt(w: &Wins, now: f64) -> String {
    let parts: Vec<String> = w
        .iter()
        .filter(|(_, x)| !x.reset.map(|r| r < now).unwrap_or(false))
        .map(|(k, x)| {
            let u = if x.status.as_deref() == Some("rejected") { "FULL".to_string() } else { x.util.map(|u| format!("{}%", u as i64)).unwrap_or_else(|| "?".into()) };
            format!("{} {}", win_name(k), u)
        })
        .collect();
    if parts.is_empty() { "-".into() } else { parts.join(", ") }
}

/// `fmt` of the windows that bind a request on `model` (`binds`): `wk 20%, wk fable 5%` for fable, where the
/// windows of other families are left out.
pub fn fmt_for(w: &Wins, model: &str, now: f64) -> String {
    fmt(&w.iter().filter(|(k, _)| binds(k, model)).map(|(k, x)| (k.clone(), x.clone())).collect(), now)
}

/// What an account said when it was asked with one small request on a model (`kfk_engine::probe`).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Said {
    /// the request was served
    Ok,
    /// the request was refused for a usage limit
    Full,
    /// the token was refused: the account needs a new sign-in
    Auth,
    /// nothing that says how the account stands (no answer in time, a call that could not be made); also a word
    /// that a later kfk wrote and this one does not know
    #[serde(other)]
    Failed,
}

impl Said {
    pub fn as_str(self) -> &'static str {
        match self {
            Said::Ok => "ok",
            Said::Full => "full",
            Said::Auth => "auth",
            Said::Failed => "failed",
        }
    }
    /// the account answered, so its windows are known as of that moment
    pub fn answered(self) -> bool {
        matches!(self, Said::Ok | Said::Full)
    }
}

/// the last question to an account for one model family: when it was asked, and what it said
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct Probed {
    pub at: f64,
    pub state: Said,
    /// Of an answer (`ok`, `full`): how full the account was for the family then, in per cent (its fullest window
    /// that binds the model, as the record stood with what it reported). Windows that are put on record later (a
    /// node's status line) do not change it. `None`: it said nothing of its windows, or a kfk from before wrote it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub util: Option<f64>,
}
/// the last question for each model family, by family
pub type Probes = BTreeMap<String, Probed>;

pub fn probes(json: &str) -> Probes {
    serde_json::from_str(json).unwrap_or_default()
}

/// How an account stands as a place for a node, best first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Tier {
    /// it answered, has room, and no other node is on it
    Own = 1,
    /// it answered and has room; other nodes are on it
    Shared,
    /// it answered and is within 15 points of the limit for nodes
    Tight,
    /// it has not answered since `Need::known_since`
    Unread,
    /// it answered and is at the limit for nodes
    Full,
    /// its token was refused: it needs a new sign-in
    SignIn,
}

impl Tier {
    /// 1 (best) to 6
    pub fn n(self) -> u8 {
        self as u8
    }
    /// the account answered: how full it is, is known
    pub fn known(self) -> bool {
        matches!(self, Tier::Own | Tier::Shared | Tier::Tight | Tier::Full)
    }
    /// it answered and is below the limit for nodes
    pub fn has_room(self) -> bool {
        self <= Tier::Tight
    }
}

/// An account that a node could be on. The caller gives only accounts that are on and hold a token.
#[derive(Clone, Debug)]
pub struct NodeCand {
    pub slot: i64,
    pub wins: Wins,
    /// the last question to it for the family of the node's model, if there was one
    pub probed: Option<Probed>,
    /// how many other nodes are on it (the node that is being placed does not count)
    pub others: usize,
}

/// The node an account is chosen for, and how to choose.
#[derive(Clone, Copy, Debug)]
pub struct Need<'a> {
    pub model: &'a str,
    /// the slot the seat is on now
    pub cur: Option<i64>,
    /// its owner put it on that slot by name
    pub pinned: bool,
    /// the setting node_max_util
    pub lim: f64,
    /// an answer from before this moment is too old to go by
    pub known_since: f64,
    pub now: f64,
    /// choose away from the slot it is on: that one is no candidate
    pub away: bool,
    /// the worst tier that will do; `None`: any
    pub worst: Option<Tier>,
}

/// how one account stands for a node
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Standing {
    pub tier: Tier,
    /// 100 less its fullest live window that binds the model, in per cent. Of an account that answered: 100 when
    /// no window is known. Of one that did not: what was known before, if anything.
    pub free: Option<f64>,
    /// when that fullest window resets, if that is known
    pub reset: Option<f64>,
}

/// the account that was chosen for a node
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Choice {
    pub slot: i64,
    /// how the chosen account stands
    pub tier: Tier,
    pub free: Option<f64>,
    pub reset: Option<f64>,
    /// the seat stays on the slot it was on
    pub kept: bool,
    /// how the slot it was on stands, when that one was among the accounts given (also when choosing away from it)
    pub was: Option<Standing>,
    /// at least one of the accounts given has answered for the family; `false`: nothing is known, and a seat that
    /// has a slot among them was left there for that reason
    pub known: bool,
}

/// How an account stands as a place for the node: its tier, how much is free and when its fullest window resets.
pub fn standing(c: &NodeCand, need: &Need) -> Standing {
    let (u, reset) = util(&c.wins, need.model, need.now);
    let tier = match c.probed.filter(|p| p.at >= need.known_since).map(|p| p.state) {
        Some(s) if s.answered() => match u.unwrap_or(0.0) {
            u if u >= need.lim => Tier::Full,
            u if u >= (need.lim - 15.0).max(1.0) => Tier::Tight,
            _ if c.others > 0 => Tier::Shared,
            _ => Tier::Own,
        },
        Some(Said::Auth) => Tier::SignIn,
        _ => Tier::Unread,
    };
    Standing { tier, free: if tier.known() { Some(100.0 - u.unwrap_or(0.0)) } else { u.map(|u| 100.0 - u) }, reset }
}

/// what puts the accounts of one tier in order, least first; the lower slot comes after it
fn order(c: &NodeCand, st: &Standing) -> [f64; 3] {
    let (others, later) = (c.others as f64, st.reset.unwrap_or(f64::INFINITY));
    match st.tier {
        // fewer other nodes, then more free, then the sooner reset
        Tier::Own | Tier::Shared | Tier::Tight => [others, -st.free.unwrap_or(0.0), later],
        // what is known from before, as `pick` scores it: unknown counts 30, each node on it 5
        Tier::Unread => [st.free.map(|f| 100.0 - f).unwrap_or(30.0) + 5.0 * others, 0.0, 0.0],
        Tier::Full => [later, 0.0, 0.0],
        Tier::SignIn => [0.0; 3],
    }
}

/// The account for a node (cos, an orchestrator). Agents are placed by `pick`, which this does not change.
///
/// The accounts are put in tiers (`Tier`) by what each said when it was last asked for the family of the node's
/// model, and the best of the best tier is taken. The slot the seat is on is kept:
/// - when no account has answered at all: nothing is known, so nothing is moved;
/// - when the seat is pinned and its account has room or has not answered (it is not full and needs no sign-in);
/// - when its account is in the best tier there is, and the best is not much better. With room: less than 10
///   points more free, and not fewer other nodes on it. Not answered: always. Full: when no other account resets
///   sooner (so a seat whose account is full goes to the first to reset, pinned or not).
///
/// With `away` the slot it is on is no candidate, and with `worst` no account of a worse tier is. `None`: no
/// account will do (also when none was given: the caller decides what an empty pool means).
pub fn pick_node(cands: &[NodeCand], need: &Need) -> Option<Choice> {
    let mut all: Vec<(Standing, [f64; 3], &NodeCand)> = cands.iter().map(|c| (standing(c, need), c)).map(|(st, c)| (st, order(c, &st), c)).collect();
    all.sort_by(|a, b| a.0.tier.cmp(&b.0.tier).then(a.1[0].total_cmp(&b.1[0])).then(a.1[1].total_cmp(&b.1[1])).then(a.1[2].total_cmp(&b.1[2])).then(a.2.slot.cmp(&b.2.slot)));
    let is_cur = |c: &NodeCand| Some(c.slot) == need.cur;
    let (was, known) = (all.iter().find(|x| is_cur(x.2)).map(|x| x.0), all.iter().any(|x| x.0.tier.known()));
    let fit: Vec<&(Standing, [f64; 3], &NodeCand)> = all.iter().filter(|x| !(need.away && is_cur(x.2)) && need.worst.is_none_or(|w| x.0.tier <= w)).collect();
    let best = *fit.first()?;
    let stays = |cur: &Standing, others: usize| {
        let as_good = cur.tier == best.0.tier
            && match cur.tier {
                Tier::Own | Tier::Shared | Tier::Tight => best.0.free.unwrap_or(0.0) - cur.free.unwrap_or(0.0) < 10.0 && best.2.others >= others,
                Tier::Full => cur.reset.unwrap_or(f64::INFINITY) <= best.0.reset.unwrap_or(f64::INFINITY),
                Tier::Unread | Tier::SignIn => true,
            };
        !known || (need.pinned && cur.tier <= Tier::Unread) || as_good
    };
    let (st, c) = fit.iter().find(|x| is_cur(x.2) && stays(&x.0, x.2.others)).map_or((best.0, best.2), |x| (x.0, x.2));
    Some(Choice { slot: c.slot, tier: st.tier, free: st.free, reset: st.reset, kept: is_cur(c), was, known })
}
