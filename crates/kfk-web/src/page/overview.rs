//! the overview: what needs the owner, where the work stands, the day's numbers
use super::parts::*;
use crate::lane::Lane;
use crate::model::{node_note, NodeRow, Overview};
use kfk_report::Summary;
use crate::i18n::{msg, number, percent, tr};
use super::icon;
use maud::{html, Markup};

pub fn overview_page(o: &Overview) -> Markup {
    html! {
        h1 { (tr("Overview")) }
        div #live hx-get="/part/overview" hx-trigger="every 4s, kfk-changed from:body" hx-swap="innerHTML" { (overview_part(o)) }
    }
}

pub fn overview_part(o: &Overview) -> Markup {
    let up = o.nodes.iter().filter(|n| n.state == "up").count();
    html! {
        div.fleet-strip {
            span data-watch="fleet" { span.strip-label { (tr("Fleet")) } " " (state_badge(match o.fleet_up { Some(true) => "up", Some(false) => "down", None => "unknown" })) }
            span data-watch="diwan" { span.strip-label { "diwan" } " " (state_badge(if o.diwan { "on" } else { "off" })) }
            a href="/nodes" data-watch="nodes" { (msg("{up} of {total} nodes up", &[("up", &number(up as i64)), ("total", &number(o.nodes.len() as i64))])) }
            a href="/agents" data-watch="agents" {
                // a slow pulse while agents are at work: the one thing on the page that moves by itself
                @if !o.agents.is_empty() { span.pulse aria-hidden="true" {} }
                (msg("{busy} of {total} agents at work", &[("busy", &number(o.agents.len() as i64)), ("total", &number(o.max_agents))]))
            }
            span { span.strip-label { (tr("Project")) } " " code { (dash(&o.project)) } }
        }
        @if o.fleet_up.is_none() { p.hint { (tr("tmux does not answer, so whether the nodes are up is not known.")) } }
        // each question is watched by itself, so that a new one is named when it comes
        section.needs.calm[o.needs.is_empty()] aria-labelledby="h-needs" {
            h2 #h-needs { (icon(if o.needs.is_empty() { "done" } else { "needs" })) " " (tr("Needs you")) }
            @if o.needs.is_empty() { (empty(tr("Nothing is waiting for you."))) }
            @else { ul.needlist { @for n in &o.needs { li data-watch=(format!("need-{}", n.who)) data-need=(n.who) data-value=(n.what) {
                @if n.href.starts_with("/task/") { (task_link(&n.who)) } @else { a.id href=(n.href) { (n.who) } } " " (n.what)
            } } } }
        }
        section aria-labelledby="h-lanes" {
            h2 #h-lanes { (tr("Goals and milestones")) }
            @if o.lanes.iter().all(|l| l.1 == 0) { (empty(tr("No goal yet. Give cos a goal."))) }
            @else {
                (lane_bar(&o.lanes))
                div.stats.lanes { @for (lane, n) in &o.lanes { a.stat href=(format!("/board#lane-{}", lane.slug())) data-watch=(lane.slug()) { div.stat-v { (number(*n as i64)) } div.stat-l { (lane_badge(*lane)) } } } }
                p.toolbar { a href="/goals" { (tr("Goals")) } " · " a href="/board" { (tr("Board")) } " · " a href="/grid" { (tr("Grid")) } }
            }
        }
        section aria-labelledby="h-day" { h2 #h-day { (tr("Last 24 hours")) } (numbers(&o.day)) }
    }
}

/// The lanes as one bar, each as wide as its share of the tickets counted below it, in its colour and with its mark
/// where there is room for one. The counts under it say the same in words, so the bar is hidden from screen readers.
pub fn lane_bar(lanes: &[(Lane, usize)]) -> Markup {
    html! {
        div.lanebar aria-hidden="true" {
            @for (lane, n) in lanes.iter().filter(|l| l.1 > 0) {
                span.{"lb-" (lane.slug())} style=(format!("flex-grow:{n}")) { (icon(lane.slug())) }
            }
        }
    }
}

pub fn nodes_table<'a>(nodes: impl Iterator<Item = &'a NodeRow>) -> Markup {
    let nodes: Vec<&NodeRow> = nodes.collect();
    html! {
        @if nodes.is_empty() { (empty(tr("No node has been started yet. Start the fleet with kfk up."))) }
        @else {
            div.tablewrap { table aria-label=(tr("Nodes")) {
                caption.sr-only { (tr("Nodes")) }
                thead { tr { th scope="col" { (tr("Node")) } th scope="col" { (tr("State")) } th scope="col" { (tr("Model")) } th scope="col" { (tr("Account")) } th scope="col" { (tr("Account usage")) } th scope="col" { (tr("Context")) } th scope="col" { (tr("Running")) } th scope="col" { (tr("Queued")) } th scope="col" { (tr("Blocked")) } th scope="col" { (tr("Terminal")) } } }
                // a row is marked as changed when what it says of the node changes, not on every turn of its meters
                tbody { @for n in nodes { tr data-watch=(n.seat.seat) data-value=(format!("{}:{}/{}:{}:{}:{}:{}", n.state, n.seat.model, n.seat.effort, n.account, n.running, n.todo, n.blocked)) {
                    th scope="row" { a.id href=(format!("/node/{}", n.seat.seat)) { (n.seat.seat) } }
                    td { (state_badge(&n.state)) @if !n.seat.note.is_empty() && matches!(n.state.as_str(), "up" | "unknown") { " " span.note { (node_note(&n.seat.note)) } } }
                    td { (n.seat.model) "/" (n.seat.effort) }
                    td { (n.account) }
                    td { (meter(n.util, tr("account usage"))) }
                    td { @match n.seat.ctx { Some(c) => { (meter(Some(100.0 * c as f64 / n.window.max(1) as f64), tr("context used before compaction"))) " " span.muted { (qty(c)) } }, None => { span.muted { "–" } } } }
                    td.num { (number(n.running)) } td.num { (number(n.todo)) } td.num { (number(n.blocked)) }
                    td { @if n.state == "up" { a href=(format!("/shell/{}", n.seat.seat)) aria-label=(msg("Open the terminal of {node}", &[("node", &n.seat.seat)])) { (icon("terminal")) " " (tr("Open")) } } @else { span.muted { "–" } } }
                } } }
            }
        } }
    }
}

pub fn numbers(r: &Summary) -> Markup {
    let per = |x: Option<i64>| x.map(qty).unwrap_or_else(|| "–".into());
    let (passed, per_pass, share) = (number(r.passed), per(r.per_pass()), percent(r.coordination() as f64, 0));
    html! {
        div.stats {
            (stat(tr("tasks passed"), &passed, html! { (passed) }, &msg("First try: {first} · Agent runs: {runs}", &[("first", &number(r.first_try)), ("runs", &number(r.runs))])))
            // the card shows the total in short (55k): it is marked as changed when that changes, not on every token
            (stat(tr("weighted tokens"), &qty(r.total()), tok(r.total()), &msg("Agents: {agents} · Nodes: {nodes}", &[("agents", &qty(r.agents)), ("nodes", &qty(r.nodes))])))
            (stat(tr("per passed task"), &per_pass, html! { (per_pass) }, &msg("{tokens} counting agents only", &[("tokens", &per(r.per_pass_agents()))])))
            (stat(tr("coordination share"), &share, html! { (share) }, tr("of all tokens went to cos and orchestrators")))
        }
        p.hint { (tr("Weighted tokens use input tokens as the unit. Cache writes count 1.25×, cache reads 0.1× and output 5×.")) }
    }
}
