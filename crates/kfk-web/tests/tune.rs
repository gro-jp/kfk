//! changing a number setting from the Settings page: what the page offers, and what each press is answered
mod common;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use common::*;
use http_body_util::BodyExt;
use kfk_store::tunable::{default_of, Unit, TUNABLES};
use kfk_web::{router, App};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tower::ServiceExt;

async fn get(app: &App, path: &str) -> (StatusCode, String) {
    let r = router(app.clone()).oneshot(Request::builder().uri(path).body(Body::empty()).unwrap()).await.unwrap();
    (r.status(), String::from_utf8(r.into_body().collect().await.unwrap().to_bytes().to_vec()).unwrap())
}

/// the row of a setting: from where it begins to where it ends
fn row<'a>(page: &'a str, key: &str) -> &'a str {
    let at = page.find(&format!("<tr id=\"s-{key}\" ")).unwrap_or_else(|| panic!("no row for {key}"));
    &page[at..at + page[at..].find("</tr>").unwrap()]
}

/// a fleet whose owner has turned the switch on, and its web view on this machine
fn on() -> (World, App) {
    let w = world();
    w.s.set_cfg("web_settings", "on").unwrap();
    let app = App { kh: w.s.kh.clone(), probe: Arc::new(Fake::default()), local: true };
    (w, app)
}

/// what is on record and what is written: the events of the kind `config`, newest first, and the settings file
fn trace(w: &World) -> (Vec<String>, String) {
    let events = w.s.c.prepare("select data from events where kind = 'config' order by id desc").unwrap().query_map([], |r| r.get(0)).unwrap().map(Result::unwrap).collect();
    (events, std::fs::read_to_string(kfk_store::kept::file_of(&w.s.kh)).unwrap_or_default())
}

/// the way back to the page, which takes the keyboard: the field or the button that had it is gone with the tables
const BACK: &str = "<a href=\"/settings\" autofocus>Show the settings again</a>";

/// what is shown in place of the tables when a press was not judged: the reason, and the way back
fn refusal(why: &str) -> String {
    format!("<p class=\"notice bad\" role=\"alert\">{why}</p><p>{BACK}</p>")
}

