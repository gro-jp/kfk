//! one task: its brief, its children, its attempts, its history
use super::parts::*;
use crate::model::TaskView;
use crate::i18n::{msg, number, tr};
use kfk_store::Run;
use kfk_util::now;
use maud::{html, Markup};

pub fn task_page(v: &TaskView) -> Markup {
    let t = &v.card.task;
    html! {
        nav.crumbs aria-label=(tr("Breadcrumb")) { a href="/goals" { (tr("Goals")) } @for (label, title) in &v.above { " › " a.id href=(format!("/task/{label}")) { (label) } " " (title) } }
        h1 { (kind_tag(&t.kind)) " " (t.label) " " (t.title) }
        div #live hx-get=(format!("/part/task/{}", t.label)) hx-trigger=(format!("every 5s {WHEN_QUIET}")) hx-swap="innerHTML" hx-sync="#live:drop" { (task_part(v)) }
        (block(tr("Spec"), &t.spec))
        (block(tr("Done when"), &t.dod))
        (block(tr("Test cases"), &t.tests))
        (block(tr("Evaluation criteria"), &t.eval))
        (block(tr("Check (exit status 0 = done)"), &t.chk))
    }
}

pub fn runs_table(runs: &[Run]) -> Markup {
    html! {
        div.tablewrap { table aria-label=(tr("Attempts")) {
            caption.sr-only { (tr("Attempts")) }
            thead { tr { th scope="col" { (tr("Run")) } th scope="col" { (tr("Try")) } th scope="col" { (tr("Outcome")) } th scope="col" { (tr("Model")) } th scope="col" { (tr("Account")) } th scope="col" { (tr("Time")) } th scope="col" { (tr("Turns")) } th scope="col" { (tr("Weighted")) } th scope="col" { (tr("Note")) } } }
            tbody { @for r in runs { tr {
                th scope="row" { a.id href=(format!("/run/{}", r.id)) { (msg("run {id}", &[("id", &r.id.to_string())])) } }
                td.num { (number(r.attempt)) }
                td { (state_badge(&r.status)) }
                td { (r.model) "/" (r.effort) }
                td.num { (crate::model::ran_on(r)) }
                td.num { (dur(r.ended.unwrap_or_else(now) - r.started)) }
                td.num { (number(r.turns)) }
                td { (tok(r.weighted())) }
                td { (r.note) }
            } } }
        }
    } }
}

pub(super) fn status(v: &TaskView) -> Markup {
    let t = &v.card.task;
    html! {
        p.strip data-watch=(t.label) data-lane=(v.card.lane.slug()) data-value=(format!("{}:{}:{}", t.updated, v.card.lane.slug(), t.status)) {
            (lane_badge(v.card.lane)) " · "
            @if crate::lane::waits_to_be_closed(v.card.lane, v.card.done, v.card.total) { span { (to_close()) } " · " }
            span.muted { (msg("Status: {status}", &[("status", tr(&t.status))])) } " · "
            span { (with_markup("Updated {when}", "{when}", when(Some(t.updated)))) }
        }
    }
}

pub(super) fn metadata(v: &TaskView, show_kind: bool) -> Markup {
    let t = &v.card.task;
    html! {
        dl.meta {
            @if show_kind { dt { (tr("Kind")) } dd { (tr(t.kind_name())) @if !t.old.is_empty() { " " span.muted { (msg("(was {label})", &[("label", &t.old.replace('-', ""))])) } } }
            }
            dt { (tr("Owner")) } dd { @if t.owner.is_empty() { "–" } @else { a href=(format!("/node/{}", t.owner)) { (t.owner) } } }
            dt { (tr("Class")) } dd { (t.class) @if !t.model.is_empty() { " (" (t.model) "/" (dash(&t.effort)) ")" } }
            dt { (tr("Attempts")) } dd.num { (number(t.attempts)) }
            dt { (tr("Depends on")) } dd { @if v.deps.is_empty() { "–" } @else { @for d in &v.deps { (task_link(d)) " " } } }
            dt { (tr("Repository")) } dd { code { (dash(&t.repo)) } }
            dt { (tr("Created")) } dd { (clock(Some(t.created))) }
            dt { (tr("Updated")) } dd { (clock(Some(t.updated))) }
        }
    }
}

pub fn task_part(v: &TaskView) -> Markup {
    let t = &v.card.task;
    html! {
        (status(v))
        (super::item::actions(v, true))
        (metadata(v, true))
        (block(tr("Result"), &t.result))
        @if !v.kids.is_empty() {
            section aria-labelledby="h-kids" {
                h2 #h-kids { (tr("Holds")) " " span.count { (completed(v.card.done, v.card.total)) } }
                div.tablewrap { table aria-labelledby="h-kids" {
                    caption.sr-only { (tr("Holds")) }
                    thead { tr { th scope="col" { (tr("Task")) } th scope="col" { (tr("State")) } th scope="col" { (tr("Title")) } th scope="col" { (tr("Class")) } th scope="col" { (tr("Tries")) } th scope="col" { (tr("Updated")) } th scope="col" { (tr("Result")) } } }
                    tbody { @for k in &v.kids { tr data-watch=(k.task.label) data-lane=(k.lane.slug()) data-value=(format!("{}:{}", k.task.updated, k.lane.slug())) {
                        th scope="row" { (task_link(&k.task.label)) }
                        td { (lane_badge(k.lane)) }
                        td { a href=(format!("/task/{}", k.task.label)) { (k.task.title) } }
                        td { (k.task.class) } td.num { (number(k.task.attempts)) } td { (when(Some(k.task.updated))) } td { (k.task.result) }
                    } } }
                } }
            }
        }
        @if !v.runs.is_empty() { section aria-labelledby="h-runs" { h2 #h-runs { (tr("Attempts")) } (runs_table(&v.runs)) } }
        (block(tr("Check output of the last attempt (tail)"), &v.check_tail))
        (block(tr("The agent's last words"), &v.last_words))
        @if !v.events.is_empty() {
            section aria-labelledby="h-ev" {
                h2 #h-ev { (tr("History")) }
                ol.events { @for (ts, actor, kind, data) in &v.events { li { (clock(Some(*ts))) " " span.badge.st-off { (tr(kind)) } " " span.muted { (by(actor)) } " " (data) } } }
            }
        }
    }
}
