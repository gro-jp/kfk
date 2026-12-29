//! the Analytics page (`/analytics`), its part that refreshes itself, and the script and the style sheet that only
//! this page has
use crate::i18n::tr;
use crate::model as m;
use crate::page as p;
use crate::routes::{asset, render, App, JS, Q};
use axum::extract::{Query, State};
use axum::response::Response;

pub async fn page(State(a): State<App>, Query(q): Q) -> Response {
    render(a, move |s, pr| Ok(p::layout(tr("Analytics"), "/analytics", p::analytics_page(&m::analytics(s, pr, q.get("days"))?)))).await
}
pub async fn part(State(a): State<App>, Query(q): Q) -> Response {
    render(a, move |s, pr| Ok(p::analytics_part(&m::analytics(s, pr, q.get("days"))?))).await
}
pub async fn js() -> Response {
    asset(JS, false, include_str!("assets/analytics.js"))
}
pub async fn css() -> Response {
    asset("text/css; charset=utf-8", false, include_str!("assets/analytics.css"))
}