#[tokio::test]
async fn the_page_offers_its_fields_only_where_a_setting_may_be_changed_from_it() {
    let w = world();
    let app = App { kh: w.s.kh.clone(), probe: Arc::new(Fake::default()), local: true };
    let net = App { local: false, ..app.clone() };
    let fields = |page: &str| page.matches("<input").count();
    // as installed the page only shows, and says once which command lets it change
    let page = get(&app, "/settings").await.1;
    assert!(fields(&page) == 0 && !page.contains("hx-post") && page.contains("<div id=\"settings\">") && !page.contains("<noscript>"));
    assert_eq!(page.matches("<p class=\"hint\">Changing settings from the web view is turned off (kfk config web_settings on).</p>").count(), 1);
    // on a network address it only shows, whatever the switch says, and the command that would not help is not named
    for switch in ["off", "on"] {
        w.s.set_cfg("web_settings", switch).unwrap();
        let page = get(&net, "/settings").await.1;
        assert!(fields(&page) == 0 && !page.contains("hx-post") && page.contains("it listens on a network address, so the page only shows.</p>") && !page.contains("kfk config web_settings on"), "{switch}");
    }
    // the switch of the ticket buttons is another one: neither brings nor takes the fields
    w.s.set_cfg("web_actions", "off").unwrap();
    assert_eq!(fields(&get(&app, "/settings").await.1), 27);
    w.s.set_cfg("web_actions", "on").unwrap();
    w.s.set_cfg("web_settings", "off").unwrap();
    assert_eq!(fields(&get(&app, "/settings").await.1), 0);
    w.s.set_cfg("web_settings", "on").unwrap();
    // a setting that the file names at its default, one that is not whole, and one below what a page sets
    w.s.set_cfg("max_agents", "8").unwrap();
    w.s.set_cfg("timeout_s", "90.5").unwrap();
    w.s.set_cfg("node_fresh", "120000").unwrap();
    let page = get(&app, "/settings").await.1;
    // a press is answered with the part again, one while an answer is on its way is not sent, and the page script
    // is handed what to say when no answer comes
    assert!(page.contains("<div id=\"settings\" hx-target=\"#settings\" hx-swap=\"innerHTML\" hx-sync=\"#settings:drop\" data-unreachable=\"The web view is not answering.\"><p class=\"hint\">The numbers kfk goes by"));
    assert!(page.contains("<p class=\"hint\">Each number can also be set here, within the limits given under its field; Default gives a setting its default again.") && !page.contains("turned off"));
    assert_eq!((page.matches("<noscript><p class=\"empty\">Setting a number here needs JavaScript.</p></noscript>").count(), page.matches("kfk config &lt;key&gt; &lt;value&gt;").count()), (1, 1));
    for t in TUNABLES.iter() {
        let (key, r, stored) = (t.key, row(&page, t.key), w.s.cfg(t.key));
        // the field holds the number in force where a page may set that number, and nothing where it may not; it
        // is named by its key and described by the line that says what it takes, and takes no more characters
        // than a number has digits (so that digits and nothing else are always short enough to be read)
        let holds = if ["timeout_s", "node_fresh"].contains(&key) { "" } else { stored.as_str() };
        let field = format!("<input id=\"v-{key}\" type=\"text\" inputmode=\"numeric\" autocomplete=\"off\" maxlength=\"20\" name=\"value\" value=\"{holds}\" aria-label=\"{key}\" aria-describedby=\"b-{key}\">");
        // Set sends the field alone, by a click (one that the system counts as a second or later click only where
        // the field holds something else than it was drawn with) and by Enter in the field (not one that ends a
        // composition, as Chrome and Firefox mark it or as Safari sends it, nor a key held down)
        let typed = format!("document.getElementById('v-{key}').value!=document.getElementById('v-{key}').defaultValue");
        let set = format!("<button class=\"btn\" id=\"set-{key}\" type=\"button\" hx-post=\"/setting/{key}/set\" hx-include=\"#v-{key}\" hx-trigger=\"click[!(detail&gt;1)||{typed}], keydown[key=='Enter'&amp;&amp;!repeat&amp;&amp;!isComposing&amp;&amp;keyCode!=229] from:#v-{key}\" aria-label=\"Set {key}\">Set</button>");
        let limits = format!("<p class=\"hint\" id=\"b-{key}\">From {} to {}{}.</p>", t.from, t.to, if t.zero { ", or 0" } else { "" });
        for needle in [&field, &set, &limits] {
            assert!(r.contains(needle.as_str()), "{key}: {needle}\n{r}");
        }
        // the value stays as text above the field, and the row keeps its two cells and its two plain paragraphs
        assert!(r.contains(&format!("<p><span class=\"num\">{stored}")) && r.find("<span class=\"num\">").unwrap() < r.find("<div class=\"tune\">").unwrap(), "{key}");
        assert_eq!((r.matches("role=\"cell\"").count(), r.matches("<p>").count(), r.matches("<input").count()), (2, 2, 1), "{key}");
        // Default is there where the file names the setting; no button has a name, which would be sent with the press
        assert_eq!(r.contains(&format!("id=\"unset-{key}\"")), w.s.is_set(key), "{key}");
        assert!(r.split("<button").skip(1).all(|b| !b.split('>').next().unwrap().contains(" name=")), "{key}");
        // nothing was pressed: no notice, and the keyboard is where the reader left it
        assert!(!r.contains("class=\"notice") && !r.contains("autofocus"), "{key}");
    }
    let named = row(&page, "max_agents");
    assert!(named.contains("<button class=\"btn\" id=\"unset-max_agents\" type=\"button\" hx-post=\"/setting/max_agents/unset\" hx-trigger=\"click[!(detail&gt;1)]\" aria-label=\"Default (8) for max_agents\">Default (8)</button>"), "{named}");
    assert_eq!((page.matches("id=\"unset-").count(), page.matches("hx-post=").count(), page.matches("hx-include=").count()), (3, 30, 27));
    // in Japanese the field is still named by its key, and the buttons begin with the word they show
    let ja = router(app.clone()).oneshot(Request::builder().uri("/settings?lang=ja").body(Body::empty()).unwrap()).await.unwrap();
    // (the page keeps the language that was asked for, as every page does: its address begins like that of a
    // press, which is no page and keeps none)
    assert!(ja.headers()["set-cookie"].to_str().unwrap().starts_with("kfk_lang=ja; Path=/;"));
    let ja = String::from_utf8(ja.into_body().collect().await.unwrap().to_bytes().to_vec()).unwrap();
    assert!(row(&ja, "max_agents").contains("aria-label=\"設定する：max_agents\">設定する</button>") && row(&ja, "max_agents").contains("aria-label=\"既定値（8）：max_agents\">既定値（8）</button>") && row(&ja, "max_agents").contains("aria-label=\"max_agents\""));
}

