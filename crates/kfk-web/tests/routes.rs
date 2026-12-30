mod common;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use common::*;
use http_body_util::BodyExt;
use kfk_web::{router, App};
use std::sync::Arc;
use tower::ServiceExt;

async fn get(app: &App, path: &str) -> (StatusCode, String) {
    get_with(app, path, &[]).await
}

async fn get_with(app: &App, path: &str, headers: &[(&str, &str)]) -> (StatusCode, String) {
    send(app, "GET", path, headers).await
}

/// a press of a button as kfk's own page makes it: from this address, by the page script
const OURS: [(&str, &str); 3] = [("host", "127.0.0.1:7878"), ("origin", "http://127.0.0.1:7878"), ("hx-request", "true")];

async fn post(app: &App, path: &str, headers: &[(&str, &str)]) -> (StatusCode, String) {
    send(app, "POST", path, headers).await
}

async fn send(app: &App, method: &str, path: &str, headers: &[(&str, &str)]) -> (StatusCode, String) {
    let mut req = Request::builder().method(method).uri(path);
    for (k, v) in headers {
        req = req.header(*k, *v);
    }
    let r = router(app.clone()).oneshot(req.body(Body::empty()).unwrap()).await.unwrap();
    let status = r.status();
    (status, String::from_utf8(r.into_body().collect().await.unwrap().to_bytes().to_vec()).unwrap())
}

#[tokio::test]
async fn every_page_renders_and_drills_down() {
    let w = world();
    let app = App { kh: w.s.kh.clone(), probe: Arc::new(Fake::default()), local: true };
    let (st, home) = get(&app, "/").await;
    assert_eq!(st, StatusCode::OK);
    for needle in ["<!DOCTYPE html>", "<html lang=\"en\">", "Skip to content", "aria-current=\"page\"", "hx-get=\"/part/overview\"", "Needs you", "accept the folder trust dialog", "needs owner: which region?", "Goals and milestones", "In flight", "Paused", "Stuck", "Planned", "Queued", "2 of 3 nodes up", "1 of 8 agents at work", "coordination share", "id=\"drawer\"", "src=\"/assets/app.js\""] {
        assert!(home.contains(needle), "overview lacks {needle:?}");
    }
    // the nodes, the agents and the board have pages of their own, each in the top navigation
    for needle in ["one@x", "a running child", "milestone in flight"] {
        assert!(!home.contains(needle), "the overview still holds {needle:?}");
    }
    for href in ["/goals", "/board", "/grid", "/agents", "/nodes", "/terminals", "/accounts", "/analytics", "/history", "/settings"] {
        assert!(home.contains(&format!("<li><a href=\"{href}\">")), "{href}");
    }
    let (st, part) = get(&app, "/part/overview").await;
    assert!(st == StatusCode::OK && !part.contains("<html") && part.contains("Goals and milestones"));
    // the lanes as one bar over their counts, hidden from screen readers; a pulse while an agent is at work; each
    // question watched by itself; and the words the page script says, and shows while the updates are held
    for needle in ["<div class=\"lanebar\" aria-hidden=\"true\">", "<span class=\"lb-flight\" style=\"flex-grow:", "<span class=\"pulse\" aria-hidden=\"true\"></span>1 of 8 agents at work", "<section class=\"needs\" aria-labelledby=\"h-needs\">", "#icon-needs",
        "data-need=\"cos\" data-value=\"waiting for the owner: accept the folder trust dialog (kfk attach)\"", "data-need=\"M-5\"", "data-needs=\"Needs you now: {items}\"", "data-stuck=\"Stuck now: {items}\"", "data-done=\"Done now: {items}\"",
        "data-answered=\"No longer waiting for you: {items}\"", "<p class=\"paused-note\" hidden>", "Updates are paused in this tab.", "data-resume-updates"] {
        assert!(home.contains(needle), "overview lacks {needle:?}");
    }
    assert!(!home.contains("lb-paused") && !home.contains("data-updated")); // a lane with nothing in it has no part of the bar

    let (st, t) = get(&app, "/task/T-2").await;
    assert_eq!(st, StatusCode::OK);
    for needle in ["a failed child", "the spec", "the dod", "check said no", "last words", "a note from o1", &format!("/run/{}", w.run), "/task/M-1", "/task/T-1", "Breadcrumb", "the test cases", "what it is judged on"] {
        assert!(t.contains(needle), "task page lacks {needle:?}");
    }
    assert!(get(&app, "/part/task/M-1").await.1.contains("a running child"));
    // a ticket is found however its label is typed, and by the label it had before the levels
    w.s.c.execute("update tasks set old='T-40' where label='M-1'", []).unwrap();
    for path in ["/task/m1", "/task/T40", "/task/40"] {
        assert!(get(&app, path).await.1.contains(" M-1 milestone in flight</h1>"), "{path}");
    }
    assert!(get(&app, "/task/M-1").await.1.contains("(was T40)"));
    assert!(get(&app, "/task/G-1").await.1.contains("<h1><span class=\"kind kind-goal\">goal</span> G-1 the goal</h1>"));

    let (st, r) = get(&app, &format!("/run/{}", w.run)).await;
    assert_eq!(st, StatusCode::OK);
    for needle in ["the prompt", "the verdict", "I did &lt;it&gt;", "make test", "tool call", "Show bookkeeping lines too", "4 lines, read from disk"] {
        assert!(r.contains(needle), "run page lacks {needle:?}");
    }
    assert!(!r.contains("rate_limit_event"));
    let (_, all) = get(&app, &format!("/run/{}?all=1&page=1", w.run)).await;
    assert!(all.contains("rate_limit_event") && all.contains("Hide bookkeeping lines"));
    // An attempt that ran on an API key says so wherever its account stands; one on a subscription, or of a kfk that
    // knew no kinds, shows its slot alone.
    let task: String = w.s.c.query_row("select t.label from runs r join tasks t on t.id=r.task where r.id=?1", [w.run], |r| r.get(0)).unwrap();
    let on = |kind: &str| w.s.c.execute(&format!("update runs set kind={kind}"), []).unwrap();
    for (kind, says) in [("null", false), ("'sub'", false), ("'key'", true)] {
        on(kind);
        for path in [format!("/run/{}", w.run), format!("/task/{task}"), "/agents".to_string()] {
            assert_eq!(get(&app, &path).await.1.contains(" · API key"), says, "{path} {kind}");
        }
    }
    on("null");

    let (st, n) = get(&app, "/nodes").await;
    assert!(st == StatusCode::OK && n.contains("/node/o2") && n.contains("stopped"));
    let (st, cos) = get(&app, "/node/cos").await;
    assert_eq!(st, StatusCode::OK);
    for needle in ["chief of staff", "data-term=\"cos\"", "/session/sid-cos", "Tokens by hour", "hx-get=\"/part/node/cos\""] {
        assert!(cos.contains(needle), "node page lacks {needle:?}");
    }
    let (_, o1) = get(&app, "/node/o1").await;
    assert!(o1.contains("orchestrator") && o1.contains("milestone queued"));
    assert!(get(&app, "/node/o2").await.1.contains("The node is not up"));
    assert!(get(&app, "/part/node/o1").await.1.contains("Open work it owns"));
    let (st, se) = get(&app, "/session/sid-cos").await;
    assert!(st == StatusCode::OK && se.contains("the goal") && se.contains("prompt"));

    let (st, acc) = get(&app, "/accounts").await;
    assert!(st == StatusCode::OK && acc.contains("two@x") && acc.contains("97%") && acc.contains("limit") && acc.contains("1 agent"));
    // what kind each is; and with none that is on, where the work goes instead
    const NONE_ON: &str = "No account in the pool is on. All new work uses the saved login.";
    assert_eq!((acc.matches("<td class=\"nowrap\">subscription</td>").count(), acc.contains("<td class=\"nowrap\">API key</td>"), acc.contains(NONE_ON)), (2, false, false));
    w.s.c.execute("update accounts set kind='key' where slot=1", []).unwrap();
    let (_, acc) = get(&app, "/accounts").await;
    assert_eq!((acc.matches("<td class=\"nowrap\">subscription</td>").count(), acc.contains("<td class=\"nowrap\">API key</td>"), acc.contains(NONE_ON)), (1, true, true));
    // what a key may cost and has cost, or why it is off; and no way to turn it on from here
    const OFF: &str = "No agent uses it until it is turned on with an amount (kfk on).";
    assert!(acc.contains(OFF) && !acc.contains("agents use the API key"));
    fn table(page: &str) -> &str {
        page.split_once("<table").unwrap().1.split_once("</table>").unwrap().0
    }
    let badges = |page: &str| (table(page).matches("st-ok").count(), table(page).matches("st-off").count());
    let off = badges(&acc);
    assert_eq!(off.0, 0, "{off:?}: nothing is on");
    assert!(w.s.pay(1, 20.0, "https://gate.example.com").unwrap());
    let ran = |status: &str, cost: f64| w.s.c.execute("insert into runs(task,attempt,slot,model,effort,status,started,cost,kind) values(1,1,1,'sonnet','e',?1,1,?2,'key')", (status, cost)).unwrap();
    ran("pass", 4.1);
    ran("running", 0.0);
    let mark = [("blocked".to_string(), kfk_usage::Win { util: Some(100.0), status: Some("rejected".into()), reset: Some(kfk_util::now() + 600.0) })].into_iter().collect();
    w.s.record_windows(1, &mark, "sonnet").unwrap();
    let (_, acc) = get(&app, "/accounts").await;
    for needle in ["$4.10 of $20 used, by estimate", "$10 set aside for agents at work", "Left alone for sonnet models until ", "When that login turns a task down (at its usage limit, say), agents use the API key that is on."] {
        assert!(acc.contains(needle), "{needle}");
    }
    assert!(!acc.contains(OFF) && !acc.contains("gate.example.com") && badges(&acc).0 == 1);
    assert!(!table(&acc).contains("<button") && !table(&acc).contains("<form"));
    ran("pass", 16.0);
    let (_, acc) = get(&app, "/accounts").await;
    assert!(acc.contains("$20.10 of $20 used, by estimate") && acc.contains("The amount is used up: no agent is started on it.") && !acc.contains("set aside") && !acc.contains("agents use the API key"));
    assert_eq!(badges(&acc), off);
    w.s.c.execute("delete from runs where kind='key'", []).unwrap();
    for (why, says) in [("Credit balance too low", "Credit balance too low"), ("the $20 that its owner said yes to are used up", "the $20 that its owner said yes to are used up"), ("Claude Code did not use it: it had a key from ANTHROPIC_API_KEY", "Claude Code did not use it: it had a key from ANTHROPIC_API_KEY")] {
        w.s.c.execute("update accounts set paid_after=null, windows='{}', unpaid=?1 where slot=1", [why]).unwrap();
        let (_, acc) = get(&app, "/accounts").await;
        assert!(acc.contains(&format!("kfk turned it off: {says}")) && !acc.contains("agents use the API key") && badges(&acc) == off, "{why}");
    }
    w.s.c.execute("update accounts set kind='sub', unpaid=null where slot=1", []).unwrap();
    let (st, h) = get(&app, "/history?days=7").await;
    assert!(st == StatusCode::OK && h.contains("Events, newest first") && h.contains("Agent runs by class and model") && h.contains("Node spend") && h.contains("Milestones touched") && h.contains("href=\"/task/M-1\""));
    assert_eq!(get(&app, "/history?days=junk").await.0, StatusCode::OK);
    assert!(!h.contains("Event pages")); // one page: no pager
    assert_eq!(get(&app, "/history?page=junk").await.0, StatusCode::OK);

    for (path, status) in [("/task/9999", 404), ("/task/abc", 404), ("/run/9999", 404), ("/run/abc", 404), ("/node/o9", 404), ("/session/none", 404), ("/nothing", 404)] {
        let (st, body) = get(&app, path).await;
        assert_eq!(st.as_u16(), status, "{path}");
        assert!(body.contains("Not found") && body.contains("Back to the overview"), "{path}");
    }
    assert_eq!(get(&app, "/healthz").await.1, "ok");
    assert!(get(&app, "/assets/app.css").await.1.contains("prefers-color-scheme"));
    assert!(get(&app, "/assets/htmx.min.js").await.1.contains("htmx"));
}

