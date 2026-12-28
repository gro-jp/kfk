//! one ticket in the drawer beside a page, and the buttons that pause and resume it
use super::parts::*;
use super::task::{metadata, runs_table, status};
use super::icon;
use crate::i18n::{msg, number, tr};
use crate::model::TaskView;
use maud::{html, Markup};

/// The buttons. A ticket that is paused offers Resume; one with nothing running beneath it offers Pause; one
/// with agents at work shows them and lets the owner choose between stopping them and letting them finish.
/// `page`: the buttons are on the ticket's own page, not in the drawer.
pub fn actions(v: &TaskView, page: bool) -> Markup {
    let t = &v.card.task;
    let (target, to, at) = if page { ("#live", "?to=page", "p") } else { ("#drawer-body", "", "d") };
    let button = |verb: &str, text: &str, class: &str, mark: &str| html! { button id=(format!("{at}-{verb}")) class=(class) type="button" hx-post=(format!("/item/{}/{verb}{to}", t.label)) hx-target=(target) hx-swap="innerHTML" hx-sync=(format!("{target}:replace")) { (icon(mark)) " " (tr(text)) } };
    // a finished ticket needs no pausing; one that was paused before it was finished can still be let go, or it
    // would hold what is under it for ever
    let over = matches!(t.status.as_str(), "done" | "cancelled") && !t.paused;
    html! {
        // (a press that gets no answer is said in here, by the page itself: assets/app.js)
        div.acts data-unreachable=(tr("The web view is not answering.")) {
            @if !v.notice.is_empty() { p.notice role="status" { (v.notice) } }
            @match (&v.acts, over) {
                (_, true) => {},
                (Err(why), _) => { p.hint { (why) } },
                (Ok(()), _) => {
                    @if t.paused {
                        (button("resume", "Resume", "btn primary", "flight"))
                        // which agents are still at work beneath it, for as long as they are (the notice says how
                        // many, and only for a while); a task that was claimed and has no attempt under way is not
                        // at work: it waits, and says so in its own line
                        @if !v.busy.is_empty() {
                            p.hint { (tr("These agents are still at work here. Nothing new starts until it is resumed.")) }
                            ul.plain { @for b in &v.busy { li.num { (b) } } }
                        }
                        @if !v.waiting.is_empty() { ul.plain { @for b in &v.waiting { li.num { (b) } } } }
                    } @else if v.busy.is_empty() && v.waiting.is_empty() {
                        (button("pause", "Pause", "btn", "paused"))
                    } @else {
                        p.busy { strong { (msg("Agents at work here: {count}", &[("count", &number((v.busy.len() + v.waiting.len()) as i64))])) } }
                        ul.plain { @for b in v.busy.iter().chain(&v.waiting) { li.num { (b) } } }
                        (button("pause-stop", "Pause and stop them now", "btn danger", "paused")) " " (button("pause-finish", "Pause when they finish", "btn", "paused"))
                        p.hint { (tr("Stopping now discards the current attempts from the count. Waiting lets each agent finish. No new attempts start.")) }
                    }
                    @if let Some(h) = v.held.as_ref().filter(|h| **h != t.label) { p.hint { (with_markup("Held by {parent}, which is paused.", "{parent}", task_link(h))) } }
                }
            }
        }
    }
}

/// what is shown when a request was refused or the ticket is gone: in the drawer (with its ×), or in a ticket's page
pub fn refusal(why: &str, page: bool) -> Markup {
    html! { div.item { @if !page { header.item-head { h2 { (tr("Not done")) } button.x type="button" data-drawer-close aria-label=(tr("Close")) { (icon("close")) } } } p.notice.bad role="alert" { (why) } } }
}

pub fn item_part(v: &TaskView) -> Markup {
    let t = &v.card.task;
    html! {
        div.item data-label=(t.label) hx-get=(format!("/part/item/{}", t.label)) hx-trigger=(format!("every 5s {WHEN_QUIET}")) hx-target="#drawer-body" hx-swap="innerHTML" hx-sync="#drawer-body:drop" {
            header.item-head {
                (kind_tag(&t.kind)) " " span.id { (t.label) } @if !t.old.is_empty() { " " span.muted { (msg("was {label}", &[("label", &t.old.replace('-', ""))])) } }
                button.x #d-close type="button" data-drawer-close aria-label=(tr("Close")) { (icon("close")) }
            }
            h2 { (t.title) }
            @if !v.above.is_empty() { nav.crumbs aria-label=(tr("Above it")) { @for (i, (label, title)) in v.above.iter().enumerate() { @if i > 0 { " › " } (task_link(label)) " " (title) } } }
            (status(v))
            (actions(v, false))
            (metadata(v, false))
            (block_under(tr("Spec"), &t.spec))
            (block_under(tr("Done when"), &t.dod))
            (block_under(tr("Test cases"), &t.tests))
            (block_under(tr("Evaluation criteria"), &t.eval))
            (block_under(tr("Check (exit status 0 = done)"), &t.chk))
            (block_under(tr("Result"), &t.result))
            @if !v.kids.is_empty() {
                section { h3 { (tr("Holds")) " " span.count { (completed(v.card.done, v.card.total)) } }
                    ul.plain { @for k in &v.kids { li { (lane_badge(k.lane)) " " (task_link(&k.task.label)) " " (k.task.title) } } }
                }
            }
            @if !v.runs.is_empty() { section { h3 { (tr("Attempts")) } (runs_table(&v.runs)) } }
            (block_under(tr("Check output of the last attempt (tail)"), &v.check_tail))
            (block_under(tr("The agent's last words"), &v.last_words))
            p { a href=(format!("/task/{}", t.label)) { (icon("open")) " " (tr("Open ticket history")) } }
        }
    }
}