#[tokio::test]
async fn a_press_sets_a_number_gives_it_its_default_again_and_says_so_in_its_row() {
    let (w, app) = on();
    let start = trace(&w);
    assert!(start.0.is_empty());
    // Set: the whole part again and no page around it, with the notice in the row and nowhere else
    let (st, head, body) = press(&app, "/setting/max_agents/set", &PAGE, "value=12").await;
    assert_eq!((st, head["x-frame-options"].to_str().unwrap(), head["content-security-policy"].to_str().unwrap()), (StatusCode::OK, "DENY", "frame-ancestors 'none'"));
    assert!(body.starts_with("<p class=\"hint\">The numbers kfk goes by") && !body.contains("<html") && !body.contains("<h1") && !body.contains("id=\"settings\""), "{}", &body[..200]);
    assert_eq!((body.matches("<tr id=\"s-").count(), body.matches("class=\"notice").count()), (27, 1));
    let r = row(&body, "max_agents");
    assert!(r.contains("<p class=\"notice\">max_agents is now 12 (it was 8).</p>") && r.contains("<span class=\"num\">12</span>") && r.contains("value=\"12\"") && r.contains("id=\"unset-max_agents\"") && !r.contains("autofocus"), "{r}");
    assert_eq!((w.s.cfg("max_agents").as_str(), w.s.is_set("max_agents")), ("12", true));
    assert_eq!(trace(&w).0, ["max_agents 12, set in the web view (it was 8)"]);
    // what is in force already is neither written nor recorded, however it is typed
    let written = trace(&w);
    for typed in ["value=12", "value=0012"] {
        let (st, _, body) = press(&app, "/setting/max_agents/set", &PAGE, typed).await;
        assert!(st == StatusCode::OK && row(&body, "max_agents").contains("<p class=\"notice\">max_agents is 12 already: nothing was changed.</p>"), "{typed}");
        assert_eq!(trace(&w), written, "{typed}");
    }
    // a default that is typed into a setting the file does not name stays out of the file
    let (st, _, body) = press(&app, "/setting/max_attempts/set", &PAGE, &format!("value={}", w.s.cfg("max_attempts"))).await;
    assert!(st == StatusCode::OK && body.contains("already: nothing was changed.") && !w.s.is_set("max_attempts") && trace(&w) == written);
    // 0 where 0 has a meaning of its own
    let (st, _, body) = press(&app, "/setting/orch_skills_list/set", &PAGE, "value=0").await;
    assert!(st == StatusCode::OK && row(&body, "orch_skills_list").contains("<p class=\"notice\">orch_skills_list is now 0 (it was 1000).</p>"), "{st}");
    // History has the change, under a kind of its own and on no ticket
    let history = get(&app, "/history").await.1;
    let line = history.split("<li>").find(|l| l.contains("max_agents 12, set in the web view (it was 8)")).expect("the change is in History");
    assert!(line.contains("<span class=\"badge st-off\">config</span>") && !line.contains("href=\"/task/"), "{line}");
    // Default: the file no longer names the setting, the button is gone, and the row's field takes the keyboard
    let (st, _, body) = press(&app, "/setting/max_agents/unset", &PAGE, "").await;
    let r = row(&body, "max_agents");
    assert!(st == StatusCode::OK && r.contains("<p class=\"notice\">max_agents is at its default again, 8 (the file said 12).</p>") && r.contains("value=\"8\" aria-label=\"max_agents\" aria-describedby=\"b-max_agents\" autofocus>") && !r.contains("id=\"unset-max_agents\""), "{r}");
    assert_eq!((w.s.cfg("max_agents").as_str(), w.s.is_set("max_agents"), body.matches("autofocus").count()), ("8", false, 1));
    assert_eq!(trace(&w).0[0], "max_agents at its default again (8), in the web view (the file said 12)");
    // Default on a setting that the file does not name (a page that was drawn before): nothing to do
    let written = trace(&w);
    let (st, _, body) = press(&app, "/setting/max_agents/unset", &PAGE, "value=99").await;
    assert!(st == StatusCode::OK && row(&body, "max_agents").contains("<p class=\"notice\">max_agents is 8 already: nothing was changed.</p>") && trace(&w) == written);
    // (the button that was pressed is not in the answer, so the row's field takes the keyboard here too)
    assert!(row(&body, "max_agents").contains(" autofocus>") && body.matches("autofocus").count() == 1);
    // a setting that the file names at its default is still held by the file: Default lets it go, and that is a change
    w.s.set_cfg("max_agents", "8").unwrap();
    let (st, _, body) = press(&app, "/setting/max_agents/unset", &PAGE, "").await;
    assert!(st == StatusCode::OK && row(&body, "max_agents").contains("max_agents is at its default again, 8 (the file said 8).") && !w.s.is_set("max_agents"));
    assert_eq!(trace(&w).0.len(), written.0.len() + 1);
    // in the language of the page that asked, with the numbers as they are typed
    let mut ja = PAGE.to_vec();
    ja.push(("x-kfk-language", "ja"));
    let (_, head, body) = press(&app, "/setting/node_fresh/set", &ja, "value=400000").await;
    assert!(row(&body, "node_fresh").contains("<p class=\"notice\">node_fresh を 400000 に変更しました（変更前：450000）。</p>") && head["content-language"] == "ja", "{}", row(&body, "node_fresh"));
    assert!(get(&app, "/history?lang=ja").await.1.contains("<span class=\"badge st-off\">設定変更</span>") && get(&app, "/history?lang=tr").await.1.contains("<span class=\"badge st-off\">ayar değişikliği</span>"));
}

