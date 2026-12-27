//! the page of several terminals: the nodes to pick from, and what the page script puts on the page for each
mod common;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use common::*;
use http_body_util::BodyExt;
use kfk_web::page::terms_part;
use kfk_web::shell::{TermRow, TermsView};
use kfk_web::{router, App};
use std::sync::Arc;
use tower::ServiceExt;

async fn get(app: &App, path: &str, language: &str) -> (StatusCode, String) {
    let r = router(app.clone()).oneshot(Request::builder().uri(path).header("cookie", format!("kfk_lang={language}")).body(Body::empty()).unwrap()).await.unwrap();
    (r.status(), String::from_utf8(r.into_body().collect().await.unwrap().to_bytes().to_vec()).unwrap())
}

fn app(w: &World) -> App {
    App { kh: w.s.kh.clone(), probe: Arc::new(Fake::default()), local: true }
}

/// the row of a node in the list: its box, and its tile in a template
fn row<'a>(list: &'a str, seat: &str) -> (&'a str, &'a str) {
    let from = &list[list.find(&format!("<li data-watch=\"pick-{seat}\"")).unwrap_or_else(|| panic!("no row for {seat}"))..];
    from[..from.find("</li>").unwrap()].split_once("<template ").unwrap()
}

#[tokio::test]
async fn the_page_has_a_box_for_every_node_and_a_tile_for_the_script_to_show() {
    let w = world();
    let app = app(&w);
    let (st, page) = get(&app, "/terminals", "en").await;
    assert_eq!(st, StatusCode::OK);
    // it is in the navigation with a drawing of its own, and is the page that is marked as shown
    for needle in ["<a href=\"/terminals\" aria-current=\"page\">", "<title>kfk: Terminals</title>", "<symbol id=\"icon-terminals\"", "<use href=\"#icon-terminals\">", "<h1>Terminals</h1>"] {
        assert!(page.contains(needle), "the page lacks {needle:?}");
    }
    // what the page script needs, after the scripts that it uses
    let scripts: Vec<usize> = ["/assets/app.js\" defer", "/assets/xterm.js\"", "/assets/term.js\"", "/assets/terms.js\" defer"].iter().map(|s| page.find(&format!("<script src=\"{s}>")).unwrap_or_else(|| panic!("{s}"))).collect();
    assert!(scripts.windows(2).all(|p| p[0] < p[1]), "{scripts:?}");
    for needle in ["href=\"/assets/terms.css\"", "href=\"/assets/xterm.css\"", "data-pick=\"up\"", "data-pick=\"none\"", "class=\"terms-grid\"", "Select a node to see its terminal here.",
        "<div class=\"terms\" data-full=\"Full screen\" data-exit-full=\"Exit full screen\">", "data-terms-full aria-pressed=\"false\""] {
        assert_eq!(page.matches(needle).count(), 1, "{needle}");
    }
    // the way out of a terminal is said once, over all of them
    assert_eq!(page.matches("id=\"term-keys\"").count(), 1);
    // every node, cos first; a box says whether its node can have a terminal, and nothing is ticked
    let order: Vec<&str> = page.split("<li data-watch=\"pick-").skip(1).map(|r| r.split('"').next().unwrap()).collect();
    assert_eq!(order, ["cos", "o1", "o2"]);
    assert!(!page.contains(" checked"));
    for (seat, state, up, on) in [("cos", "up", true, None), ("o1", "up", true, Some("M-1 milestone in flight · M-2 milestone planned · M-3 milestone queued · M-5 milestone that asks")), ("o2", "stopped", false, None)] {
        let (seen, tile) = row(&page, seat);
        // (what it works on is said with the box, not only shown under it)
        let (is_up, says) = (if up { " data-up=\"1\"" } else { "" }, if on.is_some() { format!(" aria-describedby=\"on-{seat}\"") } else { String::new() });
        assert!(seen.contains(&format!("<label><input id=\"pick-{seat}\" type=\"checkbox\" value=\"{seat}\"{is_up}{says} autocomplete=\"off\">")), "{seen}");
        assert_eq!(seen.contains(&format!("<span class=\"pick-on\" id=\"on-{seat}\"")), on.is_some(), "{seen}");
        assert!(seen.contains(&format!("data-value=\"{state}\"")) && seen.contains(&format!("</svg> {state}</span></label>")), "{seen}");
        assert_eq!(seen.split_once("<span class=\"pick-on\"").map(|on| on.1.split_once('>').unwrap().1.trim_end_matches("</span>")), on, "{seat}");
        assert!(tile.starts_with(&format!("data-tile=\"{seat}\">")) && tile.contains(&format!("data-term=\"{seat}\" data-auto=\"{}\"", i32::from(up))), "{tile}");
        assert_eq!((tile.contains(">Connecting…</span>"), tile.contains(">The node is not up.</span>"), tile.contains("data-term-connect hidden")), (up, !up, up), "{tile}");
    }
    // the part that refreshes itself is that list alone
    let (st, part) = get(&app, "/part/terminals", "en").await;
    assert!(st == StatusCode::OK && part.starts_with("<ul class=\"picks\">") && page.contains(&part));
    assert!(page.contains("id=\"live\" hx-get=\"/part/terminals\" hx-trigger=\"every 4s"));
}

