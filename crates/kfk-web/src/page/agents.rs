//! the agents at work now
use super::parts::*;
use crate::i18n::{msg, number, tr};
use crate::model::{account_label_short, AgentRow};
use kfk_util::now;
use maud::{html, Markup};

pub fn agents_page(agents: &[AgentRow], max: i64) -> Markup {
    html! {
        h1 { (tr("Agents")) }
        div #live hx-get="/part/agents" hx-trigger="every 4s, kfk-changed from:body" hx-swap="innerHTML" { (agents_part(agents, max)) }
    }
}

pub fn agents_part(agents: &[AgentRow], max: i64) -> Markup {
    html! {
        p.strip data-watch="active-agents" data-value=(agents.len()) {
            (msg("{active} of {limit} agent slots in use.", &[("active", &number(agents.len() as i64)), ("limit", &number(max))]))
        }
        @if agents.is_empty() { (empty(tr("No agent is running."))) }
        @else {
            div.tablewrap role="region" tabindex="0" aria-label=(tr("Agents at work")) {
                table aria-label=(tr("Agents at work")) {
                    caption.sr-only { (tr("Agents at work")) }
                    thead { tr { @for label in ["Run", "Task", "Parent", "Model", "Account", "Running for"] { th scope="col" { (tr(label)) } } } }
                    tbody { @for a in agents { tr data-watch=(format!("run-{}", a.run.id)) data-value=(a.run.slot) {
                        th scope="row" { a.id href=(format!("/run/{}", a.run.id)) { (msg("run {id}", &[("id", &a.run.id.to_string())])) } }
                        td { (task_link(&a.label)) " " (a.title) }
                        td { @if let Some(u) = &a.under { (task_link(u)) } @else { "–" } }
                        td { (a.run.model) "/" (a.run.effort) }
                        td.num { (account_label_short(a.run.slot)) }
                        td.num { (dur(now() - a.run.started)) }
                    } } }
                }
            }
        }
    }
}
