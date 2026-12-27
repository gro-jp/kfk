//! the account pool
use super::parts::*;
use crate::i18n::{msg, number, tr};
use crate::model::AccountRow;
use maud::{html, Markup};

pub fn accounts_page(v: &[AccountRow]) -> Markup {
    html! {
        h1 { (tr("Accounts")) }
        p.hint { (tr("Usage comes from reports by agents and nodes. When an account reaches its limit, kfk skips it until its window resets.")) }
        @if v.is_empty() { (empty(tr("The pool is empty. All work uses the saved login. Add accounts with kfk auth."))) }
        @else {
            @if v.iter().all(|a| a.account.off) { p.hint { (tr("No account in the pool is on. All new work uses the saved login.")) } }
            div.tablewrap role="region" tabindex="0" aria-label=(tr("Accounts")) {
                table aria-label=(tr("Accounts")) {
                    caption.sr-only { (tr("Accounts")) }
                    thead { tr { @for label in ["Slot", "Account", "In the pool", "Kind", "Usage windows", "Used by", "Last seen"] { th scope="col" { (tr(label)) } } } }
                    tbody { @for a in v { tr {
                        th scope="row" .num { (a.account.slot) }
                        td.acct { (a.account.label) }
                        td { (state_badge(if a.account.off { "off" } else { "on" })) }
                        td.nowrap { (tr(if a.account.is_key() { "API key" } else { "subscription" })) }
                        td { @if a.windows.is_empty() { span.muted { (tr("not seen yet")) } } @else { ul.plain { @for w in &a.windows { li.win {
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