#[test]
fn a_node_whose_claude_has_ended_can_be_shown_but_is_not_one_of_those_that_are_up() {
    let list = terms_part(&TermsView { usable: Ok(()), nodes: vec![TermRow { seat: "o1".into(), state: "dead".into(), on: String::new() }] }).into_string();
    let (seen, tile) = row(&list, "o1");
    assert!(seen.contains("</svg> dead</span>") && !seen.contains("data-up"), "{seen}");
    // (its window is still there)
    assert!(tile.contains("data-term=\"o1\" data-auto=\"1\""), "{tile}");
}

#[tokio::test]
async fn every_control_of_a_tile_says_which_node_it_is_for() {
    let w = world();
    let app = app(&w);
    for (language, says) in [
        ("en", ["Connect o1", "Type in the terminal of o1", "Full screen: o1", "Open o1 alone in a new tab", "Close o1"]),
        ("ja", ["o1 に接続", "o1 のターミナルに入力", "全画面：o1", "o1 だけを新しいタブで開く", "o1 を閉じる"]),
        ("tr", ["o1 düğümüne bağlan", "o1 terminaline yaz", "Tam ekran: o1", "o1 terminalini yeni sekmede aç", "o1 terminalini kapat"]),
    ] {
        let part = get(&app, "/part/terminals", language).await.1;
        let tile = row(&part, "o1").1;
        let bar = tile.split_once("<header ").unwrap().1.split_once("</header>").unwrap().0;
        let controls: Vec<&str> = bar.split("<button ").skip(1).flat_map(|b| b.split("<a ")).collect();
        assert_eq!(controls.len(), says.len(), "{bar}");
        for (control, says) in controls.iter().zip(says) {
            // in words for a screen reader, and in a title for whoever sees a drawing alone
            let named = control.contains(&format!("aria-label=\"{says}\"")) || control.contains(&format!("title=\"{says}\"")) && control.contains(&format!("<span class=\"sr-only\">{says}</span>"));
            assert!(named, "{language}: {says}: {control}");
        }
        assert!(controls[3].contains("href=\"/shell/o1\" target=\"_blank\""), "{}", controls[3]);
        // the tile has a name, and an id in it is found nowhere else on the page
        assert!(tile.contains("aria-labelledby=\"h-term-o1\"") && tile.contains("<h2 id=\"h-term-o1\">o1</h2>"));
        assert_eq!(part.matches("id=\"h-term-o1\"").count(), 1);
    }
}

#[tokio::test]
async fn where_terminals_are_off_the_page_says_why_and_loads_nothing_for_them() {
    let w = world();
    let on = app(&w);
    let network = App { local: false, ..on.clone() };
    w.s.set_cfg("web_shell", "off").unwrap();
    let off = (get(&on, "/terminals", "en").await.1, get(&on, "/part/terminals", "en").await.1);
    w.s.set_cfg("web_shell", "on").unwrap();
    let away = (get(&network, "/terminals", "en").await.1, get(&network, "/part/terminals", "en").await.1);
    for ((page, part), why) in [(off, "Terminals are turned off (kfk config web_shell on)."), (away, "network address")] {
        assert!(page.contains("<h1>Terminals</h1>") && page.contains(why) && !page.contains("type=\"checkbox\"") && !page.contains("/assets/term"), "{why}");
        // (a page that was open when they were turned off)
        assert!(part.contains(why) && !part.contains("type=\"checkbox\""), "{part}");
    }
}

#[tokio::test]
async fn a_fleet_with_no_nodes_says_how_to_start_one() {
    let s = kfk_store::Store::temp();
    let app = App { kh: s.kh.clone(), probe: Arc::new(Fake::default()), local: true };
    let page = get(&app, "/terminals", "en").await.1;
    assert!(page.contains("No node has been started yet. Start the fleet with kfk up.") && !page.contains("type=\"checkbox\""));
}

#[tokio::test]
async fn the_script_and_the_styles_of_the_page_are_fetched_anew_after_an_upgrade() {
    let w = world();
    for (path, kind, holds) in [("/assets/terms.js", "text/javascript; charset=utf-8", "kfkTerm"), ("/assets/terms.css", "text/css; charset=utf-8", ".terms-grid")] {
        let r = router(app(&w)).oneshot(Request::builder().uri(path).body(Body::empty()).unwrap()).await.unwrap();
        assert_eq!((r.status(), r.headers()["content-type"].to_str().unwrap(), r.headers()["cache-control"].to_str().unwrap()), (StatusCode::OK, kind, "no-cache"), "{path}");
        assert!(String::from_utf8(r.into_body().collect().await.unwrap().to_bytes().to_vec()).unwrap().contains(holds), "{path}");
    }
}
