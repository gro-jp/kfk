//! every goal, opened level by level: its milestones, their tasks, their sub tasks
use super::parts::*;
use crate::lane::Lane;
use crate::model::{Forest, Item, Open};
use maud::{html, Markup};

/// one ticket on one line
fn row(i: &Item) -> Markup {
    let t = &i.task;
    html! {
        span.row {
            (kind_tag(&t.kind)) " " (opens(&t.label, html! { (t.label) }, "id", Some(format!("gl-{}", t.label)))) " " (opens(&t.label, html! { (t.title) }, "t-title", Some(format!("gt-{}", t.label)))) " "
            (lane_badge(i.lane)) " " @if i.total > 0 { span.t-prog { (progress(i.done, i.total)) @if i.running > 0 { " · " span.num { (i.running) " running" } } } }
            span.muted.t-owner { (dash(&t.owner)) }
        }
    }
}

/// the tickets a ticket holds that the tree shows: dropped ones are left out
fn held(f: &Forest, at: usize) -> Vec<usize> {
    f.items[at].kids.iter().copied().filter(|k| f.items[*k].lane != Lane::Dropped).collect()
}

/// A ticket and, folded under it, what it holds. What a closed ticket holds is not sent: the page script fetches
/// it when the ticket is opened (`/part/kids/<label>`), and without the script a link leads to the tree with that
/// ticket open. So a page costs what it shows, however many tickets there are.
fn branch(f: &Forest, at: usize, open: &Open) -> Markup {
    let (i, kids) = (&f.items[at], held(f, at));
    let l = &i.task.label;
    let is_open = open.has(l);
    html! {
        li {
            @if kids.is_empty() { div.leaf { (row(i)) } }
            @else {
                details data-keep open[is_open] id=(format!("n-{l}")) {
                    summary id=(format!("gs-{l}")) { (row(i)) }
                    @if is_open { ul.tree { @for k in kids { (branch(f, k, open)) } } }
                    @else { ul.tree data-kids=(l) { li.more { a href=(format!("/goals?{}#n-{l}", open.with(l))) { "Show what is under " (l) " (" (kids.len()) ")" } } } }
                }
            }
        }
    }
}

/// what one ticket holds, for the page script to put under it when it is opened; none when there is no such ticket
pub fn kids_part(f: &Forest, label: &str, open: &Open) -> Option<Markup> {
    let at = f.items.iter().position(|i| i.task.label == label)?;
    Some(html! { @for k in held(f, at) { (branch(f, k, open)) } })
}

pub fn goals_page(f: &Forest, open: &Open) -> Markup {
    html! {
        h1 { "Goals" }
        p.hint { "Open a goal to see its milestones, a milestone to see its tasks, a task to see its sub tasks. Click a label or a title for the detail." }
        p.toolbar { a.btn href="/goals?open=*" data-tree="open" { "Expand all" } " " a.btn href="/goals" data-tree="close" { "Collapse all" } }
        div #live data-tree-root hx-get="/part/goals" hx-trigger=(format!("every 5s {WHEN_QUIET}, kfk-changed from:body")) hx-swap="innerHTML" { (goals_part(f, open)) }
    }
}

pub fn goals_part(f: &Forest, open: &Open) -> Markup {
    let shown = |kind_is_goal: bool| f.top.iter().copied().filter(move |i| (f.items[*i].task.kind == "goal") == kind_is_goal && f.items[*i].lane != Lane::Dropped).collect::<Vec<_>>();
    let (goals, loose) = (shown(true), shown(false));
    html! {
        @if goals.is_empty() && loose.is_empty() { (empty("No goal yet. Give cos a goal.")) }
        @if !goals.is_empty() { ul.tree.top { @for g in goals { (branch(f, g, open)) } } }
        @if !loose.is_empty() {
            section aria-labelledby="h-loose" {
                h2 #h-loose { "Not under a goal" }
                p.hint { "Milestones and tasks that stand on their own. Put a milestone under a goal with " code { "kfk task set M-3 parent=G-1" } "." }
                ul.tree.top { @for l in loose { (branch(f, l, open)) } }
            }
        }
    }
}