#[tokio::test]
async fn a_value_that_is_not_taken_is_said_in_its_row_and_changes_nothing() {
    let (w, app) = on();
    let start = trace(&w);
    let said = |body: &str, key: &str| row(body, key).split("<p class=\"notice bad\" role=\"alert\">").nth(1).and_then(|n| n.split("</p>").next()).unwrap_or_default().to_string();
    // not a whole number in digits: nothing, words, a sign, a point, an exponent, a space, digits of full width
    // (as a browser sends them), a second field, no field at all
    for typed in ["value=", "value=many", "value=-5", "value=1.5", "value=1e3", "value=+12", "value=12+", "value=%EF%BC%91%EF%BC%92", "value=12&value=13", "value=12&x=1", "12", "", "other=12"] {
        let (st, head, body) = press(&app, "/setting/max_agents/set", &PAGE, typed).await;
        assert_eq!((st, said(&body, "max_agents").as_str(), head["x-frame-options"].to_str().unwrap()), (StatusCode::UNPROCESSABLE_ENTITY, "Not taken: type a whole number in the digits 0 to 9 and nothing else, for example 8.", "DENY"), "{typed:?}");
        // the part comes back whole, with the value in force in the field, and the notice is in that row alone
        assert!(body.starts_with("<p class=\"hint\">The numbers kfk goes by") && body.matches("class=\"notice").count() == 1 && row(&body, "max_agents").contains("value=\"8\""), "{typed:?}");
    }
    // a number outside what a page sets for the setting, said with what it does set
    for (key, typed, why) in [
        ("max_agents", "0", "0 is not taken: this page sets max_agents from 1 to 64."),
        ("max_agents", "65", "65 is not taken: this page sets max_agents from 1 to 64."),
        ("node_fresh", "249999", "249999 is not taken: this page sets node_fresh from 250000 to 1000000."),
        ("probe_every_s", "0", "0 is not taken: this page sets probe_every_s from 600 to 86400."),
        ("orch_skills_list", "99", "99 is not taken: this page sets orch_skills_list from 100 to 100000, or to 0."),
        ("agent_skills_list", "100001", "100001 is not taken: this page sets agent_skills_list from 100 to 100000, or to 0."),
    ] {
        let (st, _, body) = press(&app, &format!("/setting/{key}/set"), &PAGE, &format!("value={typed}")).await;
        assert_eq!((st, said(&body, key).as_str()), (StatusCode::UNPROCESSABLE_ENTITY, why));
    }
    // more digits than a number holds are a number above every limit: 58 of them fill what is read of a body
    let (many, more) = ("9".repeat(58), "9".repeat(59));
    let (st, _, body) = press(&app, "/setting/max_agents/set", &PAGE, &format!("value={many}")).await;
    assert_eq!((st, said(&body, "max_agents")), (StatusCode::UNPROCESSABLE_ENTITY, format!("{many} is not taken: this page sets max_agents from 1 to 64.")));
    // and a body that is longer than that is not read as a number at all
    let (st, _, body) = press(&app, "/setting/max_agents/set", &PAGE, &format!("value={more}")).await;
    assert_eq!((st, said(&body, "max_agents").as_str()), (StatusCode::UNPROCESSABLE_ENTITY, "Not taken: type a whole number in the digits 0 to 9 and nothing else, for example 8."));
    // nor is a body that is no text
    let (st, _, body) = press_body(&app, "/setting/max_agents/set", &PAGE, Body::from(b"value=\xff".to_vec())).await;
    assert_eq!((st, said(&body, "max_agents").as_str()), (StatusCode::UNPROCESSABLE_ENTITY, "Not taken: type a whole number in the digits 0 to 9 and nothing else, for example 8."));
    // in Turkish, and nothing of all this was written or recorded
    let mut tr = PAGE.to_vec();
    tr.push(("x-kfk-language", "tr"));
    assert_eq!(said(&press(&app, "/setting/max_agents/set", &tr, "value=65").await.2, "max_agents"), "65 kabul edilmedi: bu sayfada max_agents için yalnızca 1 ile 64 arasında bir değer ayarlanabilir.");
    assert_eq!(trace(&w), start);
    assert!(TUNABLES.iter().all(|t| !w.s.is_set(t.key) && w.s.cfg(t.key) == default_of(t)));
}

