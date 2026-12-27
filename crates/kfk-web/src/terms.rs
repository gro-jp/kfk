//! the page of several terminals (`/terminals`), the list on it that refreshes itself, and the script and the style
//! sheet that only this page has
use crate::i18n::tr;
use crate::page as p;
use crate::routes::{asset, render, App, JS};
use crate::shell::terms_view;
use axum::extract::State;
use axum::response::Response;

pub async fn page(State(a): State<App>) -> Response {
    let local = a.local;
    render(a, move |s, pr| Ok(p::layout(tr("Terminals"), "/terminals", p::terms_page(&terms_view(s, pr, local)?)))).await
}
pub async fn part(State(a): State<App>) -> Response {
    let local = a.local;
    render(a, move |s, pr| Ok(p::terms_part(&terms_view(s, pr, local)?))).await
}
pub async fn js() -> Response {
    asset(JS, false, include_str!("assets/terms.js"))
}
pub async fn css() -> Response {
    asset("text/css; charset=utf-8", false, include_str!("assets/terms.css"))
}