#[tokio::test]
async fn an_empty_home_explains_itself_and_a_broken_one_is_an_error_page() {
    let s = kfk_store::Store::temp();
    let app = App { kh: s.kh.clone(), probe: Arc::new(Fake { up: false, ..Default::default() }), local: true };
    let (st, home) = get(&app, "/").await;
    assert_eq!(st, StatusCode::OK);
    for needle in ["Nothing is waiting for you.", "0 of 0 nodes up", "No goal yet. Give cos a goal.", "<section class=\"needs calm\"", "#icon-done"] {
        assert!(home.contains(needle), "{needle:?}");
    }
    assert!(!home.contains("class=\"pulse\"") && !home.contains("lanebar"));
    assert!(get(&app, "/goals").await.1.contains("No goal yet. Give cos a goal."));
    assert!(get(&app, "/board").await.1.contains("Nothing on the board yet."));
    assert!(get(&app, "/grid").await.1.contains("No ticket yet."));
    assert!(get(&app, "/agents").await.1.contains("No agent is running."));
    assert!(get(&app, "/nodes").await.1.contains("No node has been started yet."));
    assert!(get(&app, "/accounts").await.1.contains("The pool is empty"));
    assert!(get(&app, "/history").await.1.contains("History"));
    let broken = App { kh: "/dev/null/nope".into(), probe: Arc::new(Fake::default()), local: true };
    let (st, body) = get(&broken, "/").await;
    assert!(st == StatusCode::INTERNAL_SERVER_ERROR && body.contains("Something failed"));
}

