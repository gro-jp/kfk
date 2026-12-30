//! the numbers of a period and the event log
use super::overview::numbers;
use super::parts::*;
use crate::i18n::{msg, number, percent, tr};
use crate::model::History;
use maud::{html, Markup};

pub fn history_page(h: &History) -> Markup {
    let (r, p) = (&h.summary, h.paging);
    let link = |page: usize| format!("/history?days={}&page={page}#h-events", h.days);
    html! {
        h1 { (tr("History")) }
        nav.pager aria-label=(tr("Period")) {
            span { (tr("Period")) }
            @for d in [1, 7, 30, 90, 365] {
                a href=(format!("/history?days={d}")) aria-current=[(f64::from(d) == h.days).then_some("true")] {
                    (msg(if d == 1 { "{count} day" } else { "{count} days" }, &[("count", &d.to_string())]))
                }
            }
        }
        (numbers(&r.whole))
        @if !r.spend.is_empty() {
            section aria-labelledby="h-nspend" { h2 #h-nspend { (tr("Node spend")) }
                div.tablewrap role="region" aria-labelledby="h-nspend" tabindex="0" {
                    table aria-labelledby="h-nspend" {
                        caption.sr-only { (tr("Node spend")) }
                        thead { tr { @for label in ["Node", "Turns", "Weighted", "Input + cache write", "Cache read", "Output"] { th scope="col" { (tr(label)) } } } }
                        tbody { @for x in &r.spend { tr {
                            th scope="row" { a.id href=(format!("/node/{}", x.seat)) { (x.seat) } }
                            td.num { (number(x.turns)) } td { (tok(x.weighted())) }
                            td.num { (qty(x.in_tok + x.cw_tok)) } td.num { (qty(x.cr_tok)) } td.num { (qty(x.out_tok)) }
                        } } }
                    }
                }
            }
        }
        @if !r.rungs.is_empty() {
            section aria-labelledby="h-rungs" { h2 #h-rungs { (tr("Agent runs by class and model")) }
                div.tablewrap role="region" aria-labelledby="h-rungs" tabindex="0" {
                    table aria-labelledby="h-rungs" {
                        caption.sr-only { (tr("Agent runs by class and model")) }
                        thead { tr { @for label in ["Class", "Model/effort", "Runs", "Pass", "Fail", "Set aside", "Limit", "Pass rate", "Weighted per run", "Average time"] { th scope="col" { (tr(label)) } } } }
                        tbody { @for a in &r.rungs { tr {
                            th scope="row" { (a.class) } td { (a.model) }
                            @for n in [a.runs, a.pass, a.fail, a.set_aside, a.limit] { td.num { (number(n)) } }
                            td.num { (percent(a.pass_rate() as f64, 0)) } td { (tok(a.weighted / a.runs.max(1))) } td.num { (dur((a.secs / a.runs.max(1)) as f64)) }
                        } } }
                    }
                }
            }
        }
        @if !r.milestones.is_empty() {
            section aria-labelledby="h-milestones" { h2 #h-milestones { (tr("Milestones touched in this period")) }
                div.tablewrap role="region" aria-labelledby="h-milestones" tabindex="0" {
                    table aria-labelledby="h-milestones" {
                        caption.sr-only { (tr("Milestones touched in this period")) }
                        thead { tr { @for label in ["Milestone", "Status", "Owner", "Tasks done", "Weighted", "Title"] { th scope="col" { (tr(label)) } } } }
                        tbody { @for s in &r.milestones { tr {
                            th scope="row" { (task_link(&s.label)) } td { (state_badge(&s.status)) } td { (dash(&s.owner)) }
                            td.num { (number(s.done)) "/" (number(s.children)) } td { (tok(s.weighted)) }
                            td { (opens(&s.label, html! { (s.title) }, "t-title", None)) }
                        } } }
                    }
                }
            }
        }
        section aria-labelledby="h-events" { h2 #h-events { (tr("Events, newest first")) }
            @if p.total > 0 { p.hint { (msg("Events {from} to {to} of {total}.", &[("from", &number((p.from + 1) as i64)), ("to", &number(p.to as i64)), ("total", &number(p.total as i64))])) } }
            @if p.pages > 1 {
                nav.pager aria-label=(tr("Event pages")) {
                    @if p.page > 1 { a href=(link(1)) { (tr("« Newest")) } a rel="prev" href=(link(p.page - 1)) { (tr("‹ Newer")) } }
                    span { (msg("Page {page} of {pages}", &[("page", &number(p.page as i64)), ("pages", &number(p.pages as i64))])) }
                    @if p.page < p.pages { a rel="next" href=(link(p.page + 1)) { (tr("Older ›")) } a href=(link(p.pages)) { (tr("Oldest »")) } }
                }
            }
            @if h.events.is_empty() { (empty(tr("Nothing has happened yet."))) }
            @else { ol.events { @for (ts, task, actor, kind, data) in &h.events { li {
                (clock(Some(*ts))) " " span.badge.st-off { (tr(kind)) } " " span.muted { (by(actor)) } " " @if let Some(t) = task { (task_link(t)) " " } (data)
            } } } }
        }
    }
}
