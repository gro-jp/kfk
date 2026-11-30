//! every ticket and every field in one table, like a spreadsheet: filtered, sorted and cut to a page by the server
use super::parts::*;
use crate::model::{written, Ask, GridView, Item, COLUMNS, STEP};
use kfk_util::ktok;
use maud::{html, Markup};
use std::collections::HashMap;

/// a cell of free text: its first line in the table, its beginning on hover, the whole of it in the drawer
fn text(v: &str) -> Markup {
    let v = v.trim();
    let tip: String = if v.chars().count() > 400 { v.chars().take(400).chain("…".chars()).collect() } else { v.to_string() };
    html! { td.clip title=(tip) { (v.lines().next().unwrap_or("")) } }
}

fn time(ts: f64) -> Markup {
    html! { td.num { (written(ts)) } }
}

fn line(labels: &HashMap<i64, &str>, i: &Item) -> Markup {
    let t = &i.task;
    let label = |id: i64| labels.get(&id).copied().unwrap_or_default();
    let opt = |v: &Option<String>| html! { td { @if let Some(l) = v { (task_link(l)) } } };
    html! {
        tr data-label=(t.label) {
            th scope="row" { (task_link(&t.label)) }
            td { (kfk_store::kind_name(&t.kind)) }
            td.title { (opens(&t.label, html! { (t.title) }, "", None)) }
            td { (lane_badge(i.lane)) }
            td { (t.status) }
            td { @if t.paused { "paused" } @else if i.held { "held" } }
            td { (t.owner) }
            (opt(&i.parent)) (opt(&i.goal)) (opt(&i.milestone))
            td { (t.class) } td { (t.model) } td { (t.effort) }
            td.num { (t.attempts) } td.num { (i.runs) }
            td.num title=(format!("{} weighted tokens", i.weighted)) { @if i.weighted > 0 { (ktok(i.weighted)) } }
            td.num { @if i.total > 0 { (i.done) "/" (i.total) } }
            td { @for d in t.dep_ids() { (task_link(label(d))) " " } }
            (time(t.created)) (time(t.updated))
            (text(&t.spec)) (text(&t.dod)) (text(&t.tests)) (text(&t.eval)) (text(&t.chk))
        }
    }
}

/// A link to another view of the grid (another order, more rows). With the page script only the grid's part of the
/// page is fetched and replaced (where, and how, is said once on that part), and the address follows; without it
/// this is an ordinary link to that view. `id` lets the keyboard stay on the link when its part has been replaced.
fn to(id: &str, ask: &Ask, class: &str, text: Markup) -> Markup {
    let q = ask.query();
    html! { a id=(id) class=[(!class.is_empty()).then_some(class)] href=(format!("/grid{q}")) hx-get=(format!("/part/grid{q}")) { (text) } }
}

/// how many tickets are shown, in words; when none is, why
pub fn count(v: &GridView) -> String {
    let (shown, filtered) = (v.rows.len(), v.matching < v.total);
    match (shown, shown < v.matching, filtered) {
        (0, ..) if v.total == 0 => "No ticket yet. Give cos a goal.".into(),
        (0, ..) if v.ask.q.is_empty() => "No ticket stands in this lane.".into(),
        (0, ..) => format!("No ticket has all of these words: {}", v.ask.q),
        (_, false, false) => format!("{} tickets", v.total),
        (_, false, true) => format!("{} of {} tickets", v.matching, v.total),
        (_, true, false) => format!("The first {shown} of {} tickets", v.total),
        (_, true, true) => format!("The first {shown} of {} ({} tickets in all)", v.matching, v.total),
    }
}

/// The part of the grid's page that a filter, a sort or "show more" replaces. How many tickets there are is said
/// in the page around it, in a place that stays (a screen reader hears a text change there, not a new element);
/// this part carries the words for it (`data-count`).
pub fn grid_part(v: &GridView) -> Markup {
    let a = &v.ask;
    let left = v.matching - v.rows.len();
    html! {
        // what the filter box does not hold itself: typing in it keeps the lane and the order
        @if let Some(l) = a.only { input type="hidden" form="gridform" name="lane" value=(l.slug()); }
        @if let Some(c) = a.sort { input type="hidden" form="gridform" name="sort" value=(c); }
        @if a.down { input type="hidden" form="gridform" name="dir" value="desc"; }
        span hidden data-count=(count(v)) {}
        @if !v.rows.is_empty() {
            p.toolbar { (to("grid-reload", a, "btn", html! { "Reload" })) }
            div.gridwrap {
                table.grid aria-label="Tickets" {
                    thead { tr { @for (c, (name, num)) in COLUMNS.iter().enumerate() {
                        th scope="col" class=[num.then_some("num")] aria-sort=(if a.sort != Some(c) { "none" } else if a.down { "descending" } else { "ascending" }) { (to(&format!("gh-{c}"), &a.by(c), "", html! { (name) })) }
                    } } }
                    tbody { @for i in &v.rows { (line(&v.labels, i)) } }
                }
            }
            @if left > 0 {
                p.toolbar {
                    (to("grid-more", &a.show(v.rows.len() + STEP), "btn", html! { "Show " (left.min(STEP)) " more" }))
                    @if left > STEP { " " (to("grid-all", &a.show(usize::MAX), "btn", html! { "Show all " (v.matching) })) }
                }
            }
        }
    }
}

pub fn grid_page(v: &GridView) -> Markup {
    let a = &v.ask;
    // the filter: as it is typed with the page script (the box asks for the grid's part again), on Enter without it
    html! {
        h1 { "Grid" }
        form #gridform.toolbar method="get" action="/grid" role="search" hx-get="/part/grid" hx-target="#grid-part" hx-swap="innerHTML" hx-include="#grid-part input[type=hidden]" hx-sync="#grid-part:replace" {
            label { "Filter " input #grid-q type="search" name="q" value=(a.q) placeholder="any words: paused o3 M-2" autocomplete="off"
                hx-get="/part/grid" hx-trigger="input changed delay:250ms, search" hx-target="#grid-part" hx-swap="innerHTML" hx-include="#grid-part input[type=hidden]" hx-sync="#grid-part:replace"; }
            " " button.btn type="submit" { "Filter" }
            @if a.only.is_some() || !a.q.is_empty() || a.sort.is_some() { " " a.btn href="/grid" { "Show every ticket" } }
            " " span.count #grid-count role="status" { (count(v)) }
        }
        @if let Some(l) = a.only { p.strip { "Only what stands in " (lane_badge(l)) "." } }
        p.hint { "Every ticket, one per row, " (STEP) " rows at a time. Click a heading to sort, again to reverse. Click a ticket for its detail. The table does not refresh by itself, so that it can be read and copied in peace." }
        div #grid-part hx-target="#grid-part" hx-swap="innerHTML" hx-sync="#grid-part:replace" { (grid_part(v)) }
    }
}