/// What a screen reader and a keyboard go by, on every page: one top heading and headings that go down a level
/// at a time; a name for every table and a scope for every header cell; landmarks with names; a language; the
/// way past the navigation; and a drawer that can take the focus when a ticket is opened in it.
#[tokio::test]
async fn every_page_can_be_read_without_seeing_it() {
    let w = world();
    // (the number is the one this very build has, not one written down here)
    let release = concat!("<p class=\"release\">v", env!("CARGO_PKG_VERSION"), "</p>");
    let app = App { kh: w.s.kh.clone(), probe: Arc::new(Fake::default()), local: true };
    // (the Settings page with its fields and buttons, which it has only where the switch is on)
    w.s.set_cfg("web_settings", "on").unwrap();
    let run = w.run;
    // one drawing of kfk's mark: a page names it as the icon of its tab, and carries the same file beside the name
    let r = router(app.clone()).oneshot(Request::builder().uri("/assets/kfk.svg").body(Body::empty()).unwrap()).await.unwrap();
    assert_eq!((r.status(), r.headers()["content-type"].to_str().unwrap(), r.headers()["cache-control"].to_str().unwrap()), (StatusCode::OK, "image/svg+xml", "max-age=86400"));
    let mark = String::from_utf8(r.into_body().collect().await.unwrap().to_bytes().to_vec()).unwrap();
    assert!(mark.starts_with("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"") && mark.trim_end().ends_with("</svg>") && mark.len() < 1024, "{mark}");
    // a page carries the file's text as it is: it is a drawing and nothing that would reach into the page
    for part in ["<?xml", "<style", "<script", "<title", " id=", "href", " on"] {
        assert!(!mark.contains(part), "the mark holds {part:?}");
    }
    for path in ["/".to_string(), "/goals?open=*".into(), "/board?levels=4".into(), "/grid".into(), "/grid?q=nothing-has-this".into(), "/agents".into(), "/nodes".into(), "/node/cos".into(), "/terminals".into(), "/analytics".into(), "/accounts".into(), "/history".into(), "/settings".into(), "/task/M-1".into(), "/task/T-2".into(), format!("/run/{run}"), "/session/sid-cos".into(), "/no-such-page".into()] {
        let page = get(&app, &path).await.1;
        assert!(page.contains("<html lang=\"en\">") && page.contains("<a class=\"skip\" href=\"#main\">Skip to content</a>") && page.contains("<main id=\"main\" tabindex=\"-1\">") && page.contains("<nav aria-label=\"Main\">"), "{path}: the frame");
        // which kfk serves the page: once at the foot of the navigation and once at the foot of the page, of which a
        // screen shows one
        assert_eq!(page.matches(release).count(), 2, "{path}: the release, {release}");
        assert!(page.contains(&format!("<span>Collapse side bar</span></button>{release}</div></header>")) && page.contains(&format!("{release}</footer>")), "{path}: where the release stands");
        let drawer = page.split_once("<dialog ").unwrap().1.split('>').next().unwrap();
        for attr in ["id=\"drawer\"", "aria-modal=\"true\"", "role=\"dialog\"", "aria-label=\"Ticket detail\""] {
            assert!(drawer.contains(attr), "{path}: the drawer lacks {attr}");
        }
        let levels: Vec<u32> = page.match_indices("<h").filter_map(|(at, _)| page[at + 2..].chars().next().and_then(|c| c.to_digit(10)).filter(|_| matches!(page[at + 3..].chars().next(), Some(' ' | '>')))).collect();
        assert_eq!(levels.iter().filter(|l| **l == 1).count(), 1, "{path}: one top heading, got {levels:?}");
        assert!(levels[0] == 1 && levels.windows(2).all(|p| p[1] <= p[0] + 1), "{path}: headings go down one level at a time, got {levels:?}");
        for (at, _) in page.match_indices("<table") {
            let tag = &page[at..at + page[at..].find('>').unwrap()];
            assert!(tag.contains("aria-label=\"") || tag.contains("aria-labelledby=\""), "{path}: a table with no name: {tag}");
            if let Some(id) = tag.split("aria-labelledby=\"").nth(1).map(|x| x.split('"').next().unwrap()) {
                assert!(page.contains(&format!(" id=\"{id}\"")), "{path}: a table named by {id}, which is not there");
            }
        }
        for (at, _) in page.match_indices("<th") {
            let tag = &page[at..at + page[at..].find('>').unwrap()];
            assert!(tag.starts_with("<thead") || tag.contains(" scope=\""), "{path}: a header cell with no scope: {tag}");
        }
        assert!(!page.contains("<img") && !page.contains("<button>"), "{path}");
        assert!(page.contains(&format!("<link rel=\"icon\" type=\"image/svg+xml\" sizes=\"any\" href=\"/assets/kfk.svg?v={}\">", env!("CARGO_PKG_VERSION"))), "{path}: the icon of the tab, at an address that carries the release");
        assert_eq!(page.matches("rel=\"icon\"").count(), 1, "{path}: one icon");
        assert_eq!(page.matches(&format!("<span class=\"brand-mark\" aria-hidden=\"true\">{}</span>", mark.trim_end())).count(), 1, "{path}: the mark beside the name");
        assert_eq!(page.matches(mark.trim_end()).count(), 1, "{path}: the drawing stands once on a page, and that is beside the name");
        assert!(!page.contains("icon-brand"), "{path}: a second drawing of the mark");
    }
    // in the drawer a ticket's title is the heading, and its blocks stand under it
    let item = get(&app, "/part/item/T-2").await.1;
    let levels: Vec<u32> = item.match_indices("<h").filter_map(|(at, _)| item[at + 2..].chars().next().and_then(|c| c.to_digit(10)).filter(|_| matches!(item[at + 3..].chars().next(), Some(' ' | '>')))).collect();
    assert!(levels[0] == 2 && levels[1..].iter().all(|l| *l == 3) && levels.len() > 2 && item.contains("<table aria-label=\"Attempts\">"), "{levels:?}");
    assert_eq!(get(&app, "/favicon.ico").await, (StatusCode::NO_CONTENT, String::new()));
}

#[tokio::test]
async fn a_tab_is_named_kfk_and_then_its_page() {
    let w = world();
    let app = App { kh: w.s.kh.clone(), probe: Arc::new(Fake::default()), local: true };
    let task = "kfk: T-2 a failed child".to_string();
    for (path, title) in [("/", "kfk: Overview"), ("/nodes", "kfk: Nodes"), ("/node/cos", "kfk: cos"), ("/terminals", "kfk: Terminals"), ("/accounts", "kfk: Accounts"), ("/analytics", "kfk: Analytics"), ("/history", "kfk: History"), ("/settings", "kfk: Settings"), ("/goals", "kfk: Goals"), ("/board", "kfk: Board"), ("/grid", "kfk: Grid"), ("/agents", "kfk: Agents"), ("/task/T-2", &*task), ("/shell/o1", "kfk: o1 terminal"), ("/nope", "kfk: Not here")] {
        let body = get(&app, path).await.1;
        assert!(body.contains(&format!("<title>{title}</title>")), "{path}: {:?}", body.split("<title>").nth(1).and_then(|x| x.split("</title>").next()));
    }
}

const HOST: (&str, &str) = ("host", "127.0.0.1:7878");

#[tokio::test]
async fn a_node_page_holds_a_live_terminal_and_the_assets_it_needs() {
    let w = world();
    let app = App { kh: w.s.kh.clone(), probe: Arc::new(Fake::default()), local: true };
    let (st, n) = get(&app, "/node/cos").await;
    assert!(st == StatusCode::OK && n.contains("data-term=\"cos\"") && n.contains("data-auto=\"1\"") && n.contains("Full screen"));
    assert!(!n.contains("pre class=\"pane\"")); // the live terminal replaces the still picture
    assert!(!get(&app, "/part/node/cos").await.1.contains("data-term")); // the refreshed part never replaces the terminal
    assert!(get(&app, "/nodes").await.1.contains("href=\"/shell/cos\""));
    let (st, alone) = get(&app, "/shell/o1").await;
    assert!(st == StatusCode::OK && alone.contains("data-term=\"o1\"") && alone.contains("term-max") && alone.contains("Back to o1"));
    assert!(get(&app, "/shell/o2").await.1.contains("data-auto=\"0\"")); // stopped: it does not try to connect
    assert_eq!(get(&app, "/shell/o9").await.0, StatusCode::NOT_FOUND);
    for (path, needle) in [("/assets/xterm.js", "Terminal"), ("/assets/xterm.css", ".xterm"), ("/assets/term.js", "data-term")] {
        let (st, body) = get(&app, path).await;
        assert!(st == StatusCode::OK && body.contains(needle), "{path}");
    }
}

#[tokio::test]
async fn a_terminal_request_is_refused_with_its_reason_unless_it_is_ours() {
    let w = world();
    let app = App { kh: w.s.kh.clone(), probe: Arc::new(Fake::default()), local: true };
    // admitted, but not a WebSocket
    let (st, why) = get_with(&app, "/ws/node/cos", &[HOST, ("origin", "http://127.0.0.1:7878")]).await;
    assert!(st == StatusCode::UPGRADE_REQUIRED && why.contains("WebSocket"));
    assert_eq!(get_with(&app, "/ws/node/cos?cols=90&rows=30", &[HOST]).await.0, StatusCode::UPGRADE_REQUIRED);
    // another site's page, a foreign host name, no host
    let (st, why) = get_with(&app, "/ws/node/cos", &[HOST, ("origin", "https://evil.example")]).await;
    assert!(st == StatusCode::FORBIDDEN && why.contains("own pages"));
    assert_eq!(get_with(&app, "/ws/node/cos", &[("host", "evil.example:7878"), ("origin", "http://evil.example:7878")]).await.0, StatusCode::FORBIDDEN);
    assert_eq!(get(&app, "/ws/node/cos").await.0, StatusCode::FORBIDDEN);
    // no such node, a stopped node
    assert_eq!(get_with(&app, "/ws/node/o9", &[HOST]).await.0, StatusCode::NOT_FOUND);
    let (st, why) = get_with(&app, "/ws/node/o2", &[HOST]).await;
    assert!(st == StatusCode::CONFLICT && why.contains("o2 is stopped"));
    // a broken home is an error, not a terminal
    let broken = App { kh: "/dev/null/nope".into(), probe: Arc::new(Fake::default()), local: true };
    assert_eq!(get_with(&broken, "/ws/node/cos", &[HOST]).await.0, StatusCode::INTERNAL_SERVER_ERROR);
}

#[tokio::test]
async fn on_a_network_address_or_switched_off_the_view_stays_read_only() {
    let w = world();
    let net = App { kh: w.s.kh.clone(), probe: Arc::new(Fake::default()), local: false };
    let (st, n) = get(&net, "/node/cos").await;
    assert!(st == StatusCode::OK && !n.contains("data-term") && n.contains("pre class=\"pane\"") && n.contains("working on T1") && n.contains("network address"));
    assert!(get(&net, "/part/node/cos").await.1.contains("network address"));
    let (st, alone) = get(&net, "/shell/cos").await;
    assert!(st == StatusCode::OK && !alone.contains("data-term") && alone.contains("network address"));
    assert_eq!(get_with(&net, "/ws/node/cos", &[HOST]).await.0, StatusCode::FORBIDDEN);
    let app = App { kh: w.s.kh.clone(), probe: Arc::new(Fake::default()), local: true };
    w.s.set_cfg("web_shell", "off").unwrap();
    let (st, why) = get_with(&app, "/ws/node/cos", &[HOST]).await;
    assert!(st == StatusCode::FORBIDDEN && why.contains("kfk config web_shell on"));
    assert!(get(&app, "/node/cos").await.1.contains("turned off"));
}

#[tokio::test]
async fn goals_board_grid_agents_and_nodes_each_have_a_page() {
    let w = world();
    let alone = task(&w.s, "a milestone with no goal", None, "o1");
    let app = App { kh: w.s.kh.clone(), probe: Arc::new(Fake::default()), local: true };

    // the goals: a tree that opens level by level. What a closed ticket holds is not sent, only a link that leads
    // to the tree with it open; dropped tickets are left out; what stands alone is listed after
    let (st, g) = get(&app, "/goals").await;
    assert_eq!(st, StatusCode::OK);
    for needle in ["<h1>Goals</h1>", "id=\"live\" data-tree-root hx-get=\"/part/goals\" hx-trigger=\"every 5s [window.kfkQuiet ? kfkQuiet() : true], kfk-changed from:body\"", "<details data-keep id=\"n-G-1\">", "<summary id=\"gs-G-1\">", "id=\"gl-G-1\"", "id=\"gt-G-1\"", "the goal", "kind-goal", "1 running",
        "<ul class=\"tree\" data-kids=\"G-1\">", "href=\"/goals?open=G-1#n-G-1\">Show what is under G-1 (6)</a>", "href=\"/goals?open=*\" data-tree=\"open\"", "href=\"/goals\" data-tree=\"close\"", "Not under a goal", "a milestone with no goal", "aria-current=\"page\""] {
        assert!(g.contains(needle), "goals lacks {needle:?}");
    }
    assert!(!g.contains("milestone in flight") && !g.contains("n-M-1") && !g.contains(" open ")); // nothing is open, so nothing beneath a goal is sent
    assert!(g.find("the goal").unwrap() < g.find("Not under a goal").unwrap());
    // how to place it under a goal is one sentence, with the command in it where each language puts it
    assert!(g.contains("To place a milestone under a goal, run <code>kfk task set M-3 parent=G-1</code>."), "{g}");
    assert!(get_with(&app, "/goals?lang=tr", &[]).await.1.contains("almak için <code>kfk task set M-3 parent=G-1</code> komutunu çalıştırın."));
    // the tickets the address names are open, and what they hold is there; a link to open one more keeps the others
    let g = get(&app, "/goals?open=G-1,M-1,nonsense%3Cb%3E").await.1;
    for needle in ["<details data-keep open id=\"n-G-1\">", "<details data-keep open id=\"n-M-1\">", "milestone in flight", "a failed child", "kind-milestone", "kind-task", "hx-get=\"/part/item/T-2\"", "id=\"gl-T-2\"", "id=\"gt-T-2\"",
        "<details data-keep id=\"n-M-3\">", "<ul class=\"tree\" data-kids=\"M-3\">", "href=\"/goals?open=G-1,M-1,M-3#n-M-3\">Show what is under M-3 (1)</a>"] {
        assert!(g.contains(needle), "the opened goals lack {needle:?}");
    }
    assert!(!g.contains("milestone dropped") && !g.contains("n-T-2\"") && !g.contains("waiting child") && !g.contains("id=\"n-nonsense")); // a task that holds nothing does not open
    // everything open but one
    let g = get(&app, "/goals?open=*&shut=M-1").await.1;
    assert!(g.contains("<details data-keep open id=\"n-M-3\">") && g.contains("waiting child") && g.contains("<details data-keep id=\"n-M-1\">") && g.contains("href=\"/goals?open=*#n-M-1\"") && !g.contains("a failed child"));
    // the part of the page that refreshes itself is told what is open the same way
    let (st, part) = get(&app, "/part/goals?open=G-1").await;
    assert!(st == StatusCode::OK && !part.contains("<html") && part.contains("n-G-1") && part.contains("milestone in flight") && !part.contains("a failed child"));
    // what one ticket holds, for the page script to put under it when it is opened
    let (st, kids) = get(&app, "/part/kids/G-1?open=M-1").await;
    assert!(st == StatusCode::OK && kids.starts_with("<li>") && !kids.contains("the goal") && kids.contains("<details data-keep open id=\"n-M-1\">") && kids.contains("a failed child") && kids.contains("data-kids=\"M-3\"") && !kids.contains("milestone dropped"));
    assert_eq!(get(&app, "/part/kids/T-2").await, (StatusCode::OK, String::new())); // it holds nothing
    let (st, gone) = get(&app, "/part/kids/T-99").await;
    assert!(st == StatusCode::NOT_FOUND && gone.contains("no ticket T-99") && !gone.contains("<html"));
    w.s.set_status(alone, "cancelled", None).unwrap();
    assert!(!get(&app, "/part/goals").await.1.contains("Not under a goal"));

    // the board: seven lanes left to right, and a choice of how many levels are on it (goals and milestones at first)
    let (st, b) = get(&app, "/board").await;
    assert_eq!(st, StatusCode::OK);
    let at = |needle: &str| b.find(needle).unwrap_or_else(|| panic!("board lacks {needle:?}"));
    let lanes = ["aria-label=\"Planned\"", "aria-label=\"Queued\"", "aria-label=\"In flight\"", "aria-label=\"Paused\"", "aria-label=\"Stuck\"", "aria-label=\"Needs you\"", "aria-label=\"Done\""];
    assert!(lanes.windows(2).all(|p| at(p[0]) < at(p[1])));
    assert!(b.contains("href=\"/board?levels=2\" aria-current=\"true\"") && b.contains("hx-get=\"/part/board?levels=2\"") && b.contains("+ Sub tasks"));
    assert!(b.contains("the goal") && b.contains("milestone in flight") && !b.contains("a running child") && !b.contains("milestone dropped"));
    assert!(b.contains("id=\"bl-M-1\"") && b.contains("id=\"bt-M-1\"")); // links are named, so focus survives a refresh
    assert!(b.contains("it broke") && b.contains("in <a class=\"id\" href=\"/task/G-1\""));
    assert!(b.contains("<li class=\"card lane-stuck\" data-watch=\"M-4\" data-lane=\"stuck\"") && b.contains("<span class=\"muted\">o1</span>"));
    let stuck = &b[b.find("data-watch=\"M-4\"").unwrap()..];
    assert!(!stuck[..stuck.find("</li>").unwrap()].contains("–")); // a card with no owner shows no dash for one
    let one = get(&app, "/board?levels=1").await.1;
    assert!(one.contains("the goal") && !one.contains("milestone in flight") && one.contains("href=\"/board?levels=1\" aria-current=\"true\""));
    let all = get(&app, "/part/board?levels=4").await.1;
    assert!(!all.contains("<html") && all.contains("a running child") && all.contains("asking child"));
    assert!(get(&app, "/board?levels=junk").await.1.contains("hx-get=\"/part/board?levels=2\""));
    // a paused ticket above shows on the cards it holds
    w.s.pause(w.goal, kfk_store::How::Finish).unwrap();
    assert!(get(&app, "/part/board?levels=3").await.1.contains("held by a paused ticket above it"));
    w.s.resume(w.goal).unwrap();
    // a lane with more cards than it shows points to the grid
    for i in 0..31 {
        task(&w.s, &format!("planned {i}"), Some(w.goal), "o1");
    }
    let many = get(&app, "/part/board?levels=2").await.1;
    assert!(many.contains("href=\"/grid?lane=planned\">2 more in the grid</a>") && many.contains("planned 30") && !many.contains("planned 0<"));
    // and there the lane is whole, and nothing else is shown; the lane stays when the filter is typed in
    let rows = |page: &str| page.matches("<tr data-label=").count();
    let all = w.s.all_tasks().unwrap().len();
    let lane = get(&app, "/grid?lane=planned").await.1;
    assert!(rows(&lane) == 32 && lane.contains("Only what stands in") && lane.contains("planned 0<") && !lane.contains("milestone done"));
    for needle in [format!("<span class=\"count\" id=\"grid-count\" role=\"status\">32 of {all} tickets</span>"), format!("<span hidden data-count=\"32 of {all} tickets\"></span>"), "id=\"grid-reload\" class=\"btn\" href=\"/grid?lane=planned\" hx-get=\"/part/grid?lane=planned\">".into(), "<input type=\"hidden\" form=\"gridform\" name=\"lane\" value=\"planned\">".into(), "href=\"/grid\">Show every ticket<".into()] {
        assert!(lane.contains(&needle), "the lane in the grid lacks {needle:?}");
    }
    let empty = get(&app, "/grid?lane=paused").await.1;
    assert!(empty.contains("role=\"status\">No ticket stands in this lane.</span>") && empty.contains("data-count=\"No ticket stands in this lane.\"") && !empty.contains("<table"));

    // the grid: every ticket, dropped ones too, one row each, with every field
    task(&w.s, "a part of the failed child", Some(w.failed_kid), "o1");
    let all = w.s.all_tasks().unwrap().len();
    let (st, grid) = get(&app, "/grid").await;
    assert_eq!(st, StatusCode::OK);
    for needle in ["<h1>Grid</h1>", "<form class=\"toolbar\" id=\"gridform\" method=\"get\" action=\"/grid\" role=\"search\"", "id=\"grid-q\" type=\"search\" name=\"q\" value=\"\"", "hx-trigger=\"input changed delay:250ms, search\"", "<div id=\"grid-part\" hx-target=\"#grid-part\" hx-swap=\"innerHTML\" hx-sync=\"#grid-part:replace\">",
        "<table class=\"grid\" aria-label=\"Tickets\">", "Depends on", "Eval criteria", "milestone dropped", "<tr data-label=\"T-2\">", "the test cases", "what it is judged on", "title=\"the spec\"", "sub task", "<tr data-label=\"T-2.1\">", "0/2",
        "<th scope=\"col\"><a id=\"gh-0\" href=\"/grid?sort=0\" hx-get=\"/part/grid?sort=0\">Ticket</a>", "<th scope=\"col\" class=\"num\"><a id=\"gh-13\"", &format!("role=\"status\">{all} tickets</span>"),
        "<div class=\"grid-head\"><p class=\"hint\">Select a heading to sort", "</p><a id=\"grid-reload\" class=\"btn\""] {
        assert!(grid.contains(needle), "grid lacks {needle:?}");
    }
    assert!(rows(&grid) == all && rows(&get(&app, "/grid?lane=junk&sort=99&n=0&dir=sideways").await.1) == all); // what makes no sense is not asked
    assert!(!grid.contains("Show every ticket") && !grid.contains("grid-more") && !grid.contains("type=\"hidden\""));
    assert!(!grid.contains("hx-trigger=\"every")); // it does not refresh under the reader
    // a long text is a short tooltip in the grid; the whole of it is in the drawer
    w.s.set_field(w.kid, "spec", &"x".repeat(900)).unwrap();
    assert!(get(&app, "/grid").await.1.contains(&format!("title=\"{}…\"", "x".repeat(400))));
    // the filter: every word has to be somewhere in the row, in any field and any case; the box keeps the words
    let found = get(&app, "/grid?q=%20FLIGHT%20%20milestone%20").await.1;
    assert!(rows(&found) == 1 && found.contains("<tr data-label=\"M-1\">") && found.contains("value=\"FLIGHT milestone\"") && found.contains(&format!("role=\"status\">1 of {all} tickets</span>")));
    // an owner and a state are words of the row (M-5 stands in "Needs you" and says so nowhere else); a result is not
    assert!(get(&app, "/grid?q=o1%20needs%20asks").await.1.contains("<tr data-label=\"M-5\">") && rows(&get(&app, "/grid?q=which%20region").await.1) == 0);
    let none = get(&app, "/grid?q=no%20such%20%3Cword%3E").await.1;
    assert!(rows(&none) == 0 && none.contains("role=\"status\">No ticket has all of these words: no such &lt;word&gt;</span>") && !none.contains("<table"));
    // numbers and dates are words of the row too, written as the cells write them
    let today = kfk_util::stamp(kfk_util::now(), "%Y-%m-%d");
    assert!(rows(&get(&app, &format!("/grid?q={today}")).await.1) == all && get(&app, "/grid?q=0/2").await.1.contains("<tr data-label=\"M-1\">") && rows(&get(&app, "/grid?q=0/2%201999-01-01").await.1) == 0);
    // the order: by any column, upwards and then downwards; labels the way a person counts
    let order = |page: &str| page.match_indices("<tr data-label=\"").map(|(at, m)| page[at + m.len()..].split('"').next().unwrap().to_string()).collect::<Vec<_>>();
    let up = get(&app, "/grid?sort=0").await.1;
    let labels = order(&up);
    assert!(labels[0] == "G-1" && labels[1] == "M-1" && labels.iter().position(|l| l == "M-9") < labels.iter().position(|l| l == "M-10") && labels.windows(2).any(|p| p[0] == "T-2" && p[1] == "T-2.1"), "{labels:?}");
    assert!(up.contains("<th scope=\"col\" aria-sort=\"ascending\"><a id=\"gh-0\" href=\"/grid?sort=0&amp;dir=desc\"") && up.contains("<input type=\"hidden\" form=\"gridform\" name=\"sort\" value=\"0\">") && up.contains("href=\"/grid?sort=1\""));
    let down = get(&app, "/grid?sort=0&dir=desc&q=o1").await.1;
    assert!(order(&down).last().unwrap() == "M-1" && down.contains("aria-sort=\"descending\"><a id=\"gh-0\" href=\"/grid?q=o1&amp;sort=0\"") && down.contains("name=\"dir\" value=\"desc\"") && down.contains("href=\"/grid?q=o1&amp;sort=2\""));
    assert_eq!(order(&get(&app, "/grid?sort=16&dir=desc").await.1)[0], "G-1"); // a number column: the ticket that holds the most
    // a page of it at a time
    let few = get(&app, "/grid?n=5&sort=0").await.1;
    assert!(rows(&few) == 5 && few.contains(&format!("role=\"status\">The first 5 of {all} tickets</span>")) && few.contains(&format!("id=\"grid-more\" class=\"btn\" href=\"/grid?sort=0&amp;n=205\" hx-get=\"/part/grid?sort=0&amp;n=205\">Show {} more<", all - 5)) && !few.contains("grid-all"));
    for i in 0..210 {
        task(&w.s, &format!("one of many {i}"), Some(w.goal), "o9");
    }
    let page = get(&app, "/grid?q=o9").await.1;
    assert!(rows(&page) == 200 && page.contains(&format!("role=\"status\">The first 200 of 210 ({} tickets in all)</span>", all + 210)) && page.contains(">Show 10 more<") && !page.contains("grid-all"));
    let page = get(&app, "/grid").await.1;
    assert!(rows(&page) == 200 && page.contains(&format!(">Show {} more<", all + 10)) && !page.contains("grid-all"));
    let page = get(&app, "/grid?n=5").await.1; // more than one step is left: the next step, or all of it
    assert!(rows(&page) == 5 && page.contains("href=\"/grid?n=205\" hx-get=\"/part/grid?n=205\">Show 200 more<") && page.contains(&format!("id=\"grid-all\" class=\"btn\" href=\"/grid?n=all\" hx-get=\"/part/grid?n=all\">Show all {}<", all + 210)));
    assert!(rows(&get(&app, "/grid?n=400").await.1) == all + 210 && rows(&get(&app, "/grid?n=all").await.1) == all + 210);
    // the part that a filter, a sort or "show more" replaces, and the address the page then has
    let r = router(app.clone()).oneshot(Request::builder().uri("/part/grid?q=one%20of&sort=2&dir=desc&n=all&lane=planned").body(Body::empty()).unwrap()).await.unwrap();
    assert_eq!((r.status(), r.headers().get("x-kfk-address").unwrap().to_str().unwrap()), (StatusCode::OK, "/grid?q=one%20of&lane=planned&sort=2&dir=desc&n=all"));
    let part = String::from_utf8(r.into_body().collect().await.unwrap().to_bytes().to_vec()).unwrap();
    assert!(!part.contains("<html") && !part.contains("gridform\" class") && rows(&part) == 210 && order(&part)[0] != "M-8" && part.starts_with("<input type=\"hidden\" form=\"gridform\" name=\"lane\" value=\"planned\">"));
    // the part carries the words for how many there are; the place that says them is in the page, and stays; and
    // nothing in the answer asks htmx to keep a copy of the page
    assert!(part.contains(&format!("<span hidden data-count=\"210 of {} tickets\"></span>", all + 210)) && !part.contains("role=\"status\""));
    let r = router(app.clone()).oneshot(Request::builder().uri("/part/grid").body(Body::empty()).unwrap()).await.unwrap();
    assert!(r.headers().get("x-kfk-address").unwrap() == "/grid" && r.headers().keys().all(|k| !k.as_str().starts_with("hx-")));

    // the agents at work, and the nodes with their terminals
    let (st, a) = get(&app, "/agents").await;
    assert!(st == StatusCode::OK && a.contains("<h1>Agents</h1>") && a.contains("a running child") && a.contains("1 of 8") && a.contains("hx-get=\"/part/agents\""));
    assert!(get(&app, "/part/agents").await.1.contains("<td><a class=\"id\" href=\"/task/M-1\""));
    let n = get(&app, "/nodes").await.1;
    assert!(n.contains("hx-get=\"/part/nodes\"") && n.contains("one@x") && n.contains("All time") && n.contains("context used before compaction"));
    assert!(!get(&app, "/part/nodes").await.1.contains("<html"));
    assert!(get(&app, "/assets/app.js").await.1.contains("drawer"));
    // no other site may frame a page
    let r = router(app.clone()).oneshot(Request::builder().uri("/board").body(Body::empty()).unwrap()).await.unwrap();
    assert_eq!((r.headers()["x-frame-options"].to_str().unwrap(), r.headers()["content-security-policy"].to_str().unwrap()), ("DENY", "frame-ancestors 'none'"));
}

#[tokio::test]
async fn a_milestone_whose_tasks_are_all_done_says_that_it_waits_to_be_closed() {
    let w = world();
    let app = App { kh: w.s.kh.clone(), probe: Arc::new(Fake::default()), local: true };
    let (queued, child) = { let all = w.s.all_tasks().unwrap(); let id = |title: &str| all.iter().find(|t| t.title == title).unwrap().id; (id("milestone queued"), id("waiting child")) };
    let (says, page) = ("all the work under it is done; it waits to be closed", format!("/task/{}", w.label(queued)));
    // a task is left to do: it waits for an agent, and nothing says otherwise
    assert!(!get(&app, "/part/board?levels=2").await.1.contains(says) && !get(&app, &page).await.1.contains(says));
    w.s.set_status(child, "done", None).unwrap();
    let b = get(&app, "/part/board?levels=2").await.1;
    let card = &b[b.find(&format!("data-watch=\"{}\"", w.label(queued))).unwrap()..];
    assert!(card[..card.find("</li>").unwrap()].contains(says) && b.matches(says).count() == 1); // on its card, and on no other
    assert!(b.contains("waiting for a free agent, for a dependency, or to be closed")); // what the lane means
    assert!(get(&app, &page).await.1.contains(says) && get(&app, &format!("/part/item/{}", w.label(queued))).await.1.contains(says));
    let ja = get_with(&app, "/part/board?levels=2", &[("accept-language", "ja")]).await.1;
    assert!(ja.contains("配下の作業はすべて完了し、クローズを待っています") && !ja.contains(says));
    w.s.set_status(queued, "done", None).unwrap();
    assert!(!get(&app, "/part/board?levels=2").await.1.contains(says) && !get(&app, &page).await.1.contains(says));
}

#[tokio::test]
async fn a_click_on_a_ticket_shows_it_in_the_drawer_with_its_buttons() {
    let w = world();
    let app = App { kh: w.s.kh.clone(), probe: Arc::new(Fake::default()), local: true };
    let (st, d) = get(&app, "/part/item/t2").await;
    assert_eq!(st, StatusCode::OK);
    for needle in ["data-label=\"T-2\"", "hx-get=\"/part/item/T-2\"", "every 5s", "<button class=\"x\" id=\"d-close\" type=\"button\" data-drawer-close aria-label=\"Close\">", "kind-task", "a failed child", "href=\"/task/G-1\"", "href=\"/task/M-1\"", "the spec", "the dod", "the test cases", "what it is judged on",
        "check still failing", "check said no", "last words", &format!("/run/{}", w.run), "Open ticket history", "hx-post=\"/item/T-2/pause\"", "hx-target=\"#drawer-body\"", " Pause</button>"] {
        assert!(d.contains(needle), "drawer lacks {needle:?}");
    }
    assert!(!d.contains("<html") && !d.contains("Resume"));
    // agents at work beneath it: it says which, and offers both ways to pause
    let busy = get(&app, "/part/item/M-1").await.1;
    for needle in ["Agents at work here: 1", "T-1 run ", "hx-post=\"/item/M-1/pause-stop\"", "Pause and stop them now", "hx-post=\"/item/M-1/pause-finish\"", "Pause when they finish", "Holds", "0 of 2 done"] {
        assert!(busy.contains(needle), "{needle:?}");
    }
    assert!(!busy.contains("hx-post=\"/item/M-1/pause\""));
    // a finished ticket has no buttons, unless it was paused before it was finished: then it can still be let go
    assert!(!get(&app, "/part/item/M-6").await.1.contains("hx-post"));
    w.s.c.execute("update tasks set paused=1 where label='M-6'", []).unwrap();
    let done = get(&app, "/part/item/M-6").await.1;
    assert!(done.contains("id=\"d-resume\"") && done.contains("hx-post=\"/item/M-6/resume\"") && !done.contains("/item/M-6/pause"));
    w.s.c.execute("update tasks set paused=0 where label='M-6'", []).unwrap();
    // a goal's drawer lists its milestones
    assert!(get(&app, "/part/item/G-1").await.1.contains("milestone that asks"));
    // a ticket that is gone is said in the drawer in a few words, not as a page inside it
    let (st, gone) = get(&app, "/part/item/T-99").await;
    assert!(st == StatusCode::NOT_FOUND && gone.contains("no ticket T-99") && gone.contains("data-drawer-close") && !gone.contains("<html"));
    // the ticket's own page has the same buttons, answering into the page
    let page = get(&app, "/task/T-2").await.1;
    assert!(page.contains("hx-post=\"/item/T-2/pause?to=page\"") && page.contains("hx-target=\"#live\"") && page.contains("id=\"p-pause\"") && page.contains("hx-sync=\"#live:drop\""));
    // both refresh themselves only when the page script says it is a quiet moment
    assert!(page.contains("every 5s [window.kfkQuiet ? kfkQuiet() : true]") && d.contains("every 5s [window.kfkQuiet ? kfkQuiet() : true]"));
    // on a network address, or switched off, there are no buttons, and the reason is given
    let net = App { local: false, ..app.clone() };
    let d = get(&net, "/part/item/T-2").await.1;
    assert!(!d.contains("hx-post") && d.contains("listens on a network address"));
    w.s.set_cfg("web_actions", "off").unwrap();
    let d = get(&app, "/part/item/T-2").await.1;
    assert!(!d.contains("hx-post") && d.contains("kfk config web_actions on"));
}

#[tokio::test]
async fn a_ticket_is_paused_and_resumed_from_a_page_and_from_nowhere_else() {
    let w = world();
    let app = App { kh: w.s.kh.clone(), probe: Arc::new(Fake::default()), local: true };
    let paused = |label: &str| w.s.find(label).unwrap().paused;
    // pause: the drawer comes back with what happened and a Resume button, and the page is told to refresh
    let r = router(app.clone()).oneshot({ let mut q = Request::builder().method("POST").uri("/item/M-3/pause"); for (k, v) in OURS { q = q.header(k, v); } q.body(Body::empty()).unwrap() }).await.unwrap();
    assert_eq!((r.status(), r.headers()["hx-trigger"].to_str().unwrap(), r.headers()["x-frame-options"].to_str().unwrap()), (StatusCode::OK, "kfk-changed", "DENY"));
    let body = String::from_utf8(r.into_body().collect().await.unwrap().to_bytes().to_vec()).unwrap();
    assert!(body.contains("M-3 paused") && body.contains("hx-post=\"/item/M-3/resume\"") && body.contains("Paused") && body.contains("data-label=\"M-3\"") && paused("M-3"));
    // what it holds says what holds it
    assert!(get(&app, "/part/item/T-3").await.1.contains("Held by <a class=\"id\" href=\"/task/M-3\""));
    // resume, asked from the ticket's own page: the answer is the page's part
    let (st, body) = post(&app, "/item/M-3/resume?to=page", &OURS).await;
    assert!(st == StatusCode::OK && body.contains("M-3 resumed") && body.contains("hx-post=\"/item/M-3/pause?to=page\"") && !body.contains("data-drawer-close") && !paused("M-3"));
    // a refusal asked from the page has no drawer to close; one asked from the drawer has its ×
    let no = [("host", "127.0.0.1:7878"), ("hx-request", "true")];
    assert!(!post(&app, "/item/M-3/pause?to=page", &no).await.1.contains("data-drawer-close") && post(&app, "/item/M-3/pause", &no).await.1.contains("data-drawer-close"));
    assert!(!post(&app, "/item/M-99/pause?to=page", &OURS).await.1.contains("data-drawer-close"));
    // with an agent at work a plain pause asks; the two ways do what they say
    let (st, body) = post(&app, "/item/M-1/pause", &OURS).await;
    assert!(st == StatusCode::OK && body.contains("Choose whether") && body.contains("pause-stop") && !paused("M-1"));
    // let them finish: it says so once, and then, for as long as they are at work, which agents they are
    let body = post(&app, "/item/M-1/pause-finish", &OURS).await.1;
    let still = "These agents are still at work here. Nothing new starts until it is resumed.";
    assert!(body.contains("M-1 paused. One agent will finish its current attempt.") && body.contains(still) && body.contains("<li class=\"num\">T-1 run ") && body.contains("hx-post=\"/item/M-1/resume\""), "{body}");
    assert!(get(&app, "/part/item/M-1").await.1.contains(still) && get_with(&app, "/part/item/M-1?lang=ja", &[]).await.1.contains("以下のエージェントはまだ作業中です。"));
    assert!(post(&app, "/item/M-1/resume", &OURS).await.1.contains("M-1 resumed"));
    assert!(post(&app, "/item/M-1/pause-stop", &OURS).await.1.contains("One agent stopped"));
    assert_eq!((paused("M-1"), w.s.task(w.kid).unwrap().status.as_str()), (true, "todo"));
    assert!(post(&app, "/item/M-1/resume", &OURS).await.1.contains("M-1 resumed"));
    // a ticket or an action that does not exist
    assert_eq!((post(&app, "/item/M-99/pause", &OURS).await.0, post(&app, "/item/M-3/delete", &OURS).await.0), (StatusCode::NOT_FOUND, StatusCode::NOT_FOUND));
    // refused, with the reason, and nothing changes: another site, no origin, a hidden origin, a plain form, a name
    // that is not this machine, a server on a network address, and when switched off
    type Case<'a> = (&'a [(&'a str, &'a str)], bool, &'a str); // the headers, whether the server is local, the reason given
    let refused: [Case; 6] = [
        (&[("host", "127.0.0.1:7878"), ("origin", "https://evil.example"), ("hx-request", "true")], true, "only from kfk's own pages"),
        (&[("host", "127.0.0.1:7878"), ("hx-request", "true")], true, "only from kfk's own pages"),
        (&[("host", "127.0.0.1:7878"), ("origin", "null"), ("hx-request", "true")], true, "only from kfk's own pages"),
        (&[("host", "127.0.0.1:7878"), ("origin", "http://127.0.0.1:7878")], true, "only from kfk's own pages"),
        (&[("host", "kfk.example.com:7878"), ("origin", "http://kfk.example.com:7878"), ("hx-request", "true")], true, "this machine's own address"),
        (&OURS, false, "listens on a network address"),
    ];
    for (headers, local, why) in refused {
        let (st, body) = post(&App { local, ..app.clone() }, "/item/M-3/pause", headers).await;
        assert!(st == StatusCode::FORBIDDEN && body.contains(why) && !body.contains("<html") && !paused("M-3"), "{headers:?} {local}: {st}");
    }
    w.s.set_cfg("web_actions", "off").unwrap();
    let (st, body) = post(&app, "/item/M-3/pause", &OURS).await;
    assert!(st == StatusCode::FORBIDDEN && body.contains("turned off") && !paused("M-3"));
    // an action that runs into an error says so with the error, and says to look at the ticket: it may be done in part
    w.s.set_cfg("web_actions", "on").unwrap();
    w.s.c.execute_batch("create trigger full before update on tasks begin select raise(fail, 'the disk is full'); end").unwrap();
    let (st, body) = post(&app, "/item/M-3/pause", &OURS).await;
    assert!(st == StatusCode::INTERNAL_SERVER_ERROR && body.contains("An error stopped the action: the disk is full. Reload to see whether the ticket changed.") && body.contains("data-drawer-close"), "{body}");
    let mut ja = OURS.to_vec();
    ja.push(("x-kfk-language", "ja"));
    assert!(post(&app, "/item/M-3/pause?to=page", &ja).await.1.contains("操作中にエラーが発生しました：the disk is full。"));
    w.s.c.execute_batch("drop trigger full").unwrap();
    // reading the address of a button does nothing
    assert_eq!(get_with(&app, "/item/M-3/pause", &OURS).await.0, StatusCode::METHOD_NOT_ALLOWED);
    // a home that cannot be opened is an error, not a pause
    assert_eq!(post(&App { kh: "/dev/null/nope".into(), ..app.clone() }, "/item/M-3/pause", &OURS).await.0, StatusCode::INTERNAL_SERVER_ERROR);
}

#[tokio::test]
async fn the_language_follows_the_request_through_pages_fragments_and_actions() {
    let w = world();
    let app = App { kh: w.s.kh.clone(), probe: Arc::new(Fake::default()), local: true };
    for (language, goals, close) in [("en", "Goals", "Close"), ("ja", "目標", "閉じる"), ("tr", "Hedefler", "Kapat")] {
        let cookie = format!("kfk_lang={language}");
        let headers = [("cookie", cookie.as_str()), ("accept-language", "de")];
        for path in ["/", "/goals", "/board", "/grid", "/agents", "/nodes", "/node/cos", "/shell/o1", "/terminals", "/accounts", "/analytics", "/history", "/settings", "/session/sid-cos", "/run/1", "/task/T-2", "/missing"] {
            let (status, page) = get_with(&app, path, &headers).await;
            assert_eq!(status, if path == "/missing" { StatusCode::NOT_FOUND } else { StatusCode::OK }, "{path} {language}");
            assert!(page.contains(&format!("<html lang=\"{language}\">")) && page.contains(goals), "{path} {language}");
            assert_eq!(page.matches("<h1").count(), 1, "{path} {language}");
            assert_eq!(page.matches("<table").count(), page.matches("<caption").count(), "{path} {language}");
        }
        let part = get_with(&app, "/part/item/T-2", &[("cookie", "kfk_lang=en"), ("hx-request", "true"), ("x-kfk-language", language)]).await.1;
        assert!(part.contains("a failed child") && part.contains(&format!("aria-label=\"{close}\"")) && !part.contains("<html"));
    }
    // the language menu: the button names the language of the page; each language is named in itself, in its own
    // language, and the page's is the current one
    let ja = get(&app, "/?lang=ja").await.1;
    for needle in ["<summary aria-label=\"表示言語：日本語\">", "hreflang=\"en\" lang=\"en\">English</a>", "hreflang=\"ja\" lang=\"ja\" aria-current=\"true\">日本語</a>", "hreflang=\"tr\" lang=\"tr\">Türkçe</a>"] {
        assert!(ja.contains(needle), "the language menu lacks {needle:?}");
    }
    assert_eq!(ja.matches("aria-current=\"true\">").count(), 1);
    let req = Request::builder().uri("/grid?q=two%20words&n=10&lang=ja")
        .header("cookie", "other=1; kfk_lang=tr").header("accept-language", "en").body(Body::empty()).unwrap();
    let response = router(app.clone()).oneshot(req).await.unwrap();
    assert_eq!(response.headers()["content-language"], "ja");
    assert!(response.headers()["set-cookie"].to_str().unwrap().starts_with("kfk_lang=ja; Path=/;"));
    let html = String::from_utf8(response.into_body().collect().await.unwrap().to_bytes().to_vec()).unwrap();
    assert!(html.contains("href=\"?lang=tr&amp;n=10&amp;q=two%20words\""));
    let (ja, tr) = tokio::join!(get_with(&app, "/goals?lang=invalid", &[("accept-language", "de,ja-JP;q=0.9,tr;q=0.3")]),
                                 get_with(&app, "/goals", &[("cookie", "ignored=1; kfk_lang=tr"), ("accept-language", "ja")]));
    assert!(ja.1.contains("<h1>目標</h1>") && tr.1.contains("<h1>Hedefler</h1>"));
    let response = router(app.clone()).oneshot(Request::builder().uri("/part/goals?lang=ja").body(Body::empty()).unwrap()).await.unwrap();
    assert!(!response.headers().contains_key("set-cookie"));
    let mut headers = OURS.to_vec();
    headers.extend([("cookie", "kfk_lang=en"), ("x-kfk-language", "ja")]);
    let (_, body) = post(&app, "/item/M-3/pause", &headers).await;
    assert!(body.contains("M-3 を一時停止しました。"));
    assert!(get_with(&app, "/task/T-9999?lang=tr", &[]).await.1.contains("T-9999 kaydı bulunamadı."));
    // a label that is not written as one is answered with how a label is written
    for (language, hint) in [("en", ": a ticket is written G-1, M-2, T-3 or T-3.1"), ("ja", "チケットは G-1、M-2、T-3、T-3.1 の形式で指定します。"), ("tr", "Kayıtlar G-1, M-2, T-3 veya T-3.1 biçiminde yazılır.")] {
        let (status, body) = get(&app, &format!("/task/nine?lang={language}")).await;
        assert!(status == StatusCode::NOT_FOUND && body.contains("nine") && body.contains(hint), "{language}: {body}");
    }
    let (status, body) = get(&app, "/task/%FF?lang=ja").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(body.contains("<html lang=\"ja\">") && body.contains("アドレスが正しくありません。"));
    let (status, body) = get(&app, "/item/M-3/pause?lang=tr&to=page").await;
    assert_eq!(status, StatusCode::METHOD_NOT_ALLOWED);
    assert!(body.contains("Bu adreste bu istek yöntemi kullanılamaz.") && !body.contains("<html"));
}

#[tokio::test]
async fn a_side_bar_that_was_made_narrow_is_narrow_from_the_start_on_every_page_and_says_so_in_the_pages_language() {
    let w = world();
    let app = App { kh: w.s.kh.clone(), probe: Arc::new(Fake::default()), local: true };
    let (narrow, wide) = ([("cookie", "kfk_lang=ja; kfk_rail=narrow")], [("cookie", "kfk_lang=ja; kfk_rail=wide")]);
    for path in ["/", "/terminals", "/shell/o1", "/task/T-2", "/no-such-page"] {
        let page = get_with(&app, path, &narrow).await.1;
        assert!(page.contains("<html lang=\"ja\" class=\"rail-narrow\">") && page.contains("#icon-widen") && page.contains("<span>サイドバーを広げる</span>"), "{path}");
        // the words of the navigation stay in the page: a screen reader still reads them, and they show beside an icon
        assert!(page.contains("<span>概要</span>") && page.contains("<span>設定</span>"), "{path}");
        let page = get_with(&app, path, &wide).await.1;
        assert!(page.contains("<html lang=\"ja\">") && page.contains("#icon-narrow") && page.contains("<span>サイドバーを折りたたむ</span>"), "{path}");
    }
    // any other word in the cookie, or none, is a wide one; and a part of a page has no side bar to draw
    for cookie in ["kfk_rail=", "kfk_rail=narrower", "my_kfk_rail=narrow", "other=1"] {
        assert!(!get_with(&app, "/", &[("cookie", cookie)]).await.1.contains("rail-narrow"), "{cookie}");
    }
    assert!(!get_with(&app, "/part/overview", &narrow).await.1.contains("rail-narrow"));
}

/// What a reader sees or hears of a page: its text, and the attributes that a screen reader says or that hand
/// words to the page script. Scripts, styles and preformatted blocks (transcripts, briefs, terminal lines) are
/// data or code, and are left out.
fn said(html: &str) -> String {
    let mut html = html.to_string();
    for tag in ["script", "style", "pre"] {
        while let Some(at) = html.find(&format!("<{tag}")) {
            let end = html[at..].find(&format!("</{tag}>")).map_or(html.len(), |e| at + e + tag.len() + 3);
            html.replace_range(at..end, " ");
        }
    }
    const SPOKEN: [&str; 27] = ["aria-label", "title", "placeholder", "alt", "aria-valuetext", "data-pause", "data-play", "data-name", "data-named", "data-needs", "data-answered", "data-stuck", "data-done", "data-copied", "data-copy",
        "data-failed", "data-connected", "data-connecting", "data-disconnected", "data-refused", "data-unreachable", "data-input", "data-screen", "data-too-fast", "data-count", "data-collapse", "data-expand"];
    let mut out = String::new();
    let mut rest = html.as_str();
    while let Some((text, after)) = rest.split_once('<') {
        out.push_str(text);
        out.push('\n');
        let (tag, after) = after.split_once('>').unwrap_or((after, ""));
        for name in SPOKEN {
            if let Some((_, value)) = tag.split_once(&format!(" {name}=\"")) {
                out.push_str(value.split('"').next().unwrap_or_default());
                out.push('\n');
            }
        }
        rest = after;
    }
    out.push_str(rest);
    out.replace("&quot;", "\"").replace("&lt;", "<").replace("&gt;", ">").replace("&#39;", "'").replace("&amp;", "&")
}

/// a message without its placeholders (`{count}`): their names are not words a reader sees
fn unslotted(t: &str) -> String {
    t.split('{').enumerate().map(|(i, part)| if i == 0 { part } else { part.split_once('}').map_or(part, |p| p.1) }).collect::<Vec<_>>().join(" ")
}

/// the commands that pages and messages quote, which stay as they are typed in every language
const COMMANDS: [&str; 21] = ["kfk config web_actions on", "kfk config web_shell on", "kfk config web_settings on", "kfk task resume", "kfk task set", "parent=", "kfk logs sync", "kfk attach", "kfk auth", "kfk up", "web_addr",
    "kfk notify slack", "kfk orch start", "kfk config", "kfk fresh", "kfk down --nodes", "kfk down", "kfk tidy", "kfk status", "kfk swap", "--unset"];

/// Every page, part, answer and error in Japanese and in Turkish holds no English word of kfk's own: only the data
/// of the store (ticket titles, briefs, notes, names, models, paths), and the words that stay as they are in every
/// language on purpose (kfk, cos, diwan, token, the commands to type, the keys to press, the keys of the number
/// settings).
#[tokio::test]
async fn japanese_and_turkish_pages_have_no_english_left_in_them() {
    // The data of the store as whole phrases, read again at each page (an action writes events and notes): free
    // text, names with an @ or a /, and what an event says. A single word is data only where it is named below, so
    // that "running" or "paused" left in English is still found.
    let data = |store: &str| -> Vec<String> {
        let s = kfk_store::Store::open(store).unwrap();
        let mut data: Vec<String> = s.c.prepare("select data from events").unwrap().query_map([], |r| r.get(0)).unwrap().map(Result::unwrap).collect();
        let tables: Vec<String> = s.c.prepare("select name from sqlite_master where type='table'").unwrap().query_map([], |r| r.get(0)).unwrap().map(Result::unwrap).collect();
        for table in tables {
            let mut q = s.c.prepare(&format!("select * from \"{table}\"")).unwrap();
            let n = q.column_count();
            let mut rows = q.query([]).unwrap();
            while let Some(row) = rows.next().unwrap() {
                data.extend((0..n).filter_map(|i| row.get::<_, String>(i).ok()).filter(|v| v.contains([' ', '@', '/', '_'])));
            }
        }
        // the fixture's models, efforts, class, check and session ids; the probe's screen and the transcripts'
        // tool and system lines; what the requests below ask for
        data.extend(["sonnet", "opus", "fable", "high", "medium", "impl", "true", "sid-", "Bash", "init", "working on T1", "cos | Fable | ctx 10k", "I did <it>", "make test", "rate_limit_event",
            "nothing-is-called-this", "zzz", "nine", "nobody", "none", "the disk is full"].map(String::from));
        // kept as they are in every language: each language named in itself, kfk's name, and the commands to type
        data.extend(["English", "Türkçe", "kun fayakoon"].map(String::from));
        data.extend(COMMANDS.map(String::from));
        // The number settings by their keys, as the Settings page shows them, and where their file is. Each of
        // those keys holds an underscore, so no word of a sentence is taken for one; notify and tidy are settings
        // too, and are words.
        assert!(kfk_store::tunable::TUNABLES.iter().all(|t| t.key.contains('_')), "a number setting whose key is one word would hide that word wherever a page leaves it in English");
        data.extend(kfk_store::tunable::TUNABLES.iter().map(|t| t.key.to_string()));
        data.extend([kfk_store::kept::file_of(store), kfk_store::settings::settings_path(store)]);
        let mut data: Vec<String> = data.iter().flat_map(|v| v.lines()).filter(|l| !l.trim().is_empty()).map(str::to_string).collect();
        data.sort_by_key(|p| std::cmp::Reverse(p.len()));
        data
    };
    // Latin words: in Japanese any run of them, in Turkish a whole word that is written in them alone
    let words = |language: &str, text: &str| -> Vec<String> {
        text.split(|c: char| if language == "ja" { !c.is_ascii_alphabetic() } else { !c.is_alphabetic() }).filter(|w| w.len() > 1 && w.chars().all(|c| c.is_ascii_alphabetic())).map(str::to_string).collect()
    };
    // What a translation keeps in Latin letters is kept on purpose (kfk, cos, JSON, Ctrl, and Turkish itself); not
    // the names of its placeholders, nor the words of the commands it quotes, which are English words too.
    let catalog = kfk_web::i18n::CATALOGS.concat();
    let kept = |language: &str| -> std::collections::BTreeSet<String> {
        let column = if language == "ja" { 1 } else { 2 };
        let prose = |t: &str| COMMANDS.iter().fold(unslotted(t), |text, command| text.replace(command, " "));
        catalog.lines().filter_map(|row| row.split('\t').nth(column)).flat_map(|t| words(language, &prose(t))).collect()
    };
    // and Turkish words that the formats write: "12 bin" (thousand), "1,5 Mn" (million)
    let kept = [("ja", kept("ja")), ("tr", kept("tr").into_iter().chain(["bin", "Mn"].map(String::from)).collect())];
    let mut found = std::collections::BTreeMap::<String, std::collections::BTreeSet<String>>::new();
    let mut look = |language: &str, store: &str, what: &str, html: &str| {
        // (the templates handed to the page script keep their placeholders, which it fills)
        let mut text = unslotted(&said(html));
        for phrase in data(store) {
            text = text.replace(phrase.as_str(), " ");
        }
        let kept = &kept.iter().find(|k| k.0 == language).unwrap().1;
        for word in words(language, &text).into_iter().filter(|w| !kept.contains(w)) {
            found.entry(word).or_default().insert(format!("{language} {what}"));
        }
    };
    // each language from the same start: a fleet with an agent at work, which the actions below pause and stop
    for language in ["ja", "tr"] {
        let w = world();
        let app = App { kh: w.s.kh.clone(), probe: Arc::new(Fake::default()), local: true };
        let mut look = |what: &str, html: &str| look(language, &w.s.kh, what, html);
        let run = format!("/run/{}", w.run);
        let pages = ["/", "/goals", "/goals?open=*", "/board", "/board?levels=4", "/grid", "/grid?q=nothing-is-called-this", "/grid?lane=flight&sort=3&dir=desc", "/agents", "/nodes", "/node/cos", "/node/o2", "/shell/o1", "/shell/o2", "/terminals",
            "/accounts", "/analytics", "/analytics?days=1", "/analytics?days=30", "/analytics?days=90", "/part/analytics", "/history", "/history?days=7", "/settings", "/session/sid-cos", "/session/sid-o1", &run, &format!("{run}?all=1"), "/task/T-2", "/task/M-1", "/task/G-1", "/task/M-6", "/missing", "/task/nine", "/task/T-99", "/run/x", "/node/nobody", "/session/none", "/task/%FF",
            "/part/overview", "/part/goals", "/part/kids/G-1", "/part/kids/X-1", "/part/board", "/part/grid?q=zzz", "/part/agents", "/part/nodes", "/part/node/cos", "/part/terminals", "/part/task/T-2", "/part/item/T-2", "/part/item/M-1", "/part/item/G-1", "/part/item/T-99"];
        let cookie = format!("kfk_lang={language}");
        let with = [("cookie", cookie.as_str())];
        for path in pages {
            look(path, &get_with(&app, path, &with).await.1);
        }
        // the accounts with one on an API key, and none that is on
        w.s.c.execute("update accounts set kind='key' where slot=1", []).unwrap();
        look("/accounts, none on", &get_with(&app, "/accounts", &with).await.1);
        w.s.c.execute("update accounts set kind='sub' where slot=1", []).unwrap();
        look("GET /item/M-3/pause", &get_with(&app, "/item/M-3/pause", &with).await.1);
        let mut ours = OURS.to_vec();
        ours.push(("cookie", cookie.as_str()));
        for (path, what) in [("/item/M-3/pause", "pause"), ("/item/M-3/resume?to=page", "resume"), ("/item/M-1/pause", "pause, agents at work"), ("/item/M-1/pause-finish", "pause-finish"), ("/part/item/M-1", "paused with an agent at work")] {
            let html = if what.starts_with("paused") { get_with(&app, path, &with).await.1 } else { post(&app, path, &ours).await.1 };
            look(what, &html);
        }
        look("/task/M-1 paused", &get_with(&app, "/task/M-1", &with).await.1);
        look("resume M-1", &post(&app, "/item/M-1/resume", &ours).await.1);
        look("pause-stop", &post(&app, "/item/M-1/pause-stop", &ours).await.1);
        look("resume under a paused one", &post(&app, "/item/T-1/resume", &ours).await.1);
        post(&app, "/item/M-1/resume", &ours).await;
        look("refused: no origin", &post(&app, "/item/M-3/pause", &[("host", "127.0.0.1:7878"), ("hx-request", "true"), ("cookie", cookie.as_str())]).await.1);
        look("refused: host", &post(&app, "/item/M-3/pause", &[("host", "kfk.example.com"), ("origin", "http://kfk.example.com"), ("hx-request", "true"), ("cookie", cookie.as_str())]).await.1);
        let net = App { local: false, ..app.clone() };
        for path in ["/task/T-2", "/part/item/T-2", "/node/cos", "/shell/o1", "/terminals"] {
            look(&format!("network {path}"), &get_with(&net, path, &with).await.1);
        }
        look("network pause", &post(&net, "/item/M-3/pause", &ours).await.1);
        w.s.set_cfg("web_actions", "off").unwrap();
        w.s.set_cfg("web_shell", "off").unwrap();
        for path in ["/task/T-2", "/part/item/T-2", "/node/cos", "/shell/o1", "/terminals"] {
            look(&format!("off {path}"), &get_with(&app, path, &with).await.1);
        }
        look("off pause", &post(&app, "/item/M-3/pause", &ours).await.1);
        w.s.set_cfg("web_actions", "on").unwrap();
        w.s.set_cfg("web_shell", "on").unwrap();
        w.s.c.execute_batch("create trigger full before update on tasks begin select raise(fail, 'the disk is full'); end").unwrap();
        look("failed pause", &post(&app, "/item/M-3/pause", &ours).await.1);
        w.s.c.execute_batch("drop trigger full").unwrap();
        let empty = kfk_store::Store::temp();
        let bare = App { kh: empty.kh.clone(), probe: Arc::new(Fake { up: false, ..Default::default() }), local: true };
        for path in ["/", "/goals", "/board", "/grid", "/agents", "/nodes", "/terminals", "/accounts", "/analytics", "/history", "/settings"] {
            // (where the empty home keeps its settings is a path, as the one of the fleet above is data)
            look(&format!("empty {path}"), &get_with(&bare, path, &with).await.1.replace(&kfk_store::kept::file_of(&empty.kh), ""));
        }
        // an API key in each way that one can stand: off, on with an agent at work and a model that it is not used for, its
        // amount used, and turned off for each reason of kfk's own (Claude Code's are said as it said them)
        w.s.c.execute("update accounts set kind='key', windows='{}' where slot=1", []).unwrap();
        look("key: off", &get_with(&app, "/accounts", &with).await.1);
        w.s.pay(1, 20.0, "https://api.anthropic.com").unwrap();
        w.s.c.execute("insert into runs(task,attempt,slot,model,effort,status,started,kind) values(1,1,1,'sonnet','e','running',1,'key')", []).unwrap();
        w.s.record_windows(1, &[("blocked".to_string(), kfk_usage::Win { util: Some(100.0), status: Some("rejected".into()), reset: Some(kfk_util::now() + 600.0) })].into_iter().collect(), "sonnet").unwrap();
        let on = get_with(&app, "/accounts", &with).await.1;
        assert!(on.contains("$0") && on.contains("$10") && on.contains("sonnet"), "{language}: used, set aside, and left alone");
        look("key: on", &on);
        w.s.c.execute("update runs set status='pass', cost=21 where kind='key'", []).unwrap();
        look("key: used up", &get_with(&app, "/accounts", &with).await.1);
        for why in ["the $20 that its owner said yes to are used up", "no API key is kept for it", "agent_flags name --settings, which kfk needs to hand over the key", "Claude Code did not use it: it ran on no key, but on a token or a login", "Claude Code did not use it: it had a key from zzz"] {
            w.s.c.execute("update accounts set paid_after=null, unpaid=?1 where slot=1", [why]).unwrap();
            let page = get_with(&app, "/accounts", &with).await.1;
            assert!(!page.contains(why), "{language}: {why}");
            look("key: turned off", &page);
        }
        w.s.c.execute("delete from runs where kind='key'", []).unwrap();
        w.s.c.execute("update accounts set kind='sub', unpaid=null where slot=1", []).unwrap();
        look("broken home", &get_with(&App { kh: "/dev/null/nope".into(), ..app.clone() }, "/", &with).await.1);
        // the settings with everything the page can say: a value that is set, one of one, one that is not whole
        // and that kfk reckons with, one that is not whole and that Claude Code is given as it is written, a node
        // that goes by what it was started with, and a file that is kept elsewhere
        w.s.set_cfg("max_agents", "8").unwrap();
        w.s.set_cfg("timeout_s", "90.5").unwrap();
        w.s.set_cfg("agent_skills_list", "900.5").unwrap();
        for key in ["node_age_h", "tidy_after_days", "diwan_every", "orch_skills_list", "agent_compact"] {
            w.s.set_cfg(key, "1").unwrap();
        }
        w.s.seat_ctx("o1", 60_000, 200_000, 300_000).unwrap();
        w.s.keep_settings_at(&format!("{}/config/kfk/settings.json", w.s.kh)).unwrap();
        let page = get_with(&app, "/settings", &with).await.1;
        let fresh = page.split("<tr id=\"s-node_fresh\" ").nth(1).and_then(|r| r.split("</tr>").next()).unwrap_or_default();
        let link = format!("<code>{}</code>", kfk_store::settings::settings_path(&w.s.kh));
        assert!(fresh.matches("<li>").count() == 3 && page.contains(&link), "{language}: cos, an orchestrator and the node that is up; the file and its link: {fresh}");
        // (both sentences of a number that is not whole are on the page that is looked at)
        assert_eq!(page.matches("<span class=\"num\">90.5").count() + page.matches("<span class=\"num\">900.5").count(), 2, "{language}");
        look("/settings, set", &page);
        // The page with its fields, and every answer to a press: made, nothing to do, the default again, a value
        // that is not taken (no number; outside, where 0 is taken too and where it is not), what there is not, an
        // address and a method that the router turns away, each refusal, an error; then History, which has the
        // changes under a kind of their own. (`zzz` and `nine` are data above.)
        w.s.set_cfg("web_settings", "on").unwrap();
        look("/settings, fields", &get_with(&app, "/settings", &with).await.1);
        for (path, typed, what) in [("/setting/max_attempts/set", "value=4", "set"), ("/setting/max_attempts/set", "value=4", "set again"), ("/setting/max_attempts/unset", "", "default"), ("/setting/max_attempts/set", "value=many", "no number"),
            ("/setting/max_attempts/set", "value=99", "outside"), ("/setting/orch_skills_list/set", "value=5", "outside, or 0"), ("/setting/zzz/set", "value=1", "no such setting"), ("/setting/max_attempts/nine", "", "no such action"), ("/setting/%FF/set", "", "an address that is none")] {
            let (st, _, html) = press(&app, path, &ours, typed).await;
            assert!(st != StatusCode::FORBIDDEN && html.contains(if st.is_success() { "class=\"notice\"" } else { "class=\"notice bad\"" }), "{language} {what}: {st}");
            look(&format!("setting: {what}"), &html);
        }
        look("setting: read", &get_with(&app, "/setting/max_attempts/set", &with).await.1);
        look("setting: no origin", &press(&app, "/setting/max_attempts/set", &[("host", "127.0.0.1:7878"), ("hx-request", "true"), ("cookie", cookie.as_str())], "value=4").await.2);
        look("setting: host", &press(&app, "/setting/max_attempts/set", &[("host", "kfk.example.com"), ("origin", "http://kfk.example.com"), ("hx-request", "true"), ("cookie", cookie.as_str())], "value=4").await.2);
        look("setting: network", &press(&net, "/setting/max_attempts/set", &ours, "value=4").await.2);
        look("network /settings", &get_with(&net, "/settings", &with).await.1);
        w.s.c.execute_batch("create trigger full before insert on events begin select raise(fail, 'the disk is full'); end").unwrap();
        look("setting: failed", &press(&app, "/setting/max_attempts/set", &ours, "value=5").await.2);
        w.s.c.execute_batch("drop trigger full").unwrap();
        let history = get_with(&app, "/history", &with).await.1;
        assert!(history.contains("max_attempts 4, set in the web view (it was ") && history.contains("max_attempts at its default again ("), "{language}: both changes are in History");
        look("/history, changed", &history);
        w.s.set_cfg("web_settings", "off").unwrap();
        look("setting: off", &press(&app, "/setting/max_attempts/set", &ours, "value=4").await.2);
    }
    let left: Vec<String> = found.iter().map(|(word, places)| format!("{word}: {}", places.iter().cloned().collect::<Vec<_>>().join(" | "))).collect();
    assert!(left.is_empty(), "English words in Japanese or Turkish pages:\n{}", left.join("\n"));
}
