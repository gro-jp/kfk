//! every ticket and every field in one table, like a spreadsheet: sorted and filtered in the browser
use super::parts::*;
use crate::lane::Lane;
use crate::model::{label_key, Forest, Item};
use kfk_util::{ktok, stamp};
use maud::{html, Markup};
use std::collections::HashMap;

/// (heading, numeric): the columns, in order; a numeric column is right-aligned and sorts as a number
pub const COLUMNS: [(&str, bool); 25] = [("Ticket", false), ("Kind", false), ("Title", false), ("State", false), ("Status", false), ("Paused", false), ("Owner", false), ("In", false), ("Goal", false), ("Milestone", false),
    ("Class", false), ("Model", false), ("Effort", false), ("Tries", true), ("Attempts", true), ("Weighted", true), ("Holds", true), ("Depends on", false), ("Created", false), ("Updated", false),
    ("Spec", false), ("Done when", false), ("Test cases", false), ("Eval criteria", false), ("Check", false)];

/// a cell of free text: its first line in the table, its beginning on hover, the whole of it in the drawer
fn text(v: &str) -> Markup {
    let v = v.trim();
    let tip: String = if v.chars().count() > 400 { v.chars().take(400).chain("…".chars()).collect() } else { v.to_string() };
    html! { td.clip title=(tip) { (v.lines().next().unwrap_or("")) } }
}

fn time(ts: f64) -> Markup {
    html! { td.num data-sort=(format!("{ts:.0}")) { @if ts > 0.0 { (stamp(ts, "%Y-%m-%d %H:%M")) } } }
}

fn line(labels: &HashMap<i64, &str>, i: &Item) -> Markup {
    let t = &i.task;
    let label = |id: i64| labels.get(&id).copied().unwrap_or_default();
    let opt = |v: &Option<String>| html! { td data-sort=(v.as_deref().map(label_key).unwrap_or_default()) { @if let Some(l) = v { (task_link(l)) } } };
    html! {
        tr data-label=(t.label) {
            th scope="row" data-sort=(label_key(&t.label)) { (task_link(&t.label)) }
            td { (kfk_store::kind_name(&t.kind)) }
            td.title { (opens(&t.label, html! { (t.title) }, "", None)) }
            td data-sort=(format!("{:?}", i.lane as u8)) { (lane_badge(i.lane)) }
            td { (t.status) }
            td { @if t.paused { "paused" } @else if i.held { "held" } }
            td { (t.owner) }
            (opt(&i.parent)) (opt(&i.goal)) (opt(&i.milestone))
            td { (t.class) } td { (t.model) } td { (t.effort) }
            td.num { (t.attempts) } td.num { (i.runs) }
            td.num data-sort=(i.weighted) title=(format!("{} weighted tokens", i.weighted)) { @if i.weighted > 0 { (ktok(i.weighted)) } }
            td.num data-sort=(i.total) { @if i.total > 0 { (i.done) "/" (i.total) } }
            td { @for d in t.dep_ids() { (task_link(label(d))) " " } }
            (time(t.created)) (time(t.updated))
            (text(&t.spec)) (text(&t.dod)) (text(&t.tests)) (text(&t.eval)) (text(&t.chk))
        }
    }
}

/// `q`: what the filter box starts with. `only`: show one lane's tickets and no others.
pub fn grid_page(f: &Forest, q: &str, only: Option<Lane>) -> Markup {
    let labels: HashMap<i64, &str> = f.items.iter().map(|i| (i.task.id, i.task.label.as_str())).collect();
    let rows: Vec<&Item> = f.items.iter().filter(|i| only.map(|l| i.lane == l).unwrap_or(true)).collect();
    html! {
        h1 { "Grid" }
        p.toolbar {
            label { "Filter " input type="search" data-grid-filter value=(q) placeholder="any words: paused o3 M-2" autocomplete="off"; }
            " " span.count data-grid-count { (rows.len()) " tickets" }
            " " a.btn href=(only.map(|l| format!("/grid?lane={}", l.slug())).unwrap_or_else(|| "/grid".into())) { "Reload" }
        }
        @if let Some(l) = only { p.strip { "Only what stands in " (lane_badge(l)) ". " a href="/grid" { "Show every ticket" } } }
        p.hint { "Every ticket, one per row. Click a heading to sort, again to reverse. Click a ticket for its detail. The table does not refresh by itself, so that it can be read and copied in peace." }
        @if rows.is_empty() { (empty(if f.items.is_empty() { "No ticket yet. Give cos a goal." } else { "No ticket stands in this lane." })) }
        @else {
            div.gridwrap {
                table.grid data-grid {
                    thead { tr { @for (name, num) in COLUMNS { th scope="col" class=[num.then_some("num")] aria-sort="none" { button type="button" data-sort-by { (name) } } } } }
                    tbody { @for i in rows { (line(&labels, i)) } }
                }
            }
        }
    }
}
