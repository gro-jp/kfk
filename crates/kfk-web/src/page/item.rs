//! one ticket in the drawer beside a page, and the buttons that pause and resume it
use super::parts::*;
use super::task::runs_table;
use crate::model::TaskView;
use maud::{html, Markup};

/// The buttons. A ticket that is paused offers Resume; one with nothing running beneath it offers Pause; one
/// with agents at work shows them and lets the owner choose between stopping them and letting them finish.
/// `page`: the buttons are on the ticket's own page, not in the drawer.
pub fn actions(v: &TaskView, page: bool) -> Markup {
    let t = &v.card.task;
    let (target, to, at) = if page { ("#live", "?to=page", "p") } else { ("#drawer-body", "", "d") };
    let button = |verb: &str, text: &str, class: &str| html! { button id=(format!("{at}-{verb}")) class=(class) type="button" hx-post=(format!("/item/{}/{verb}{to}", t.label)) hx-target=(target) hx-swap="innerHTML" hx-sync=(format!("{target}:replace")) { (text) } };
    // a finished ticket needs no pausing; one that was paused before it was finished can still be let go, or it
    // would hold what is under it for ever
    let over = matches!(t.status.as_str(), "done" | "cancelled") && !t.paused;
    html! {
        div.acts {
            @if !v.notice.is_empty() { p.notice role="status" { (v.notice) } }
            @match (&v.acts, over) {
                (_, true) => {},
                (Err(why), _) => { p.hint { (why) } },
                (Ok(()), _) => {
                    @if t.paused {
                        (button("resume", "Resume", "btn primary"))
                        @if !v.busy.is_empty() { p.hint { (v.busy.len()) " agent(s) are finishing the attempt they are on." } }
                    } @else if v.busy.is_empty() {
                        (button("pause", "Pause", "btn"))
                    } @else {
                        p.busy { strong { (v.busy.len()) " agent(s) at work here" } }
                        ul.plain { @for b in &v.busy { li.num { (b) } } }
                        (button("pause-stop", "Pause and stop them now", "btn danger")) " " (button("pause-finish", "Pause when they finish", "btn"))
                        p.hint { "Stopping ends them at once and does not count their attempts. Otherwise each finishes the attempt it is on, and nothing new starts." }
                    }
                    @if let Some(h) = v.held.as_ref().filter(|h| **h != t.label) { p.hint { "Held by " (task_link(h)) ", which is paused." } }
                }
            }
        }
    }
}

/// what is shown when a request was refused or the ticket is gone: in the drawer (with its ×), or in a ticket's page
pub fn refusal(why: &str, page: bool) -> Markup {
    html! { div.item { @if !page { header.item-head { span.id { "Not done" } button.x type="button" data-drawer-close aria-label="Close" { "×" } } } p.notice.bad role="alert" { (why) } } }
}

pub fn item_part(v: &TaskView) -> Markup {
    let t = &v.card.task;
    html! {
        div.item data-label=(t.label) hx-get=(format!("/part/item/{}", t.label)) hx-trigger=(format!("every 5s {WHEN_QUIET}")) hx-target="#drawer-body" hx-swap="innerHTML" hx-sync="#drawer-body:drop" {
            header.item-head {
                (kind_tag(&t.kind)) " " span.id { (t.label) } @if !t.old.is_empty() { " " span.muted { "was " (t.old.replace('-', "")) } }
                button.x #d-close type="button" data-drawer-close aria-label="Close" { "×" }
            }
            h2 { (t.title) }
            @if !v.above.is_empty() { nav.crumbs aria-label="Above it" { @for (i, (label, title)) in v.above.iter().enumerate() { @if i > 0 { " › " } (task_link(label)) " " (title) } } }
            p.strip { (lane_badge(v.card.lane)) " " span.muted { "status " (t.status) } " · updated " (when(Some(t.updated))) }
            (actions(v, false))
            dl.meta {
                dt { "Owner" } dd { @if t.owner.is_empty() { "–" } @else { a href=(format!("/node/{}", t.owner)) { (t.owner) } } }
                dt { "Class" } dd { (t.class) @if !t.model.is_empty() { " (" (t.model) "/" (dash(&t.effort)) ")" } }
                dt { "Attempts" } dd.num { (t.attempts) }
                dt { "Depends on" } dd { @if v.deps.is_empty() { "–" } @else { @for d in &v.deps { (task_link(d)) " " } } }
                dt { "Repository" } dd { code { (dash(&t.repo)) } }
                dt { "Created" } dd { (clock(Some(t.created))) }
            }
            (block_under("Spec", &t.spec))
            (block_under("Done when", &t.dod))
            (block_under("Test cases", &t.tests))
            (block_under("Evaluation criteria", &t.eval))
            (block_under("Check (exit status 0 = done)", &t.chk))
            (block_under("Result", &t.result))
            @if !v.kids.is_empty() {
                section { h3 { "Holds " span.count { (v.card.done) "/" (v.card.total) " done" } }
                    ul.plain { @for k in &v.kids { li { (lane_badge(k.lane)) " " (task_link(&k.task.label)) " " (k.task.title) } } }
                }
            }
            @if !v.runs.is_empty() { section { h3 { "Attempts" } (runs_table(&v.runs)) } }
            (block_under("Check output of the last attempt (tail)", &v.check_tail))
            (block_under("The agent's last words", &v.last_words))
            p { a href=(format!("/task/{}", t.label)) { "Open its page" } " for its history." }
        }
    }
}