#[tokio::test]
async fn a_press_is_judged_only_from_kfks_own_page_on_this_machine_with_the_switch_on() {
    let (w, app) = on();
    let start = trace(&w);
    // where it comes from is judged on the headers alone: an `HX-Request` that says something else than `true`,
    // another site, no origin, a hidden origin, a plain form, a name that is not this machine, a web view on a
    // network address
    type Case<'a> = (&'a [(&'a str, &'a str)], bool, &'a str); // the headers, whether the server is local, the reason given
    let own = "Settings are changed only from kfk's own pages.";
    let refused: [Case; 7] = [
        (&[("host", "127.0.0.1:7878"), ("origin", "http://127.0.0.1:7878"), ("hx-request", "false")], true, own),
        (&[("host", "127.0.0.1:7878"), ("origin", "https://evil.example"), ("hx-request", "true")], true, own),
        (&[("host", "127.0.0.1:7878"), ("hx-request", "true")], true, own),
        (&[("host", "127.0.0.1:7878"), ("origin", "null"), ("hx-request", "true")], true, own),
        (&[("host", "127.0.0.1:7878"), ("origin", "http://127.0.0.1:7878")], true, own),
        (&[("host", "kfk.example.com:7878"), ("origin", "http://kfk.example.com:7878"), ("hx-request", "true")], true, "Settings are changed only through this machine's own address (127.0.0.1 or localhost)."),
        (&PAGE, false, "Settings can be changed from a page only when the web view listens on this machine (web_addr 127.0.0.1); it listens on a network address, so the page only shows."),
    ];
    for (headers, local, why) in refused {
        for (verb, typed) in [("set", "value=12"), ("unset", "")] {
            let (st, head, body) = press(&App { local, ..app.clone() }, &format!("/setting/max_agents/{verb}"), headers, typed).await;
            assert_eq!((st, body, head["x-frame-options"].to_str().unwrap()), (StatusCode::FORBIDDEN, refusal(why), "DENY"), "{headers:?} {local} {verb}");
        }
    }
    // before a byte of the body is read: a body that says when it is asked for is not asked for where the headers
    // turn the request away, and is where the request is judged (here: a value that is not taken)
    let asked = Arc::new(AtomicBool::new(false));
    let telling = |text: &'static str| {
        let told = asked.clone();
        Body::new(http_body_util::Full::new(axum::body::Bytes::from(text)).map_frame(move |frame| {
            told.store(true, Ordering::SeqCst);
            frame
        }))
    };
    for (headers, local, why) in refused {
        let (st, _, body) = press_body(&App { local, ..app.clone() }, "/setting/max_agents/set", headers, telling("value=12")).await;
        assert_eq!((st, body, asked.load(Ordering::SeqCst)), (StatusCode::FORBIDDEN, refusal(why), false), "{headers:?} {local}");
    }
    let (st, _, _) = press_body(&app, "/setting/max_agents/set", &PAGE, telling("value=many")).await;
    assert_eq!((st, asked.load(Ordering::SeqCst)), (StatusCode::UNPROCESSABLE_ENTITY, true));
    // and a body that is longer than what is read has no answer of its own: the headers are what is answered
    let long = format!("value={}", "9".repeat(100_000));
    let (st, _, body) = press(&app, "/setting/max_agents/set", &[("host", "127.0.0.1:7878"), ("hx-request", "true")], &long).await;
    assert_eq!((st, body), (StatusCode::FORBIDDEN, refusal(own)));
    // a plain request that names a language is answered in it, and sets no cookie as a page would
    let (st, head, body) = press(&app, "/setting/max_agents/set?lang=tr", &[("host", "127.0.0.1:7878")], "value=12").await;
    assert!(st == StatusCode::FORBIDDEN && body.contains("Ayarlar yalnızca kfk sayfalarından değiştirilebilir.") && body.contains(">Ayarları yeniden göster</a>") && head.get("set-cookie").is_none(), "{body}");
    // the switch, with the store open: off as it is installed, whatever the switch of the ticket buttons says
    let off = "Changing settings from the web view is turned off (kfk config web_settings on).";
    w.s.unset_cfg("web_settings").unwrap();
    for actions in ["on", "off"] {
        w.s.set_cfg("web_actions", actions).unwrap();
        for (path, typed) in [("/setting/max_agents/set", "value=12"), ("/setting/max_agents/unset", ""), ("/setting/no_such/set", "value=1"), ("/setting/max_agents/double", ""), ("/setting/max_agents/set", long.as_str())] {
            let (st, _, body) = press(&app, path, &PAGE, typed).await;
            assert_eq!((st, body), (StatusCode::FORBIDDEN, refusal(off)), "{actions} {path}");
        }
    }
    // a request from elsewhere is not told how the switch stands
    assert_eq!(press(&app, "/setting/max_agents/set", &[("host", "127.0.0.1:7878"), ("hx-request", "true")], "value=12").await.2, refusal(own));
    w.s.unset_cfg("web_actions").unwrap();
    // nothing of all this was recorded, and the file names no setting (not the switch either, which was taken out)
    assert_eq!(trace(&w), (start.0, "{}\n".to_string()));
    // turned on, with the ticket buttons turned off: the press is judged
    w.s.set_cfg("web_settings", "on").unwrap();
    w.s.set_cfg("web_actions", "off").unwrap();
    assert_eq!(press(&app, "/setting/max_agents/set", &PAGE, "value=12").await.0, StatusCode::OK);
    assert_eq!(w.s.cfg("max_agents"), "12");
}

