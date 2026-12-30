//! the Analytics page: what it says of a period, and of a fleet that has none
mod common;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use common::*;
use http_body_util::BodyExt;
use kfk_store::{Store, Task};
use kfk_util::{day_starts, now};
use kfk_web::{router, App};
use std::sync::Arc;
use tower::ServiceExt;

async fn get(app: &App, path: &str) -> String {
    let r = router(app.clone()).oneshot(Request::builder().uri(path).body(Body::empty()).unwrap()).await.unwrap();
    assert_eq!(r.status(), StatusCode::OK, "{path}");
    String::from_utf8(r.into_body().collect().await.unwrap().to_bytes().to_vec()).unwrap()
}
fn app(s: &Store, probe: Fake) -> App {
    App { kh: s.kh.clone(), probe: Arc::new(probe), local: true }
}
/// an attempt of ten minutes that ended when it says
fn ran(s: &Store, task: i64, status: &str, rc: Option<i64>, model: &str, ended: f64, tokens: i64) {
    s.c.execute("insert into runs(task,attempt,slot,model,effort,status,check_rc,started,ended,in_tok) values(?1,1,1,?2,'high',?3,?4,?5,?6,?7)", (task, model, status, rc, ended - 600.0, ended, tokens)).unwrap();
}
fn alone(s: &Store, title: &str, reviews: Option<i64>) -> i64 {
    s.add_task(&Task { title: title.into(), spec: "s".into(), dod: "d".into(), chk: "true".into(), class: "impl".into(), owner: "o1".into(), reviews, ..Default::default() }).unwrap()
}
/// the note of a headline number, by its label
fn note<'a>(html: &'a str, label: &str) -> &'a str {
    let card = html.split("<div class=\"stat\" data-watch=\"").find(|c| c.starts_with(&format!("{label}\""))).unwrap_or_else(|| panic!("no number {label}"));
    card.split("<div class=\"stat-n\">").nth(1).unwrap().split("</div>").next().unwrap()
}

#[tokio::test]
async fn the_page_is_in_the_navigation_with_a_drawing_of_its_own() {
    let w = world();
    let app = app(&w.s, Fake::default());
    let page = get(&app, "/analytics").await;
    for needle in ["<a href=\"/analytics\" aria-current=\"page\">", "<title>kfk: Analytics</title>", "<symbol id=\"icon-analytics\"", "<use href=\"#icon-analytics\">", "<h1>Analytics</h1>", "<h2 id=\"h-tasks\">Tasks passed</h2>", "<h2 id=\"h-models\">Weighted tokens by model</h2>"] {
        assert_eq!(page.matches(needle).count(), 1, "{needle:?}");
    }
    // the style sheet comes before what it dresses, and the script after the one of every page
    let at = |what: &str| page.find(what).unwrap_or_else(|| panic!("{what}"));
    assert!(at("/assets/analytics.css") < at("class=\"charts\"") && at("/assets/app.js") < at("/assets/analytics.js"));
    assert!(get(&app, "/assets/analytics.js").await.contains("ch-tip") && get(&app, "/assets/analytics.css").await.contains(".ch-tip"));
    // no other page asks for them
    assert!(!get(&app, "/").await.contains("/assets/analytics."));
}

#[tokio::test]
async fn one_period_is_marked_whatever_the_address_says() {
    let w = world();
    let app = app(&w.s, Fake::default());
    let marked = |page: &str| page.split("<nav class=\"seg\"").nth(1).unwrap().split("</nav>").next().unwrap().split("<a id=\"days-").filter(|a| a.contains("aria-current=\"true\"")).map(|a| a.split('"').next().unwrap().to_string()).collect::<Vec<_>>();
    for days in ["1", "7", "30", "90"] {
        assert_eq!(marked(&get(&app, &format!("/analytics?days={days}")).await), [days]);
    }
    for junk in ["", "?days=", "?days=junk", "?days=0", "?days=-1", "?days=nan", "?days=1e9", "?days=365", "?days=7.0", "?days=99999999999999999999999"] {
        assert_eq!(marked(&get(&app, &format!("/analytics{junk}")).await), ["7"], "{junk}");
    }
}

#[tokio::test]
async fn the_part_asks_for_its_own_period_and_can_be_paused() {
    let w = world();
    let app = app(&w.s, Fake::default());
    // ("every" comes first: by that the page script knows what Pause updates has to hold)
    assert!(get(&app, "/analytics?days=30").await.contains("id=\"live\" hx-get=\"/part/analytics?days=30\" hx-trigger=\"every 60s [window.kfkQuiet ? kfkQuiet() : true]\""));
    let (part, again) = (get(&app, "/part/analytics?days=30").await, get(&app, "/part/analytics?days=30").await);
    assert!(part.contains("href=\"/history?days=30\"") && !part.contains("<html") && !part.contains("<h1"));
    // the page script leaves a part alone that is the same as before, so nothing in it may tell the time
    assert_eq!(part.split("<div class=\"charts\">").next(), again.split("<div class=\"charts\">").next());
    // what is refreshed keeps its names, by which an open table and the place of the keyboard are found again
    let ids: Vec<&str> = part.split(" id=\"").skip(1).map(|x| x.split('"').next().unwrap()).collect();
    assert_eq!(ids.len(), ids.iter().collect::<std::collections::BTreeSet<_>>().len(), "{ids:?}");
}

