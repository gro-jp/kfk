//! every ticket and every field in one table, like a spreadsheet: sorted and filtered in the browser
use super::parts::*;
use crate::model::{label_key, Forest, Item};
use kfk_util::{ktok, stamp};
use maud::{html, Markup};

/// (heading, numeric): the columns, in order; a numeric column is right-aligned and sorts as a number
pub const COLUMNS: [(&str, bool); 25] = [("Ticket", false), ("Kind", false), ("Title", false), ("State", false), ("Status", false), ("Paused", false), ("Owner", false), ("In", false), ("Goal", false), ("Milestone", false),
    ("Class", false), ("Model", false), ("Effort", false), ("Tries", true), ("Attempts", true), ("Weighted", true), ("Holds", true), ("Depends on", false), ("Created", false), ("Updated", false),
    ("Spec", false), ("Done when", false), ("Test cases", false), ("Eval criteria", false), ("Check", false)];

/// a cell of free text: one line in the table, the whole of it on hover and in the drawer
fn text(v: &str) -> Markup {
    html! { td.clip title=(v.trim()) { (v.trim().lines().next().unwrap_or("")) } }
}

fn time(ts: f64) -> Markup {
    html! { td.num data-sort=(format!("{ts:.0}")) { @if ts > 0.0 { (stamp(ts, "%Y-%m-%d %H:%M")) } } }
}

fn line(f: &Forest, i: &Item) -> Markup {
    let t = &i.task;
    let label = |id: i64| f.items.iter().find(|x| x.task.id == id).map(|x| x.task.label.clone()).unwrap_or_default();
    let opt = |v: &Option<String>| html! { td data-sort=(v.as_deref().map(label_key).unwrap_or_default()) { @if let Some(l) = v { (task_link(l)) } } };
    html! {
        tr data-label=(t.label) {
            th scope="row" data-sort=(label_key(&t.label)) { (task_link(&t.label)) }
            td { (kfk_store::kind_name(&t.kind)) }
            td.title { (opens(&t.label, html! { (t.title) }, "")) }
            td data-sort=(format!("{:?}", i.lane as u8)) { (lane_badge(i.lane)) }
            td { (t.status) }
            td { @if t.paused { "paused" } @else if i.held { "held" } }
            td { (t.owner) }
            (opt(&i.parent)) (opt(&i.goal)) (opt(&i.milestone))
            td { (t.class) } td { (t.model) } td { (t.effort) }
            td.num { (t.attempts) } td.num { (i.runs) }
            td.num data-sort=(i.weighted) title=(format!("{} weighted tokens", i.weighted)) { @if i.weighted > 0 { (ktok(i.weighted)) } }
            td.num data-sort=(i.total) { @if i.total > 0 { (i.done) "/" (i.total) } }
            td { @for d in t.dep_ids() { (task_link(&label(d))) " " } }
            (time(t.created)) (time(t.updated))
            (text(&t.spec)) (text(&t.dod)) (text(&t.tests)) (text(&t.eval)) (text(&t.chk))
        }
    }
}

/// `q`: what the filter box starts with
pub fn grid_page(f: &Forest, q: &str) -> Markup {
    html! {
        h1 { "Grid" }
        p.toolbar {
            label { "Filter " input type="search" data-grid-filter value=(q) placeholder="any words: paused o3 M-2" autocomplete="off"; }
            " " span.count data-grid-count { (f.items.len()) " tickets" }
            " " a.btn href="/grid" { "Reload" }
        }
        p.hint { "Every ticket, one per row. Click a heading to sort, again to reverse. Click a ticket for its detail. The table does not refresh by itself, so that it can be read and copied in peace." }
        @if f.items.is_empty() { (empty("No ticket yet. Give cos a goal.")) }
        @else {
            div.gridwrap {
                table.grid data-grid {
                    thead { tr { @for (name, num) in COLUMNS { th scope="col" class=[num.then_some("num")] aria-sort="none" { button type="button" data-sort-by { (name) } } } } }
                    tbody { @for i in &f.items { (line(f, i)) } }
                }
            }
        }
    }
}