#[tokio::test]
async fn a_press_for_what_there_is_not_or_one_that_fails_says_so_and_shows_the_way_back() {
    let (w, app) = on();
    let start = trace(&w);
    // only the number settings of the page, under both words: not the switches, not a number that is none of them
    for key in ["web_settings", "web_actions", "web_shell", "pg_port", "node_flags", "no_such"] {
        for (verb, typed) in [("set", "value=1"), ("unset", "")] {
            let (st, head, body) = press(&app, &format!("/setting/{key}/{verb}"), &PAGE, typed).await;
            assert_eq!((st, body, head["x-frame-options"].to_str().unwrap()), (StatusCode::NOT_FOUND, refusal(&format!("The Settings page has no setting &quot;{key}&quot;.")), "DENY"), "{key} {verb}");
        }
    }
    // and only Set and Default
    for verb in ["double", "SET", "set%20", "delete"] {
        let (st, _, body) = press(&app, &format!("/setting/max_agents/{verb}"), &PAGE, "value=12").await;
        assert!(st == StatusCode::NOT_FOUND && body.starts_with("<p class=\"notice bad\" role=\"alert\">no such action &quot;") && body.ends_with(&format!("<p>{BACK}</p>")), "{verb}: {body}");
    }
    assert_eq!((trace(&w), w.s.cfg("web_settings").as_str(), w.s.cfg("max_agents").as_str()), (start.clone(), "on", "8"));
    // an address that the router itself turns away is said in the page's place too, with no drawer to close
    let (st, head, body) = press(&app, "/setting/%FF/set", &PAGE, "value=12").await;
    assert_eq!((st, body, head["x-frame-options"].to_str().unwrap()), (StatusCode::BAD_REQUEST, refusal("This address is invalid."), "DENY"));
    let read = router(app.clone()).oneshot(Request::builder().uri("/setting/max_agents/set").body(Body::empty()).unwrap()).await.unwrap();
    assert_eq!((read.status(), read.headers()["x-frame-options"].to_str().unwrap()), (StatusCode::METHOD_NOT_ALLOWED, "DENY"));
    assert_eq!(String::from_utf8(read.into_body().collect().await.unwrap().to_bytes().to_vec()).unwrap(), refusal("This request method is unavailable here."));
    // the page itself, whose address begins alike, is still a page, and what the router says of it is one
    assert!(get(&app, "/settings").await.1.contains("<html"));
    let (st, _, body) = press(&app, "/settings", &PAGE, "").await;
    assert!(st == StatusCode::METHOD_NOT_ALLOWED && body.contains("<html") && !body.contains(BACK), "{body}");
    // an error says itself, and says to look. (The event is written before the file: one that cannot be written
    // leaves the file as it was.)
    w.s.c.execute_batch("create trigger full before insert on events begin select raise(fail, 'the disk is full'); end").unwrap();
    let (st, head, body) = press(&app, "/setting/max_agents/set", &PAGE, "value=12").await;
    assert_eq!((st, body, head["x-frame-options"].to_str().unwrap()), (StatusCode::INTERNAL_SERVER_ERROR, refusal("An error stopped the change: the disk is full. Show the settings again to see whether it was made."), "DENY"));
    let mut ja = PAGE.to_vec();
    ja.push(("x-kfk-language", "ja"));
    assert!(press(&app, "/setting/max_agents/set", &ja, "value=12").await.2.contains("変更中にエラーが発生しました：the disk is full。"));
    w.s.c.execute_batch("drop trigger full").unwrap();
    assert_eq!((trace(&w), w.s.is_set("max_agents")), (start, false));
    // a home that cannot be opened is an error, not a change
    let (st, _, body) = press(&App { kh: "/dev/null/nope".into(), ..app.clone() }, "/setting/max_agents/set", &PAGE, "value=12").await;
    assert!(st == StatusCode::INTERNAL_SERVER_ERROR && body.starts_with("<p class=\"notice bad\" role=\"alert\">An error stopped the change: ") && body.ends_with(&format!("<p>{BACK}</p>")), "{body}");
}

