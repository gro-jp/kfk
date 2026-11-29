//! the board: every ticket of the chosen levels in the lane where it stands
use super::parts::*;
use crate::lane::Lane;
use crate::model::Item;
use maud::{html, Markup};

/// how many cards a lane shows before it points to the grid
pub const LANE_SHOWS: usize = 30;
const LEVELS: [&str; 4] = ["Goals", "+ Milestones", "+ Tasks", "+ Sub tasks"];

pub fn card(i: &Item) -> Markup {
    let t = &i.task;
    html! {
        li.card.{"lane-" (i.lane.slug())} {
            div.card-top { (kind_tag(&t.kind)) " " (opens(&t.label, html! { (t.label) }, "id", Some(format!("bl-{}", t.label)))) " " span.muted { (dash(&t.owner)) } " " span.card-when { (when(Some(t.updated))) } }
            div.card-title { (opens(&t.label, html! { (t.title) }, "", Some(format!("bt-{}", t.label)))) }
            @if let Some(p) = &i.parent { div.card-in { "in " (task_link(p)) @if let Some(g) = i.goal.as_ref().filter(|g| *g != p) { " · " (task_link(g)) } } }
            @if i.total > 0 { div.progress { (progress(i.done, i.total)) @if i.running > 0 { " · " span.num { (i.running) " running" } } } }
            @if i.lane == Lane::Stuck || i.asks { @if !t.result.is_empty() { p.card-why { (t.result) } } }
            @if i.lane == Lane::Paused && !t.paused { p.card-held { "held by a paused ticket above it" } }
        }
    }
}

pub fn board_page(lanes: &[(Lane, Vec<&Item>)], levels: usize) -> Markup {
    html! {
        h1 { "Board" }
        nav.seg aria-label="Levels shown" {
            @for (n, name) in LEVELS.iter().enumerate() { a href=(format!("/board?levels={}", n + 1)) aria-current=[(n + 1 == levels).then_some("true")] { (name) } }
        }
        div #live hx-get=(format!("/part/board?levels={levels}")) hx-trigger="every 5s, kfk-changed from:body" hx-swap="innerHTML" { (board_part(lanes)) }
    }
}

pub fn board_part(lanes: &[(Lane, Vec<&Item>)]) -> Markup {
    html! {
        @if lanes.iter().all(|l| l.1.is_empty()) { (empty("Nothing on the board yet. Give cos a goal.")) }
        @else {
            div.board {
                @for (lane, mine) in lanes {
                    section.col aria-label=(lane.label()) {
                        h3 { (lane_badge(*lane)) " " span.count { (mine.len()) } }
                        p.hint { (lane.hint()) }
                        @if mine.is_empty() { p.empty { "–" } }
                        @else {
                            ul.cards { @for i in mine.iter().take(LANE_SHOWS) { (card(i)) } }
                            @if mine.len() > LANE_SHOWS { p.hint { (mine.len() - LANE_SHOWS) " more; the " a href=(format!("/grid?lane={}", lane.slug())) { "grid" } " has this lane whole." } }
                        }
                    }
                }
            }
        }
    }
}
