//! the routes: each one opens the store, builds a view model and renders it
use crate::i18n::{blocking, msg, tr};
use crate::model as m;
use crate::page as p;
use crate::probe::Probe;
use anyhow::{anyhow, Result};
use axum::extract::{Path, Query, Request, State};
use axum::middleware::{from_fn, Next};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::{routing::get, routing::post, Router};
use kfk_store::Store;
use maud::Markup;
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Clone)]
pub struct App {
    pub kh: String,
    pub probe: Arc<dyn Probe>,
    /// the server listens on a loopback address, so terminals and the pause and resume buttons may be offered
    pub local: bool,
}

type Q = Query<HashMap<String, String>>;

/// run `f` off the async threads (SQLite, files and tmux block); an error becomes a page, not a blank
async fn render<F>(app: App, f: F) -> Response
where
    F: FnOnce(&Store, &dyn Probe) -> Result<Markup> + Send + 'static,
{
    let out = blocking(move || Store::open(&app.kh).and_then(|s| f(&s, app.probe.as_ref()))).await;
    match out.ok().unwrap_or(Err(anyhow!("the page could not be built"))) {
        Ok(page) => (NO_FRAME, page).into_response(),
        Err(e) => {
            let (code, msg) = error_message(&e.to_string(), PAGE_FAILED);
            (code, NO_FRAME, p::error_page(code.as_u16(), &msg)).into_response()
        }
    }
}

/// no other site may show these pages inside its own, where a click could be steered onto a button
pub(crate) const NO_FRAME: [(header::HeaderName, &str); 2] = [(header::X_FRAME_OPTIONS, "DENY"), (header::CONTENT_SECURITY_POLICY, "frame-ancestors 'none'")];

/// what a page or a part says when it cannot be shown
const PAGE_FAILED: &str = "The page could not be built.";
/// what a button's answer says when its action ran into an error: the action may have been done in part (a pause is
/// written before the ticket is read again), so the reader is told to look
const ACTION_FAILED: &str = "An error stopped the action: {reason}. Reload to see whether the ticket changed.";

/// What the reader is told of an error, in the page's language. A ticket, run, node, session or action that does
/// not exist is a 404 that names it. Anything else is written to the web view's log (log/web.log) and said with
/// `failed`, which carries the error itself where it has a `{reason}`.
fn error_message(error: &str, failed: &str) -> (StatusCode, String) {
    const HINT: &str = ": a ticket is written G-1, M-2, T-3 or T-3.1";
    for (prefix, key) in [("no ticket ", "no ticket {id}"), ("no run ", "no run {id}"), ("no node ", "no node {id}"), ("no session ", "no session {id}"), ("no such action ", "no such action {id}")] {
        if let Some(id) = error.strip_prefix(prefix) {
            // a label that is not written as one is said with how it is written
            let (id, key) = id.strip_suffix(HINT).map_or((id, key), |id| (id, "no ticket {id}: a ticket is written G-1, M-2, T-3 or T-3.1"));
            return (StatusCode::NOT_FOUND, msg(key, &[("id", id)]));
        }
    }
    eprintln!("kfk web: {error}");
    (StatusCode::INTERNAL_SERVER_ERROR, msg(failed, &[("reason", error)]))
}

fn id(s: &str) -> Result<i64> {
    s.parse().map_err(|_| anyhow!("no run {s:?}"))
}

fn page_of(q: &HashMap<String, String>) -> (Option<usize>, bool) {
    (q.get("page").and_then(|x| x.parse().ok()), q.get("all").map(|x| x == "1").unwrap_or(false))
}

