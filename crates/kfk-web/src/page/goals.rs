//! every goal, opened level by level: its milestones, their tasks, their sub tasks
use super::parts::*;
use crate::lane::Lane;
use crate::model::{Forest, Item};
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

/// a ticket and, folded under it, what it holds; dropped tickets are left out
fn branch(f: &Forest, at: usize) -> Markup {
    let i = &f.items[at];
    let kids: Vec<usize> = i.kids.iter().copied().filter(|k| f.items[*k].lane != Lane::Dropped).collect();
    html! {
        li {
            @if kids.is_empty() { div.leaf { (row(i)) } }
            @else { details data-keep id=(format!("n-{}", i.task.label)) { summary id=(format!("gs-{}", i.task.label)) { (row(i)) } ul.tree { @for k in kids { (branch(f, k)) } } } }
        }
    }
}

pub fn goals_page(f: &Forest) -> Markup {
    html! {
        h1 { "Goals" }
        p.hint { "Open a goal to see its milestones, a milestone to see its tasks, a task to see its sub tasks. Click a label or a title for the detail." }
        p.toolbar { button.btn type="button" data-tree="open" { "Expand all" } " " button.btn type="button" data-tree="close" { "Collapse all" } }
        div #live hx-get="/part/goals" hx-trigger="every 5s, kfk-changed from:body" hx-swap="innerHTML" { (goals_part(f)) }
    }
}

pub fn goals_part(f: &Forest) -> Markup {
    let shown = |kind_is_goal: bool| f.top.iter().copied().filter(move |i| (f.items[*i].task.kind == "goal") == kind_is_goal && f.items[*i].lane != Lane::Dropped).collect::<Vec<_>>();
    let (goals, loose) = (shown(true), shown(false));
    html! {
        @if goals.is_empty() && loose.is_empty() { (empty("No goal yet. Give cos a goal.")) }
        @if !goals.is_empty() { ul.tree.top { @for g in goals { (branch(f, g)) } } }
        @if !loose.is_empty() {
            section aria-labelledby="h-loose" {
                h2 #h-loose { "Not under a goal" }
                p.hint { "Milestones and tasks that stand on their own. Put a milestone under a goal with " code { "kfk task set M-3 parent=G-1" } "." }
                ul.tree.top { @for l in loose { (branch(f, l)) } }
            }
        }
    }
}