#[tokio::test]
async fn the_strip_says_how_the_fleet_stands_and_what_tmux_does_not_tell_is_a_question_mark() {
    let w = world();
    let up = get(&app(&w.s, Fake::default()), "/part/analytics").await;
    for needle in [">2 of 3 nodes up</a>", ">1 of 8 agents at work</a>", "href=\"/board#lane-stuck\"", "href=\"/board#lane-needs\"", ">1 of 1 accounts at a limit</a>"] {
        assert!(up.contains(needle), "the strip lacks {needle:?}");
    }
    assert!(up.contains("Not over yet: 1."));
    // an agent that has ended, whose check says "not yet", is not at work, and its tokens are still to come
    w.s.c.execute("update runs set pending_since=started where status='running'", []).unwrap();
    let waits = get(&app(&w.s, Fake::default()), "/part/analytics").await;
    assert!(waits.contains(">0 of 8 agents at work</a>") && waits.contains("Not over yet: 1."));
    // the account that is off is not counted; the other is at a limit while one of its windows is full
    w.s.c.execute("update accounts set windows='{}' where slot=1", []).unwrap();
    assert!(get(&app(&w.s, Fake { unseen: true, ..Fake::default() }), "/part/analytics").await.contains(">? of 3 nodes up</a>"));
    assert!(get(&app(&w.s, Fake::default()), "/part/analytics").await.contains(">0 of 1 accounts at a limit</a>"));
    // tickets are announced from the Overview, not from here too
    assert!(!up.contains("data-lane") && !up.contains("data-need"));
}

#[tokio::test]
async fn an_empty_home_says_so_and_draws_nothing() {
    let s = Store::temp();
    let page = get(&app(&s, Fake::default()), "/analytics").await;
    assert!(page.contains("Nothing is on record yet. Figures appear here once an agent or a node has worked.") && page.contains(">0 of 0 nodes up</a>"));
    for absent in ["class=\"charts\"", "class=\"stats\"", "accounts at a limit", "Before: "] {
        assert!(!page.contains(absent), "{absent}");
    }
    // Something on record, and nothing in the period: the charts say so, and a price needs a column that is over.
    let a = alone(&s, "a", None);
    ran(&s, a, "limit", None, "opus", now() - 40.0 * 86400.0, 5);
    let page = get(&app(&s, Fake::default()), "/analytics?days=7").await;
    assert_eq!(page.matches("None in this period.").count(), 5);
    assert_eq!(page.matches("No value yet: no task has passed in a column that is over.").count(), 1);
    assert_eq!((note(&page, "tasks passed"), note(&page, "per passed task")), ("Before: 0 · Agent runs: 0", "Before: – · – counting agents only"));
    assert!(!page.contains("idle hours") && !page.contains("Reviews took") && !page.contains("The column that is still filling has"), "what explains numbers that are not there");
}

#[tokio::test]
async fn the_limits_of_the_accounts_are_shown_as_they_were() {
    let s = Store::temp();
    for slot in [1, 2] {
        s.put_account(slot, "a@b", "").unwrap();
    }
    let a = alone(&s, "a", None);
    ran(&s, a, "pass", Some(0), "opus", now() - 2.0 * 86400.0, 5);
    let page = get(&app(&s, Fake::default()), "/analytics?days=7").await;
    assert_eq!(page.matches("Nothing is known of this period. kfk has kept these figures only since it shows them.").count(), 1);
    assert!(!page.contains("An account counts from its first reading on") && !page.contains("no new agent from"), "what explains numbers that are not there");
    let win = |util: f64| kfk_usage::Win { util: Some(util), reset: Some(now() + 86400.0), status: None };
    for (slot, util) in [(1, 90.0), (2, 30.0)] {
        s.note_limits(slot, &kfk_usage::Wins::from([("seven_day".to_string(), win(util))]), "opus", now() - 7200.0, false).unwrap();
    }
    s.set_cfg("agent_max_util", "91").unwrap();
    for days in [1, 7, 30, 90] {
        let page = get(&app(&s, Fake::default()), &format!("/analytics?days={days}")).await;
        let chart = page.split("<section class=\"chart").find(|c| c.contains("id=\"h-week\"")).unwrap();
        assert!(chart.contains("Weekly limits used") && chart.contains("<span>Fullest account <b>90%</b></span>") && chart.contains("<span>All accounts, on average <b>60%</b></span>"), "{days} days: {chart}");
        assert!(chart.contains("An account counts from its first reading on, idle hours included. kfk gives an account no new agent from 91% on."));
        // no account has named the other limit: there is no chart that would stay empty
        assert!(!page.contains("5-hour limits used") && !page.contains("Nothing is known of this period."));
    }
    s.note_limits(1, &kfk_usage::Wins::from([("five_hour".to_string(), win(40.0))]), "opus", now(), false).unwrap();
    let page = get(&app(&s, Fake::default()), "/analytics?days=7").await;
    let chart = page.split("<section class=\"chart").find(|c| c.contains("id=\"h-hours\"")).unwrap();
    assert!(chart.contains("5-hour limits used") && chart.contains("<span>Fullest account <b>40%</b></span>") && !page.contains("Nothing is known of this period."));
    // with no account of the pool on, agents go to the saved login, however full it is
    for slot in [1, 2] {
        s.set_off(slot, true).unwrap();
    }
    let page = get(&app(&s, Fake::default()), "/analytics?days=7").await;
    assert!(page.contains("An account counts from its first reading on") && !page.contains("no new agent from"));
}

