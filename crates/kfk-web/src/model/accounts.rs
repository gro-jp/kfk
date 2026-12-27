//! the account pool and who is on it
use crate::i18n::tr;
use anyhow::Result;
use kfk_store::{Account, Store};
use kfk_usage::{win_parts, Span};
use kfk_util::now;

pub struct Window {
    pub name: String,
    pub util: Option<f64>,
    pub reset: Option<f64>,
    pub full: bool,
}

pub struct AccountRow {
    pub account: Account,
    pub windows: Vec<Window>,
    pub seats: Vec<String>,
    pub agents: usize,
    /// what agents have cost on it since its owner's yes, in US dollars (an API key only: `Store::spent`)
    pub spent: f64,
}

/// A window's name as people say it: `week`, `5 hours`, and for a window of one model family `week · fable`. The
/// parts are the ones the command line's short names are made of (`kfk_usage::win_parts`). Any other name is shown
/// as it is, in words.
pub fn window_name(key: &str) -> String {
    let long = |span: Span| if span == Span::Week { tr("week") } else { tr("5 hours") };
    match win_parts(key) {
        Some((span, "")) => long(span).to_string(),
        Some((span, fam)) => format!("{} · {fam}", long(span)),
        None => key.replace('_', " ").replace('@', " · "),
    }
}

pub fn accounts(s: &Store) -> Result<Vec<AccountRow>> {
    let (t, seats, running) = (now(), s.seats()?, s.running()?);
    s.pool()?
        .into_iter()
        .map(|a| Ok(AccountRow {
            windows: a.wins.iter().filter(|(_, w)| !w.reset.map(|r| r < t).unwrap_or(false)).map(|(k, w)| Window { name: window_name(k), util: w.util, reset: w.reset, full: w.status.as_deref() == Some("rejected") }).collect(),
            seats: seats.iter().filter(|x| x.state == "up" && x.slot == Some(a.slot)).map(|x| x.seat.clone()).collect(),
            agents: running.iter().filter(|r| r.slot == a.slot).count(),
            spent: s.spent(a.slot)?,
            account: a,
        }))
        .collect()
}
