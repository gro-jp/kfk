//! the board: every ticket of the chosen levels in the lane where it stands
use super::parts::*;
use crate::lane::{waits_to_be_closed, Lane};
use crate::i18n::{msg, number, tr};
use crate::model::Item;
use maud::{html, Markup};

/// how many cards a lane shows before it points to the grid
pub const LANE_SHOWS: usize = 30;
const LEVELS: [&str; 4] = ["Goals", "+ Milestones", "+ Tasks", "+ Sub tasks"];

pub fn card(i: &Item) -> Markup {
    let t = &i.task;
    html! {
        li.card.{"lane-" (i.lane.slug())} data-watch=(t.label) data-lane=(i.lane.slug()) data-value=(format!("{}:{}:{}:{}:{}:{}", t.updated, i.lane.slug(), i.done, i.total, i.running, i.asks)) {
            div.card-top {
                (kind_tag(&t.kind)) " " (opens(&t.label, html! { (t.label) }, "id", Some(format!("bl-{}", t.label))))
                @if !t.owner.trim().is_empty() { " " span.muted { (t.owner) } }
                " " span.card-when { (when(Some(t.updated))) }
            }
            div.card-title { (opens(&t.label, html! { (t.title) }, "", Some(format!("bt-{}", t.label)))) }
            // a separator stays on the line of what it leads to
            @if let Some(p) = &i.parent { div.card-in { (with_markup("in {parent}", "{parent}", task_link(p))) @if let Some(g) = i.goal.as_ref().filter(|g| *g != p) { " " span.nowrap { "· " (task_link(g)) } } } }
            @if i.total > 0 { div.progress { span.nowrap { (progress(i.done, i.total)) } @if i.running > 0 { " " span.nowrap { "· " (running(i.running)) } } } }
            @if i.lane == Lane::Stuck || i.asks { @if !t.result.is_empty() { p.card-why { (t.result) } } }
            @if i.lane == Lane::Paused && !t.paused { p.card-held { (tr("held by a paused ticket above it")) } }
            @if waits_to_be_closed(i.lane, i.done, i.total) { p.card-held { (to_close()) } }
        }
    }
}

pub fn board_page(lanes: &[(Lane, Vec<&Item>)], levels: usize) -> Markup {
    html! {
        h1 { (tr("Board")) }
        nav.seg aria-label=(tr("Levels shown")) {
            @for (n, name) in LEVELS.iter().enumerate() { a href=(format!("/board?levels={}", n + 1)) aria-current=[(n + 1 == levels).then_some("true")] { (tr(name)) } }
        }
        div #live hx-get=(format!("/part/board?levels={levels}")) hx-trigger="every 5s, kfk-changed from:body" hx-swap="innerHTML" { (board_part(lanes)) }
    }
}

pub fn board_part(lanes: &[(Lane, Vec<&Item>)]) -> Markup {
    html! {
        @if lanes.iter().all(|l| l.1.is_empty()) { (empty(tr("Nothing on the board yet. Give cos a goal."))) }
        @else {
            div.board {
                @for (lane, mine) in lanes {
                    section.col id=(format!("lane-{}", lane.slug())) aria-label=(tr(lane.label())) {
                        h2 { (lane_badge(*lane)) " " span.count data-watch=(lane.slug()) { (number(mine.len() as i64)) } }
                        p.hint { (tr(lane.hint())) }
                        @if mine.is_empty() { p.empty { "–" } }
                        @else {
                            ul.cards { @for i in mine.iter().take(LANE_SHOWS) { (card(i)) } }
                            @if mine.len() > LANE_SHOWS { p.hint { a href=(format!("/grid?lane={}", lane.slug())) { (msg("{count} more in the grid", &[("count", &number((mine.len() - LANE_SHOWS) as i64))])) } } }
                        }
                    }
                }
            }
        }
    }
}
