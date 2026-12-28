//! the nodes, and one node drilled into
use super::overview::nodes_table;
use super::parts::*;
use super::term::term_part;
use crate::i18n::{msg, number, tr};
use crate::model::{account_label_short, NodeRow, NodeView};
use kfk_store::Spend;
use maud::{html, Markup};

pub fn nodes_page(v: &[(NodeRow, Spend)]) -> Markup {
    html! {
        h1 { (tr("Nodes")) }
        p.hint { (tr("diwan assigns accounts, restarts failed nodes and stops idle orchestrators.")) }
        div #live hx-get="/part/nodes" hx-trigger="every 4s" hx-swap="innerHTML" { (nodes_part(v)) }
    }
}

fn role(value: &str) -> &str {
    tr(if value == "cos" { "chief of staff" } else { "orchestrator" })
}

pub fn nodes_part(v: &[(NodeRow, Spend)]) -> Markup {
    html! {
        (nodes_table(v.iter().map(|x| &x.0)))
        @if !v.is_empty() {
            section aria-labelledby="h-spend" { h2 #h-spend { (tr("All time")) }
                div.tablewrap role="region" aria-labelledby="h-spend" tabindex="0" {
                    table aria-labelledby="h-spend" {
                        caption.sr-only { (tr("All time")) }
                        thead { tr { @for label in ["Node", "Role", "State", "Model", "Account", "Turns", "Weighted", "Since"] { th scope="col" { (tr(label)) } } } }
                        tbody { @for (n, sp) in v { tr data-watch=(format!("spend-{}", n.seat.seat)) data-value=(format!("{}:{}/{}:{}", n.state, n.seat.model, n.seat.effort, n.account)) {
                            th scope="row" { a.id href=(format!("/node/{}", n.seat.seat)) { (n.seat.seat) } }
                            td { (role(&n.seat.role)) } td { (state_badge(&n.state)) } td { (n.seat.model) "/" (n.seat.effort) } td { (n.account) }
                            td.num { (number(sp.turns)) } td { (tok(sp.weighted())) } td { (when_full(n.seat.since)) }
                        } } }
                    }
                }
            }
        }
    }
}

pub fn node_page(v: &NodeView) -> Markup {
    let name = &v.row.seat.seat;
    html! {
        nav.crumbs aria-label=(tr("Breadcrumb")) { a href="/nodes" { (tr("Nodes")) } }
        h1 { (name) " " span.muted.small { (role(&v.row.seat.role)) } }
        @if v.term.is_ok() { (term_part(name, v.row.state == "up", &v.row.state, false)) }
        div #live hx-get=(format!("/part/node/{name}")) hx-trigger="every 3s" hx-swap="innerHTML" { (node_part(v)) }
        section aria-labelledby="h-sess" {
            h2 #h-sess { (tr("Sessions")) }
            @if v.sessions.is_empty() { (empty(tr("No session recorded for this node yet."))) }
            @else {
                div.tablewrap role="region" aria-labelledby="h-sess" tabindex="0" {
                    table aria-labelledby="h-sess" {
                        caption.sr-only { (tr("Sessions")) }
                        thead { tr { @for label in ["Session", "State", "Started", "Ended", "Model", "Account", "Turns", "Weighted"] { th scope="col" { (tr(label)) } } } }
                        tbody { @for (s, sp) in &v.sessions { tr {
                            th scope="row" { a.id href=(format!("/session/{}", s.sid)) { (s.sid.get(..8).unwrap_or(&s.sid)) "…" } }
                            td { (state_badge(if s.ended.is_none() { "running" } else { "ended" })) }
                            td { (clock(Some(s.started))) } td { (clock(s.ended)) } td { (s.model) "/" (s.effort) }
                            td.num { (account_label_short(s.slot.unwrap_or(-1))) } td.num { (number(sp.turns)) } td { (tok(sp.weighted())) }
                        } } }
                    }
                }
            }
        }
    }
}

pub fn node_part(v: &NodeView) -> Markup {
    let peak = v.hours.iter().map(|h| h.1).max().unwrap_or(0);
    html! {
        (nodes_table(std::iter::once(&v.row)))
        @if let Err(why) = v.term {
            section aria-labelledby="h-now" {
                h2 #h-now { (tr("What it is doing now")) }
                @if v.pane.is_empty() { (empty(tr(if v.row.state == "unknown" { "tmux does not show this node, so there is no screen to show." } else { "The node is not up, so there is no screen to show." }))) }
                @else { pre.pane aria-label=(tr("The last lines of the node's screen")) { (v.pane) } }
                p.hint { (tr(why)) }
            }
        }
        section aria-labelledby="h-queue" {
            h2 #h-queue { (tr("Open work it owns")) }
            @if v.queue.is_empty() { (empty(tr("Nothing open."))) }
            @else { ul.plain { @for c in &v.queue { li data-watch=(format!("queue-{}", c.task.label)) data-value=(c.lane.slug()) {
                (lane_badge(c.lane)) " " (task_link(&c.task.label)) " " (opens(&c.task.label, html! { (c.task.title) }, "t-title", None))
                @if c.total > 0 { " " span.muted { (number(c.done as i64)) "/" (number(c.total as i64)) } }
            } } } }
        }
        section aria-labelledby="h-hourly" {
            h2 #h-hourly { (tr("Tokens by hour, last 24 hours")) }
            figure.hours {
                div.bars aria-hidden="true" {
                    @for (h, w) in &v.hours {
                        span.hbar title=(format!("{} · {}", date(*h as f64 * 3600.0), number(*w))) style=(format!("height:{}%", (100 * w / peak.max(1)).max(if *w > 0 { 3 } else { 0 }))) {}
                    }
                }
                figcaption { (msg("Total weighted tokens {total}. Peak hourly usage {peak}.", &[("total", &number(v.hours.iter().map(|h| h.1).sum())), ("peak", &number(peak))])) }
            }
            details.hourly-values #hour-values {
                summary { (tr("Hourly values")) }
                table aria-label=(tr("Hourly values")) {
                    caption.sr-only { (tr("Hourly values")) }
                    thead { tr { th scope="col" { (tr("Hour")) } th scope="col" { (tr("Weighted tokens")) } } }
                    tbody { @for (h, w) in &v.hours { tr { th scope="row" { (clock(Some(*h as f64 * 3600.0))) } td.num { (number(*w)) } } } }
                }
            }
        }
    }
}
