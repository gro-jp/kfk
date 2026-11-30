//! the overview: what needs the owner, where the work stands, the day's numbers
use super::parts::*;
use crate::model::{NodeRow, Overview};
use kfk_report::Summary;
use kfk_util::ktok;
use maud::{html, Markup};

pub fn overview_page(o: &Overview) -> Markup {
    html! {
        h1 { "Overview" }
        div #live hx-get="/part/overview" hx-trigger="every 4s, kfk-changed from:body" hx-swap="innerHTML" { (overview_part(o)) }
    }
}

pub fn overview_part(o: &Overview) -> Markup {
    let up = o.nodes.iter().filter(|n| n.state == "up").count();
    html! {
        p.strip {
            "Fleet " (state_badge(if o.fleet_up { "up" } else { "down" }))
            " · diwan " (state_badge(if o.diwan { "on" } else { "off" }))
            " · " a href="/nodes" { span.num { (up) " of " (o.nodes.len()) } " nodes up" }
            " · " a href="/agents" { span.num { (o.agents.len()) " of " (o.max_agents) } " agents at work" }
            " · project " code { (dash(&o.project)) }
        }
        section.needs aria-live="polite" aria-labelledby="h-needs" {
            h2 #h-needs { "Needs you" }
            @if o.needs.is_empty() { (empty("Nothing is waiting for you.")) }
            @else { ul.needlist { @for n in &o.needs { li { a.id href=(n.href) { (n.who) } " " (n.what) } } } }
        }
        section aria-labelledby="h-lanes" {
            h2 #h-lanes { "Goals and milestones" }
            @if o.lanes.iter().all(|l| l.1 == 0) { (empty("No goal yet. Give cos a goal.")) }
            @else {
                div.stats.lanes { @for (lane, n) in &o.lanes { a.stat href="/board" { div.stat-v { (n) } div.stat-l { (lane_badge(*lane)) } } } }
                p.hint { "The " a href="/goals" { "goals" } " open level by level, the " a href="/board" { "board" } " shows them by lane, and the " a href="/grid" { "grid" } " lists every ticket." }
            }
        }
        section aria-labelledby="h-day" { h2 #h-day { "Last 24 hours" } (numbers(&o.day)) }
    }
}

pub fn nodes_table<'a>(nodes: impl Iterator<Item = &'a NodeRow>) -> Markup {
    let nodes: Vec<&NodeRow> = nodes.collect();
    html! {
        @if nodes.is_empty() { (empty("No node has been started yet. Start the fleet with kfk up.")) }
        @else {
            table aria-label="Nodes" {
                thead { tr { th scope="col" { "Node" } th scope="col" { "State" } th scope="col" { "Model" } th scope="col" { "Account" } th scope="col" { "Account usage" } th scope="col" { "Context" } th scope="col" { "Running" } th scope="col" { "Queued" } th scope="col" { "Blocked" } th scope="col" { "Terminal" } } }
                tbody { @for n in nodes { tr {
                    th scope="row" { a.id href=(format!("/node/{}", n.seat.seat)) { (n.seat.seat) } }
                    td { (state_badge(&n.state)) @if !n.seat.note.is_empty() && n.state == "up" { " " span.note { (n.seat.note) } } }
                    td { (n.seat.model) "/" (n.seat.effort) }
                    td { (n.account) }
                    td { (meter(n.util, "account usage")) }
                    td { @match n.seat.ctx { Some(c) => { (meter(Some(100.0 * c as f64 / n.window.max(1) as f64), "context used before compaction")) " " span.muted { (ktok(c)) } }, None => { span.muted { "–" } } } }
                    td.num { (n.running) } td.num { (n.todo) } td.num { (n.blocked) }
                    td { @if n.state == "up" { a href=(format!("/shell/{}", n.seat.seat)) aria-label=(format!("Open the terminal of {}", n.seat.seat)) { "Open" } } @else { span.muted { "–" } } }
                } } }
            }
        }
    }
}

pub fn numbers(r: &Summary) -> Markup {
    let per = |x: Option<i64>| x.map(ktok).unwrap_or_else(|| "–".into());
    html! {
        div.stats {
            (stat("tasks passed", html! { (r.passed) }, &format!("{} on the first attempt, {} agent runs", r.first_try, r.runs)))
            (stat("weighted tokens", tok(r.total()), &format!("agents {}, nodes {}", ktok(r.agents), ktok(r.nodes))))
            (stat("per passed task", html! { (per(r.per_pass())) }, &format!("{} counting agents only", per(r.per_pass_agents()))))
            (stat("coordination share", html! { (r.coordination()) "%" }, "of all tokens went to cos and orchestrators"))
        }
        p.hint { "Weighted tokens are input-token equivalents: cache write 1.25×, cache read 0.1×, output 5×." }
    }
}