#[tokio::test]
async fn the_numbers_of_a_period_stand_beside_those_of_the_one_before() {
    let s = Store::temp();
    let (a, b) = (alone(&s, "a", None), alone(&s, "b", None));
    let review = alone(&s, "read a", Some(a));
    let noon = |back: usize| day_starts(now(), 1, 20)[19 - back] + 12.0 * 3600.0;
    ran(&s, b, "pass", Some(0), "opus", noon(15), 500);
    // in the week before: one task passed at its first try
    ran(&s, a, "pass", Some(0), "opus", noon(9), 1_000);
    // in this one: a task that failed first, a review that asked for changes and then passed
    let c = alone(&s, "c", None);
    ran(&s, c, "fail", Some(1), "", noon(3), 4_000);
    ran(&s, c, "pass", Some(0), "a-model-with-a-very-long-name-20261225", noon(2), 6_000);
    ran(&s, review, "fail", Some(69), "opus", noon(2), 1_000);
    ran(&s, review, "pass", Some(0), "opus", noon(1), 1_000);
    s.session_open("sid-o1", "o1", "orch", 1, "opus", "high").unwrap();
    s.session_progress("sid-o1", "/p", 1, "", &[((noon(2) / 3600.0) as i64, [8_000, 0, 0, 0], 1)]).unwrap();
    let app = app(&s, Fake::default());
    let page = get(&app, "/analytics?days=7").await;
    assert_eq!(note(&page, "tasks passed"), "Before: 1 · Agent runs: 4 · Reviews that passed, not among these tasks: 1");
    assert_eq!(note(&page, "weighted tokens"), "Before: 1k · Agents: 12k · Nodes: 8k");
    assert_eq!(note(&page, "per passed task"), "Before: 1k · 12k counting agents only");
    assert_eq!(note(&page, "passed at the first try"), "Before: 100% · First tries judged: 1 · Passed: 0");
    assert_eq!(note(&page, "coordination share"), "Before: 0% · of all tokens went to cos and orchestrators");
    for needle in ["Reviews took 17% of what the agents used.", "Reviews that asked for changes, among those set aside: 1.", "“Before” is the same stretch of time one period earlier.", "<span>After more tries <b>1</b></span>", "<span>At the first try <b>0</b></span>"] {
        assert!(page.contains(needle), "the page lacks {needle:?}");
    }
    assert!(!page.contains("The record begins on") && !page.contains("Not over yet"));
    // by model, the most used first; a name that is not on record is said to be unknown, and a long one is whole
    let models = page.split("<table class=\"rank\"").nth(1).unwrap();
    let order: Vec<&str> = models.split("<th scope=\"row\">").skip(1).map(|r| r.split('<').next().unwrap()).collect();
    assert_eq!(order, ["opus", "a-model-with-a-very-long-name-20261225", "unknown"]);
    assert!(models.contains("style=\"width:100.00%\"") && models.contains("style=\"width:60.00%\"") && models.contains("style=\"width:40.00%\""));
    // (a share that would be written as 0% is not worth its sentence)
    s.c.execute("update runs set in_tok=20 where task=?1", [review]).unwrap();
    assert!(!get(&app, "/analytics?days=7").await.contains("Reviews took"));
    // The record does not reach back far enough for a month: its columns begin with it, and there is no "before".
    let page = get(&app, "/analytics?days=30").await;
    assert!(page.contains(&format!("The record begins on {}, so there are no columns before it.", kfk_util::stamp(noon(15) - 600.0, "%Y-%m-%d"))) && !page.contains("Before: "));
    assert_eq!(page.split("id=\"values-tasks\"").nth(1).unwrap().split("</table>").next().unwrap().matches("<tr data-at=").count(), 16);
    // by the hour there is no price: what one hour used and what passed in it have little to do with each other
    let day = get(&app, "/analytics?days=1").await;
    assert!(!day.contains("id=\"h-price\"") && page.contains("id=\"h-price\""));
}