/// The web guide gives the limits of the page in a table: a row for each number setting, in the page's order, that
/// says what the store takes from a page, with what the number counts.
#[test]
fn the_web_guide_lists_what_a_page_may_set_of_each_setting() {
    let guide = include_str!("../../../docs/web.md");
    let table = guide.split("| Setting | A page sets |\n| --- | --- |\n").nth(1).expect("the table of limits").split("\n\n").next().unwrap();
    let want: Vec<String> = TUNABLES.iter().map(|t| {
        let counts = match t.unit {
            Unit::Tokens => " tokens",
            Unit::Characters => " characters",
            Unit::Seconds => " seconds",
            Unit::Hours => " hours",
            Unit::Days => " days",
            Unit::Percent => "%",
            Unit::Dollars => " US dollars",
            Unit::Count => "",
        };
        format!("| `{}` | {} to {}{counts}{} |", t.key, t.from, t.to, if t.zero { ", or 0" } else { "" })
    }).collect();
    assert_eq!(table.lines().collect::<Vec<_>>(), want);
    // and the limits its words name are those of the list
    let of = |key: &str| TUNABLES.iter().find(|t| t.key == key).unwrap();
    assert_eq!((of("timeout_s").from, of("check_timeout_s").from, of("agent_max_util").from, of("node_max_util").from, of("node_fresh").from, of("cos_compact").from, of("orch_compact").from), (20 * 60, 15 * 60, 80, 80, 250000, 360000, 360000));
    let words = guide.split_whitespace().collect::<Vec<_>>().join(" ");
    for needle in ["time limit under 20 minutes, its default,", "limit under 15 minutes, its default,", "A share of an account under 80%", "A `node_fresh` under 250000", "start at 360000, where a `node_fresh` of 250000 still holds"] {
        assert!(words.contains(needle), "{needle}");
    }
    assert_eq!((default_of(of("timeout_s")), default_of(of("check_timeout_s")), kfk_diwan::fresh_at(250000, 360000)), ("1200", "900", 250000));
    // 0 is taken, beside the range, for the two that the guide names, and it says where the 0 of a third is typed
    assert_eq!(TUNABLES.iter().filter(|t| t.zero).map(|t| t.key).collect::<Vec<_>>(), ["orch_skills_list", "agent_skills_list"]);
    assert!(words.contains("A 0 that turns a rule off is taken where that does no harm by itself: for the room of the two lists of skills") && words.contains("`kfk config probe_every_s 0`"));
}

