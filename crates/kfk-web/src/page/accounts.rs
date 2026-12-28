//! the account pool
use super::parts::*;
use crate::i18n::{msg, number, tr};
use crate::model::AccountRow;
use kfk_util::dollars;
use maud::{html, Markup};

pub fn accounts_page(v: &[AccountRow]) -> Markup {
    html! {
        h1 { (tr("Accounts")) }
        p.hint { (tr("Usage comes from reports by agents and nodes. When an account reaches its limit, kfk skips it until its window resets.")) }
        @if v.is_empty() { (empty(tr("The pool is empty. All work uses the saved login. Add accounts with kfk auth."))) }
        @else {
            @if v.iter().all(|a| a.account.off) { p.hint {
                (tr("No account in the pool is on. All new work uses the saved login."))
                @if v.iter().any(AccountRow::on) { " " (tr("When that login turns a task down (at its usage limit, say), agents use the API key that is on.")) }
            } }
            div.tablewrap role="region" tabindex="0" aria-label=(tr("Accounts")) {
                table aria-label=(tr("Accounts")) {
                    caption.sr-only { (tr("Accounts")) }
                    thead { tr { @for label in ["Slot", "Account", "In the pool", "Kind", "Usage windows", "Used by", "Last seen"] { th scope="col" { (tr(label)) } } } }
                    tbody { @for a in v { tr {
                        th scope="row" .num { (a.account.slot) }
                        td.acct { (a.account.label) }
                        td { (state_badge(if a.on() { "on" } else { "off" })) }
                        td.nowrap { (tr(if a.account.is_key() { "API key" } else { "subscription" })) }
                        td { @if a.account.is_key() { (key_stands(a)) } @else if a.windows.is_empty() { span.muted { (tr("not seen yet")) } } @else { ul.plain { @for w in &a.windows { li.win {
                            span.wname { (w.name) } " " span.wfill { @if w.full { (state_badge("limit")) } @else { (meter(w.util, &w.name)) } }
                            " " span.muted.wreset { @if let Some(at) = w.reset { (msg("Resets at {when}", &[("when", &date(at))])) } @else { (tr("Reset time unknown")) } }
                        } } } } }
                        td {
                            @for s in &a.seats { a.id href=(format!("/node/{s}")) { (s) } " " }
                            @if a.agents > 0 { span.num { (msg(if a.agents == 1 { "{count} agent" } else { "{count} agents" }, &[("count", &number(a.agents as i64))])) } }
                            @if a.seats.is_empty() && a.agents == 0 { span.muted { "–" } }
                        }
                        td { (when_full(a.account.asof)) }
                    } } }
                }
            }
        }
    }
}

/// How an account on an API key stands, in place of the usage windows that it does not have: what its owner agreed to
/// pay and what is used of it, for which models it is left alone just now, or why kfk turned it off.
fn key_stands(a: &AccountRow) -> Markup {
    let (used, aside) = (dollars(a.stand.spent), dollars(a.stand.aside));
    html! {
        @if let Some(p) = &a.account.paid {
            p { (msg("{used} of {amount} used, by estimate", &[("used", &used), ("amount", &dollars(p.usd))])) }
            @if a.stand.used_up { p { (tr("The amount is used up: no agent is started on it.")) } }
            @else if a.stand.at_work > 0 { p.muted { (msg("{aside} set aside for agents at work", &[("aside", &aside)])) } }
            @for w in &a.windows { @if let (Some((_, family)), Some(at)) = (w.name.split_once(" · "), w.reset) {
                p.muted { (msg("Left alone for {family} models until {when}", &[("family", family), ("when", &date(at))])) }
            } }
        }
        @else if !a.account.unpaid.is_empty() { (msg("kfk turned it off: {why}", &[("why", &why(&a.account.unpaid))])) }
        @else { span.muted { (tr("No agent uses it until it is turned on with an amount (kfk on).")) } }
    }
}

/// Why kfk turned a key off: its own reasons in the reader's language, and what Claude Code said as it was said.
fn why(said: &str) -> String {
    let amount = said.strip_prefix("the ").and_then(|x| x.strip_suffix(" that its owner said yes to are used up"));
    let from = said.strip_prefix("Claude Code did not use it: it had a key from ");
    match (amount, from) {
        (Some(amount), _) => msg("the {amount} that its owner said yes to are used up", &[("amount", amount)]),
        (_, Some(from)) => msg("Claude Code did not use it: it had a key from {from}", &[("from", from)]),
        _ => tr(said).to_string(),
    }
}
