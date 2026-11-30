//! the agents at work now
use super::parts::*;
use crate::model::{account_label_short, AgentRow};
use kfk_util::now;
use maud::{html, Markup};

pub fn agents_page(agents: &[AgentRow], max: i64) -> Markup {
    html! {
        h1 { "Agents" }
        div #live hx-get="/part/agents" hx-trigger="every 4s, kfk-changed from:body" hx-swap="innerHTML" { (agents_part(agents, max)) }
    }
}

pub fn agents_part(agents: &[AgentRow], max: i64) -> Markup {
    html! {
        p.strip { span.num { (agents.len()) " of " (max) } " agents at work. Each is one attempt at one task and exits when it is done." }
        @if agents.is_empty() { (empty("No agent is running.")) }
        @else {
            table aria-label="Agents at work" {
                thead { tr { th scope="col" { "Run" } th scope="col" { "Task" } th scope="col" { "Model" } th scope="col" { "Account" } th scope="col" { "Running for" } } }
                tbody { @for a in agents { tr {
                    td { a.id href=(format!("/run/{}", a.run.id)) { "run " (a.run.id) } }
                    td { (task_link(&a.label)) " " (a.title) @if let Some(u) = &a.under { " " span.muted { "in " (task_link(u)) } } }
                    td { (a.run.model) "/" (a.run.effort) }
                    td.num { (account_label_short(a.run.slot)) }
                    td.num { (dur(now() - a.run.started)) }
                } } }
            }
        }
    }
}