/// The store judges the switch once more as it makes the change. A press that is past the switch and then waits
/// for the store, while `kfk config web_settings off` is being made, is refused like any press with the switch
/// off, and changes nothing.
#[test]
fn a_press_that_waited_for_the_store_while_the_switch_was_turned_off_is_refused() {
    use std::time::{Duration, Instant};
    static WAITS: AtomicBool = AtomicBool::new(false);
    // (what the store that serves the press does when it finds the store taken: it says so, and asks again)
    fn waits(_: i32) -> bool {
        WAITS.store(true, Ordering::SeqCst);
        std::thread::sleep(Duration::from_millis(2));
        true
    }
    let (w, _) = on();
    // The store that serves the press is open before the other hand takes the store: opening one writes to it,
    // and would wait there, before the switch is asked. What waits below is the change itself.
    let web = kfk_store::Store::open(&w.s.kh).unwrap();
    web.c.busy_handler(Some(waits)).unwrap();
    w.s.c.execute_batch("begin immediate").unwrap();
    let press = std::thread::spawn(move || kfk_web::tune::answer(&web, &Fake::default(), "max_agents", "set", "12").map(|(code, part)| (code, part.into_string())).map_err(|e| e.to_string()));
    // the press has found the store taken, so it is past the switch, which was on
    let began = Instant::now();
    while !WAITS.load(Ordering::SeqCst) {
        assert!(began.elapsed() < Duration::from_secs(60), "the press never waited for the store");
        std::thread::sleep(Duration::from_millis(2));
    }
    let off = r#"{"web_settings": "off"}"#;
    std::fs::write(kfk_store::kept::file_of(&w.s.kh), off).unwrap();
    w.s.c.execute_batch("commit").unwrap();
    assert_eq!(press.join().unwrap(), Ok((StatusCode::FORBIDDEN, refusal("Changing settings from the web view is turned off (kfk config web_settings on)."))));
    assert_eq!(trace(&w), (vec![], off.to_string()));
}