async fn overview(State(a): State<App>) -> Response {
    render(a, |s, pr| Ok(p::layout(tr("Overview"), "/", p::overview_page(&m::overview(s, pr)?)))).await
}
async fn overview_part(State(a): State<App>) -> Response {
    render(a, |s, pr| Ok(p::overview_part(&m::overview(s, pr)?))).await
}
async fn task(State(a): State<App>, Path(t): Path<String>) -> Response {
    let local = a.local;
    render(a, move |s, _| {
        let v = m::task_view(s, &t, local)?;
        Ok(p::layout(&format!("{} {}", v.card.task.label, v.card.task.title), "/goals", p::task_page(&v)))
    })
    .await
}
async fn task_part(State(a): State<App>, Path(t): Path<String>) -> Response {
    let local = a.local;
    render(a, move |s, _| Ok(p::task_part(&m::task_view(s, &t, local)?))).await
}
/// like `render`, for what is shown inside a page (the drawer, a ticket's live part): an error is a few words in
/// that place, not a page of its own
async fn render_part<F>(app: App, page: bool, failed: &'static str, f: F) -> Response
where
    F: FnOnce(&Store) -> Result<Markup> + Send + 'static,
{
    let out = blocking(move || Store::open(&app.kh).and_then(|s| f(&s))).await;
    match out.ok().unwrap_or(Err(anyhow!("the answer could not be built"))) {
        Ok(part) => (NO_FRAME, part).into_response(),
        Err(e) => {
            let (code, msg) = error_message(&e.to_string(), failed);
            (code, NO_FRAME, p::refusal(&msg, page)).into_response()
        }
    }
}
/// the ticket in the drawer
async fn item_part(State(a): State<App>, Path(t): Path<String>) -> Response {
    let local = a.local;
    render_part(a, false, PAGE_FAILED, move |s| Ok(p::item_part(&m::task_view(s, &t, local)?))).await
}
/// A button was pressed: pause or resume a ticket, then show it again. Refused unless the request comes from one
/// of kfk's own pages on this machine. On success the page is told (`kfk-changed`) so that it refreshes at once.
async fn item_act(State(a): State<App>, Path((t, verb)): Path<(String, String)>, Query(q): Q, h: HeaderMap) -> Response {
    let head = |name: &str| h.get(name).and_then(|v| v.to_str().ok()).map(str::to_string);
    let (local, host, origin, scripted, page) = (a.local, head("host"), head("origin"), head("hx-request").as_deref() == Some("true"), q.get("to").map(|x| x == "page").unwrap_or(false));
    let kh = a.kh.clone();
    let refused = blocking(move || Store::open(&kh).map(|s| crate::act::admitted(&crate::act::Asked { enabled: s.cfg("web_actions") != "off", local, host: host.as_deref(), origin: origin.as_deref(), scripted }).err())).await;
    // (the store that could not be opened, or the thread that asked it: either way the cause goes to log/web.log)
    match refused.map_err(anyhow::Error::from).and_then(|r| r) {
        Ok(None) => {}
        Ok(Some(why)) => return (StatusCode::FORBIDDEN, NO_FRAME, p::refusal(why.why(), page)).into_response(),
        Err(e) => {
            eprintln!("kfk web: {e:#}");
            return (StatusCode::INTERNAL_SERVER_ERROR, NO_FRAME, p::refusal(tr("The store could not be opened."), page)).into_response();
        }
    }
    let shown = render_part(a, page, ACTION_FAILED, move |s| {
        let notice = crate::act::act(s, &t, &verb)?;
        let v = m::TaskView { notice, ..m::task_view(s, &t, local)? };
        Ok(if page { p::task_part(&v) } else { p::item_part(&v) })
    })
    .await;
    ([("HX-Trigger", "kfk-changed")], shown).into_response()
}
/// `?open=G-1,M-2` or `?open=*&shut=M-3`: which tickets of the tree are open
fn open(q: &HashMap<String, String>) -> m::Open {
    m::Open::read(q.get("open").map(String::as_str), q.get("shut").map(String::as_str))
}
async fn goals(State(a): State<App>, Query(q): Q) -> Response {
    render(a, move |s, _| Ok(p::layout(tr("Goals"), "/goals", p::goals_page(&m::forest(s)?, &open(&q))))).await
}
async fn goals_part(State(a): State<App>, Query(q): Q) -> Response {
    render(a, move |s, _| Ok(p::goals_part(&m::forest(s)?, &open(&q)))).await
}
/// what one ticket of the tree holds, fetched when it is opened
async fn kids_part(State(a): State<App>, Path(t): Path<String>, Query(q): Q) -> Response {
    render_part(a, false, PAGE_FAILED, move |s| p::kids_part(&m::forest(s)?, &t, &open(&q)).ok_or_else(|| anyhow!("no ticket {t}"))).await
}
/// `?levels=1..4`: goals only, with milestones (the default), with tasks, with sub tasks
fn levels(q: &HashMap<String, String>) -> usize {
    q.get("levels").and_then(|x| x.parse::<usize>().ok()).unwrap_or(2).clamp(1, 4)
}
async fn board(State(a): State<App>, Query(q): Q) -> Response {
    render(a, move |s, _| {
        let (f, n) = (m::forest(s)?, levels(&q));
        Ok(p::layout(tr("Board"), "/board", p::board_page(&m::board(&f, n), n)))
    })
    .await
}
async fn board_part(State(a): State<App>, Query(q): Q) -> Response {
    render(a, move |s, _| Ok(p::board_part(&m::board(&m::forest(s)?, levels(&q))))).await
}
/// `?q=words&lane=<slug>&sort=<column>&dir=desc&n=<rows>`: see `model::Ask`
async fn grid(State(a): State<App>, Query(q): Q) -> Response {
    render(a, move |s, _| Ok(p::layout(tr("Grid"), "/grid", p::grid_page(&m::grid(&m::forest(s)?, &m::Ask::read(&q)))))).await
}
/// The grid's part of its page, after a filter, a sort or "show more". The address the page then has is said in a
/// header of kfk's own, which the page script puts in the address bar. htmx's `HX-Replace-Url` would do that too,
/// and would also keep a copy of the whole page, tickets and all, in the browser's storage at every step.
async fn grid_part(State(a): State<App>, Query(q): Q) -> Response {
    let ask = m::Ask::read(&q);
    let at = format!("/grid{}", ask.query());
    let part = render(a, move |s, _| Ok(p::grid_part(&m::grid(&m::forest(s)?, &ask)))).await;
    ([("X-Kfk-Address", at)], part).into_response()
}
async fn agents(State(a): State<App>) -> Response {
    render(a, |s, _| Ok(p::layout(tr("Agents"), "/agents", p::agents_page(&m::agents(s)?, s.cfgi("max_agents"))))).await
}
async fn agents_part(State(a): State<App>) -> Response {
    render(a, |s, _| Ok(p::agents_part(&m::agents(s)?, s.cfgi("max_agents")))).await
}
async fn run(State(a): State<App>, Path(r): Path<String>, Query(q): Q) -> Response {
    render(a, move |s, pr| {
        let (page, all) = page_of(&q);
        Ok(p::layout(&msg("Run {id}", &[("id", &r)]), "/agents", p::run_page(&m::run_view(s, pr, id(&r)?, page, all)?)))
    })
    .await
}
async fn nodes(State(a): State<App>) -> Response {
    render(a, |s, pr| Ok(p::layout(tr("Nodes"), "/nodes", p::nodes_page(&m::nodes(s, pr)?)))).await
}
async fn nodes_part(State(a): State<App>) -> Response {
    render(a, |s, pr| Ok(p::nodes_part(&m::nodes(s, pr)?))).await
}
async fn node(State(a): State<App>, Path(n): Path<String>) -> Response {
    let local = a.local;
    render(a, move |s, pr| Ok(p::layout(&n, "/nodes", p::node_page(&m::node_view(s, pr, local, &n)?)))).await
}
async fn shell(State(a): State<App>, Path(n): Path<String>) -> Response {
    let local = a.local;
    render(a, move |s, pr| Ok(p::shell_page(&crate::shell::shell_view(s, pr, local, &n)?))).await
}
async fn node_part(State(a): State<App>, Path(n): Path<String>) -> Response {
    let local = a.local;
    render(a, move |s, pr| Ok(p::node_part(&m::node_view(s, pr, local, &n)?))).await
}
async fn session(State(a): State<App>, Path(sid): Path<String>, Query(q): Q) -> Response {
    render(a, move |s, pr| {
        let (page, all) = page_of(&q);
        Ok(p::layout(tr("Session"), "/nodes", p::session_page(&m::session_view(s, pr, &sid, page, all)?)))
    })
    .await
}
async fn accounts(State(a): State<App>) -> Response {
    render(a, |s, _| Ok(p::layout(tr("Accounts"), "/accounts", p::accounts_page(&m::accounts(s)?)))).await
}
async fn history(State(a): State<App>, Query(q): Q) -> Response {
    render(a, move |s, _| Ok(p::layout(tr("History"), "/history", p::history_page(&m::history(s, q.get("days").and_then(|d| d.parse().ok()).unwrap_or(1.0), q.get("page").and_then(|n| n.parse().ok()))?)))).await
}
/// the number settings: what each is at, what it does, and when a change of it applies
async fn settings(State(a): State<App>) -> Response {
    let local = a.local;
    render(a, move |s, pr| Ok(p::layout(tr("Settings"), "/settings", p::settings_page(&m::settings(s, pr, local)?)))).await
}
async fn css() -> Response {
    ([(header::CONTENT_TYPE, "text/css; charset=utf-8"), (header::CACHE_CONTROL, "no-cache")], include_str!("assets/app.css")).into_response()
}
async fn htmx() -> Response {
    ([(header::CONTENT_TYPE, "text/javascript; charset=utf-8"), (header::CACHE_CONTROL, "max-age=86400")], include_str!("assets/htmx.min.js")).into_response()
}
/// a bundled library is kept by the browser for a day; kfk's own script is always fetched fresh
fn asset(kind: &'static str, keep: bool, body: &'static str) -> Response {
    ([(header::CONTENT_TYPE, kind), (header::CACHE_CONTROL, if keep { "max-age=86400" } else { "no-cache" })], body).into_response()
}
const JS: &str = "text/javascript; charset=utf-8";
async fn xterm() -> Response {
    asset(JS, true, include_str!("assets/xterm.js"))
}
async fn xterm_fit() -> Response {
    asset(JS, true, include_str!("assets/xterm-addon-fit.js"))
}
async fn term_js() -> Response {
    asset(JS, false, include_str!("assets/term.js"))
}
async fn app_js() -> Response {
    asset(JS, false, include_str!("assets/app.js"))
}
async fn xterm_css() -> Response {
    asset("text/css; charset=utf-8", true, include_str!("assets/xterm.css"))
}
/// kfk's mark, which every page names as the icon of its tab, at an address that carries the release
/// (`MARK_AT`): what a browser keeps of it, it keeps for that release.
async fn mark() -> Response {
    asset("image/svg+xml", true, p::MARK)
}
async fn missing() -> Response {
    (StatusCode::NOT_FOUND, p::error_page(404, tr("There is no such page."))).into_response()
}

/// Path extraction and method matching can reject a request before a view is called.
async fn request_errors(req: Request, next: Next) -> Response {
    let path = req.uri().path();
    // (with its closing stroke: /settings is a page)
    let setting = path.starts_with("/setting/");
    let inside = setting || path.starts_with("/part/") || path.starts_with("/item/");
    let page = path.starts_with("/part/task/") || req.uri().query().unwrap_or_default().split('&').any(|q| q == "to=page");
    let mut response = next.run(req).await;
    let reason = match response.status() {
        StatusCode::BAD_REQUEST => tr("This address is invalid."),
        StatusCode::METHOD_NOT_ALLOWED => tr("This request method is unavailable here."),
        _ => return response,
    };
    let markup = match (setting, inside) {
        (true, _) => p::setting_refused(reason),
        (_, true) => p::refusal(reason, page),
        _ => p::error_page(response.status().as_u16(), reason),
    };
    *response.body_mut() = axum::body::Body::from(markup.into_string());
    let headers = response.headers_mut();
    headers.remove(header::CONTENT_LENGTH);
    headers.insert(header::CONTENT_TYPE, "text/html; charset=utf-8".parse().unwrap());
    for (name, value) in NO_FRAME {
        headers.insert(name, value.parse().unwrap());
    }
    response
}

pub fn router(app: App) -> Router {
    Router::new()
        .route("/", get(overview))
        .route("/part/overview", get(overview_part))
        .route("/task/{id}", get(task))
        .route("/part/task/{id}", get(task_part))
        .route("/part/item/{id}", get(item_part))
        .route("/item/{id}/{verb}", post(item_act))
        .route("/goals", get(goals))
        .route("/part/goals", get(goals_part))
        .route("/part/kids/{id}", get(kids_part))
        .route("/board", get(board))
        .route("/part/board", get(board_part))
        .route("/grid", get(grid))
        .route("/part/grid", get(grid_part))
        .route("/agents", get(agents))
        .route("/part/agents", get(agents_part))
        .route("/run/{id}", get(run))
        .route("/nodes", get(nodes))
        .route("/part/nodes", get(nodes_part))
        .route("/node/{seat}", get(node))
        .route("/part/node/{seat}", get(node_part))
        .route("/shell/{seat}", get(shell))
        .route("/ws/node/{seat}", get(crate::ws::ws_node))
        .route("/session/{sid}", get(session))
        .route("/accounts", get(accounts))
        .route("/history", get(history))
        .route("/settings", get(settings))
        .route("/setting/{key}/{verb}", post(crate::tune::act))
        .route("/assets/app.css", get(css))
        .route("/assets/htmx.min.js", get(htmx))
        .route("/assets/xterm.js", get(xterm))
        .route("/assets/xterm-addon-fit.js", get(xterm_fit))
        .route("/assets/xterm.css", get(xterm_css))
        .route("/assets/term.js", get(term_js))
        .route("/assets/app.js", get(app_js))
        .route("/assets/kfk.svg", get(mark))
        .route("/healthz", get(|| async { "ok" }))
        // a page names its icon itself (/assets/kfk.svg). A browser asks here for an address that is no page;
        // saying once a day that there is nothing keeps a failed request out of its console
        .route("/favicon.ico", get(|| async { (StatusCode::NO_CONTENT, [(header::CACHE_CONTROL, "max-age=86400")]) }))
        .fallback(missing)
        .layer(from_fn(request_errors))
        .layer(from_fn(crate::i18n::negotiate))
        .with_state(app)
}
