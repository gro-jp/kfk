//! one agent attempt, and one node session
use super::log::log_part;
use super::parts::*;
use crate::i18n::{msg, number, tr};
use crate::model::{account_label_short, RunView, SessionView};
use kfk_util::now;
use maud::{html, Markup};

fn tokens(input: i64, write: i64, read: i64, output: i64) -> String {
    msg("Input {input} · Cache write {write} · Cache read {read} · Output {output}",
        &[("input", &number(input)), ("write", &number(write)), ("read", &number(read)), ("output", &number(output))])
}

pub fn run_page(v: &RunView) -> Markup {
    let r = &v.run;
    let attempt = number(r.attempt);
    html! {
        nav.crumbs aria-label=(tr("Breadcrumb")) { a href="/goals" { (tr("Goals")) } @if let Some(t) = &v.task { " › " (task_link(&t.label)) " " (t.title) } }
        h1 { (msg("Run {id}", &[("id", &r.id.to_string())])) " " span.muted.small {
            @if let Some(t) = &v.task { (msg("Attempt {attempt} of {ticket}", &[("attempt", &attempt), ("ticket", &t.label)])) } @else { (msg("Attempt {attempt}", &[("attempt", &attempt)])) }
        } }
        p.strip { (state_badge(&r.status)) " " (r.model) "/" (r.effort) }
        dl.meta {
            dt { (tr("Account")) } dd { (account_label_short(r.slot)) }
            dt { (tr("Duration")) } dd { (dur(r.ended.unwrap_or_else(now) - r.started)) }
            dt { (tr("Turns")) } dd { (number(r.turns)) }
            dt { (tr("Weighted tokens")) } dd.num { (number(r.weighted())) }
            dt { (tr("Started")) } dd { (clock(Some(r.started))) }
            dt { (tr("Ended")) } dd { (clock(r.ended)) }
            dt { (tr("Check exit")) } dd.num { @match r.check_rc { Some(rc) => (rc), None => "–" } }
            dt { (tr("Work tree")) } dd { code { (dash(&r.wd)) } }
            dt { (tr("Tokens")) } dd { (tokens(r.in_tok, r.cw_tok, r.cr_tok, r.out_tok)) }
            dt { (tr("Verdict")) } dd { (dash(&r.note)) }
        }
        @if !v.prompt.is_empty() { details.block { summary { (tr("Prompt the agent started from")) } pre { (v.prompt.trim()) } } }
        (block(tr("The agent's last words"), &v.result))
        (block(tr("Check output"), &v.check))
        (log_part(&v.log, &format!("/run/{}", r.id)))
    }
}

pub fn session_page(v: &SessionView) -> Markup {
    let s = &v.session;
    html! {
        nav.crumbs aria-label=(tr("Breadcrumb")) { a href="/nodes" { (tr("Nodes")) } " › " a href=(format!("/node/{}", s.seat)) { (s.seat) } }
        h1 { (msg("Session of {seat}", &[("seat", &s.seat)])) " " span.muted.small { (s.sid) } }
        p.strip { (state_badge(if s.ended.is_none() { "running" } else { "ended" })) " " (s.model) "/" (s.effort) }
        dl.meta {
            dt { (tr("Account")) } dd { (account_label_short(s.slot.unwrap_or(-1))) }
            dt { (tr("Turns")) } dd { (number(v.spend.turns)) }
            dt { (tr("Weighted tokens")) } dd.num { (number(v.spend.weighted())) }
            dt { (tr("Started")) } dd { (clock(Some(s.started))) }
            dt { (tr("Ended")) } dd { (clock(s.ended)) }
            dt { (tr("Tokens")) } dd { (tokens(v.spend.in_tok, v.spend.cw_tok, v.spend.cr_tok, v.spend.out_tok)) }
            dt { (tr("File")) } dd { code { (dash(&s.path)) } }
        }
        (log_part(&v.log, &format!("/session/{}", s.sid)))
    }
}
