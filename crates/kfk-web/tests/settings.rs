//! the Settings page: every number setting with what it is at, what it does, and when a change of it applies
mod common;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use common::*;
use http_body_util::BodyExt;
use kfk_diwan::fresh_at;
use kfk_store::tunable::{default_of, LEAST, TUNABLES};
use kfk_web::i18n::number;
use kfk_web::{router, App};
use std::sync::Arc;
use tower::ServiceExt;

/// a page in a language: by the cookie that the language menu sets
async fn get_in(app: &App, path: &str, language: &str) -> (StatusCode, String) {
    let r = router(app.clone()).oneshot(Request::builder().uri(path).header("cookie", format!("kfk_lang={language}")).body(Body::empty()).unwrap()).await.unwrap();
    (r.status(), String::from_utf8(r.into_body().collect().await.unwrap().to_bytes().to_vec()).unwrap())
}

async fn get(app: &App, path: &str) -> (StatusCode, String) {
    get_in(app, path, "en").await
}

/// the row of a setting: from where it begins to where it ends
fn row<'a>(page: &'a str, key: &str) -> &'a str {
    let at = page.find(&format!("<tr id=\"s-{key}\" ")).unwrap_or_else(|| panic!("no row for {key}"));
    &page[at..at + page[at..].find("</tr>").unwrap()]
}

fn default(key: &str) -> i64 {
    default_of(TUNABLES.iter().find(|t| t.key == key).unwrap()).parse().unwrap()
}

#[tokio::test]
async fn the_page_lists_every_number_setting_once_with_what_it_is_at_and_what_it_does() {
    let w = world();
    let app = App { kh: w.s.kh.clone(), probe: Arc::new(Fake::default()), local: true };
    let (st, page) = get(&app, "/settings").await;
    assert_eq!(st, StatusCode::OK);
    // the page is in the navigation with a drawing of its own, and is the one that is marked as shown
    for needle in ["<a href=\"/settings\" aria-current=\"page\">", "<title>kfk: Settings</title>", "<symbol id=\"icon-settings\"", "<use href=\"#icon-settings\">", "<h1>Settings</h1>"] {
        assert!(page.contains(needle), "the page lacks {needle:?}");
    }
    assert!(get(&app, "/").await.1.contains("<li><a href=\"/settings\">"));
    // every number setting once, under the headings that the configuration guide lists them under and in its
    // order, each heading over a table of its own
    assert_eq!(page.matches("<tr id=\"s-").count(), TUNABLES.len());
    assert_eq!((page.matches("<h2 ").count(), page.matches("<table ").count(), page.matches("<caption ").count()), (7, 7, 7));
    let headings: Vec<&str> = page.split("<h2 id=\"").skip(1).map(|h| h.split("</h2>").next().unwrap()).collect();
    assert_eq!(headings, ["h-fleet\">Fleet shape", "h-attempts\">Attempts and time", "h-context\">Context size", "h-accounts\">Accounts and limits", "h-worktrees\">Worktrees", "h-diwan\">diwan", "h-flags\">Flags passed to Claude Code"]);
    // each setting under the heading that the guide has it under, in the guide's order
    let guide = include_str!("../../../docs/configuration.md");
    let keys: Vec<&str> = TUNABLES.iter().map(|t| t.key).collect();
    let (mut in_the_guide, mut above) = (Vec::new(), "");
    for l in guide.lines() {
        match (l.strip_prefix("### "), l.strip_prefix("| `").and_then(|l| l.split('`').next())) {
            (Some(heading), _) => above = heading,
            (_, Some(key)) if keys.contains(&key) => in_the_guide.push((above, key)),
            _ => {}
        }
    }
    let on_the_page: Vec<(&str, &str)> = page.split("<h2 id=\"").skip(1).flat_map(|section| {
        let name = section.split_once('>').unwrap().1.split("</h2>").next().unwrap();
        section.split("<tr id=\"s-").skip(1).map(move |r| (name, r.split('"').next().unwrap()))
    }).collect();
    assert_eq!(on_the_page, in_the_guide, "the page has a setting at another place than the guide");
    assert_eq!(on_the_page.len(), TUNABLES.len());
    // where kfk takes no less than a least of a setting, its row in the guide says so, and no other row does
    for l in guide.lines().filter(|l| l.starts_with("| `")) {
        let key = l[3..].split('`').next().unwrap();
        let says = [0, 1].into_iter().find(|n| l.contains(&format!("ess than {n} counts as {n}")));
        assert_eq!(says, LEAST.iter().find(|x| x.0 == key).map(|x| x.1), "{key}");
    }
    // and the guide to the web view counts the settings of the page
    assert!(include_str!("../../../docs/web.md").contains(&format!(", {} of them: ", TUNABLES.len())));
    // A narrow window shows each setting as a block under its key. The roles are written out, so that it is a
    // table there too: a key, then what it is at, then what it does.
    let n = TUNABLES.len();
    let roles = |role: &str| page.matches(&format!(" role=\"{role}\"")).count();
    assert_eq!((roles("table"), roles("rowgroup"), roles("row"), roles("columnheader"), roles("rowheader"), roles("cell")), (7, 14, 7 + n, 21, n, 2 * n));
    let head: String = ["Setting", "Value", "What it does"].iter().map(|label| format!("<th scope=\"col\" role=\"columnheader\">{label}</th>")).collect();
    assert_eq!(page.matches(&head).count(), 7);
    for t in TUNABLES {
        let r = row(&page, t.key);
        assert!(r.contains(&format!("<th scope=\"row\" role=\"rowheader\"><span class=\"id\">{}</span></th>", t.key)), "{}", t.key);
        // what it does and when a change applies, each a sentence; its value as it is written; and that nothing set it
        assert!(r.matches("<p>").count() == 2 && r.contains("<p class=\"hint\">A change applies "), "{}: {r}", t.key);
        assert!(r.contains(&format!("<span class=\"num\">{}", default_of(t))) && r.contains("<p class=\"hint\">The default.</p>") && !r.contains("Set in the file"), "{}: {r}", t.key);
    }
    // a value is said with what it counts, and a time also as a person reads it
    for (key, shown) in [("node_age_h", "<span class=\"num\">24 hours</span>"), ("tidy_after_days", "<span class=\"num\">3 days</span>"), ("orch_skills_list", "<span class=\"num\">1000 characters</span>"),
        ("agent_max_util", "<span class=\"num\">97%</span>"), ("max_attempts", "<p><span class=\"num\">3</span></p>"), ("timeout_s", "<span class=\"num\">1200 seconds</span> <span class=\"muted\">(20m 00s)</span>"),
        ("diwan_every", "<p><span class=\"num\">30 seconds</span></p>"), ("agent_compact", "<span class=\"num\">500000 tokens</span>")] {
        assert!(row(&page, key).contains(shown), "{key}: {}", row(&page, key));
    }
    // the time in words stands in the brackets of the language, which in Japanese take no space before them
    for (language, shown) in [("ja", "<span class=\"num\">1200秒</span><span class=\"muted\">（20分00秒）</span>"), ("tr", "<span class=\"num\">1200 saniye</span> <span class=\"muted\">(20 dk 00 sn)</span>")] {
        let page = get_in(&app, "/settings", language).await.1;
        assert!(row(&page, "timeout_s").contains(shown), "{language}: {}", row(&page, "timeout_s"));
    }
    // A setting that reaches what waits or is up now says so; none says that it stops an agent or a check.
    for (key, said) in [("max_agents", "also to tasks that are waiting for a place"), ("max_attempts", "one that has used up the new number is failed"), ("node_fresh", "A node that was already told to hand over still does."),
        ("node_fresh", "kfk up, and diwan after a node's Claude Code has exited, start a new session in place of one that is due; a node that is moved to another account keeps such a session until its next turn ends, where it leaves room in what its model takes there."),
        ("node_fresh", "once its context has reached this many tokens, or it was compacted in the middle of a turn: the node writes a hand-off"),
        ("node_fresh", "so is one that was compacted in the middle of a turn, whatever its size (also while this was 0); the node hands over as its turn ends."),
        ("node_fresh", "a node that starts still gives up a session that leaves no room in what its model takes."), ("max_orchestrators", "kfk starts them under the names o1 up to this number."),
        ("max_orchestrators", "kfk orch start does not count one that is up under a higher name; kfk status counts every one that is up."), ("orch_skills_list", "every skill is still named, and skills of the user and of the project may keep theirs, so the list can be longer."),
        ("node_compactions", "also to a node that is in the middle of a turn"), ("orch_idle_s", "also to an orchestrator that is idle now"), ("node_max_util", "also to nodes that are up, and wherever a node is placed: kfk up, kfk orch start, kfk swap."),
        ("agent_max_util", "also to tasks that are waiting for an account"), ("capacity_wait_s", "the time a task has waited counts"), ("worktree_wait_s", "the time a task has waited counts"), ("notice_after_s", "also to a trouble that is being counted now"),
        ("check_wait_s", "A wait that is under way keeps its length."), ("down_wait_s", "kfk down --nodes stops every node at once, whatever the number."), ("tidy_after_days", "also the one that diwan starts once a day"),
        ("max_orchestrators", "kfk status shows it at once."), ("probe_fresh_s", "at the next command that places a node"), ("diwan_every", "the wait it is in keeps its length")] {
        assert!(row(&page, key).contains(said), "{key}: {}", row(&page, key));
    }
    // a session that has reached the number is left until it has done some work: by the keeper's own two numbers
    let grown = format!("once it has grown by {} tokens since its first step on the work, or by {} since kfk first saw it where it has taken none", number(kfk_diwan::GROWN), number(kfk_diwan::PICKUP));
    assert!(row(&page, "node_fresh").contains(&grown) && !page.contains("{grown}") && !page.contains("{pickup}"), "{}", row(&page, "node_fresh"));
    // the days of a closed task are those since it was closed, and the page says nothing of what starts them again
    assert!(!row(&page, "tidy_after_days").contains("starts the days again"));
    // where the file is, and how a setting is changed: as kfk is installed this page only shows (with the switch
    // `web_settings` on it has a field for each number: tests/tune.rs)
    assert!(page.contains(&format!("Settings file: <code>{}/settings.json</code>", w.s.kh)) && !page.contains("through the link"));
    assert!(page.contains("kfk config &lt;key&gt; &lt;value&gt;") && page.contains("kfk config &lt;key&gt; --unset") && !page.contains("hx-post") && !page.contains("<input"));
    // What is no size, limit, wait or interval is not on the page: the flags that sessions are started with, tools,
    // paths, models, switches, a port. (The heading over the two rooms for a list of skills is the guide's.)
    assert!(page.contains("The extra flags that nodes and agents are started with, tools, models, paths, addresses, ports and switches are not shown here"));
    for key in ["node_flags", "agent_tools", "project_dir", "cos_model", "web_shell", "pg_port", "ladder_impl"] {
        assert!(!page.contains(key), "{key} is on the page");
    }
}

#[tokio::test]
async fn a_value_that_the_file_names_is_marked_as_set_also_at_its_default_and_one_of_one_is_said_so() {
    let w = world();
    let app = App { kh: w.s.kh.clone(), probe: Arc::new(Fake::default()), local: true };
    w.s.set_cfg("max_agents", "8").unwrap();
    w.s.set_cfg("timeout_s", "90.5").unwrap();
    for key in ["node_age_h", "tidy_after_days", "diwan_every", "orch_skills_list", "agent_compact", "max_attempts"] {
        w.s.set_cfg(key, "1").unwrap();
    }
    let page = get(&app, "/settings").await.1;
    // named at its default: set all the same, since a later default would not move it
    let r = row(&page, "max_agents");
    assert!(r.contains("<span class=\"num\">8</span>") && r.contains("Set in the file; the default is 8.") && !r.contains("The default."), "{r}");
    // a number that is not whole is shown as it is written, with what kfk goes by: its whole part
    let r = row(&page, "timeout_s");
    assert!(r.contains("<span class=\"num\">90.5 seconds</span> <span class=\"muted\">(1m 30s)</span>") && r.contains("<p class=\"hint\">kfk goes by 90.</p>") && r.contains("Set in the file; the default is 1200."), "{r}");
    assert!(!row(&page, "max_agents").contains("kfk goes by"));
    // Claude Code is given a size to compact at, and the room for a list of skills, as they are written; kfk goes
    // by the whole part where it reckons itself, and hands no room over where that is 0. Of a time limit, of the
    // pause between two runs of a check and of the wait between two rounds kfk takes no less than 1, and no less
    // than 0 of the time a check may go on saying "not yet" (`tunable::LEAST`).
    for (key, value, said) in [("cos_compact", "500000.5", "Claude Code is given the number as it is written."), ("agent_skills_list", "900.5", "Claude Code is given the number as it is written."),
        ("node_fresh", "400000.9", "kfk goes by 400000."), ("check_retry_s", "0.5", "kfk goes by 1."), ("check_wait_s", "0.5", "kfk goes by 0."), ("check_wait_s", "-1.5", "kfk goes by 0."), ("timeout_s", "-5", "kfk goes by 1.")] {
        w.s.set_cfg(key, value).unwrap();
        let page = get(&app, "/settings").await.1;
        assert!(row(&page, key).contains(&format!("<p class=\"hint\">{said}</p>")) && row(&page, key).contains(&format!("<span class=\"num\">{value} ")), "{key}: {}", row(&page, key));
        w.s.unset_cfg(key).unwrap();
    }
    // also where a whole number below its least is written for one of those; at the least itself, which kfk goes
    // by as it is, the row has no such line
    for (key, least) in LEAST {
        w.s.set_cfg(key, &(least - 1).to_string()).unwrap();
        let page = get(&app, "/settings").await.1;
        assert!(row(&page, key).contains(&format!("<span class=\"num\">{} {}</span></p><p class=\"hint\">kfk goes by {least}.</p>", least - 1, if key == "key_run_usd" { "US dollars" } else { "seconds" })), "{key}: {}", row(&page, key));
        w.s.set_cfg(key, &least.to_string()).unwrap();
        assert!(!row(&get(&app, "/settings").await.1, key).contains("kfk goes by"), "{key}");
        w.s.unset_cfg(key).unwrap();
    }
    // (the loops have left two of the keys that were set at their defaults: set as before, and the page read anew)
    w.s.set_cfg("timeout_s", "90.5").unwrap();
    w.s.set_cfg("diwan_every", "1").unwrap();
    let page = get(&app, "/settings").await.1;
    assert!(!row(&page, "capacity_wait_s").contains("kfk goes by") && row(&page, "capacity_wait_s").contains("<span class=\"num\">0 seconds</span>"));
    w.s.set_cfg("orch_skills_list", "0.5").unwrap();
    assert!(row(&get(&app, "/settings").await.1, "orch_skills_list").contains("<p class=\"hint\">kfk goes by 0.</p>"));
    w.s.set_cfg("orch_skills_list", "1").unwrap();
    for (key, shown) in [("node_age_h", "1 hour<"), ("tidy_after_days", "1 day<"), ("diwan_every", "1 second<"), ("orch_skills_list", "1 character<"), ("agent_compact", "1 token<"), ("max_attempts", "\">1<")] {
        assert!(row(&page, key).contains(shown), "{key}: {}", row(&page, key));
    }
    // what was not set is still at its default
    assert!(row(&page, "check_wait_s").contains("The default.") && page.matches("Set in the file").count() == 8);
}

#[tokio::test]
async fn the_page_says_what_the_replacement_size_comes_to_for_new_nodes_and_for_each_node_that_goes_by_another() {
    let w = world();
    let app = App { kh: w.s.kh.clone(), probe: Arc::new(Fake::default()), local: true };
    let line = |who: &str, compacts: i64, at: i64| format!("By the settings, a session of {who} that starts from now on compacts at {} tokens and is replaced at {}.", number(compacts), number(at));
    let (fresh, cos, orch) = (default("node_fresh"), default("cos_compact"), default("orch_compact"));
    // by the settings alone: one line for cos and one for an orchestrator, under the sentence of node_fresh
    let page = get(&app, "/settings").await.1;
    let r = row(&page, "node_fresh");
    assert!(r.contains(&line("cos", cos, fresh_at(fresh, cos))) && r.contains(&line("an orchestrator", orch, fresh_at(fresh, orch))), "{r}");
    assert!(r.contains(&format!("it keeps {} tokens free below that size for the hand-off", number(kfk_diwan::ROOM))) && !r.contains(" is up and compacts at "), "{r}");
    assert!(r.contains("A model that takes fewer tokens than the size set for it compacts where it ends."), "{r}");
    assert_eq!((r.matches("<li>").count(), page.matches("that starts from now on").count()), (2, 2));
    // Where no size to compact at is set for a role (0, and less than 0 is none too) there is nothing to reckon
    // with, and no line for the role, nor for its node that is up and goes by nothing else; a node whose model says
    // where it ends has its line all the same.
    for none in ["-5", "0"] {
        w.s.set_cfg("cos_compact", none).unwrap();
        let page = get(&app, "/settings").await.1;
        let r = row(&page, "node_fresh");
        assert!(!r.contains("a session of cos") && !r.contains("cos is up") && r.contains(&line("an orchestrator", orch, fresh_at(fresh, orch))) && r.matches("<li>").count() == 1, "{none}: {r}");
    }
    w.s.seat_ctx("cos", 50_000, 200_000, 0).unwrap();
    let page = get(&app, "/settings").await.1;
    let r = row(&page, "node_fresh");
    assert!(r.contains("cos is up and compacts at 200,000 tokens, by what it was started with or what its model takes: it is replaced at 120,000.") && r.matches("<li>").count() == 2, "{r}");
    w.s.unset_cfg("cos_compact").unwrap();
    // A node that is up goes on compacting where it was started to, and no model compacts later than where it
    // ends: such a node is replaced by that, and the page says so for each. One that is stopped starts anew.
    w.s.set_cfg("node_fresh", "450000").unwrap();
    w.s.set_cfg("orch_compact", "650000").unwrap();
    w.s.seat_ctx("o1", 60_000, 1_000_000, 500_000).unwrap();
    w.s.seat_ctx("cos", 50_000, 200_000, 0).unwrap();
    w.s.seat_ctx("o2", 10_000, 200_000, 300_000).unwrap();
    let page = get(&app, "/settings").await.1;
    let r = row(&page, "node_fresh");
    assert!(r.contains(&line("an orchestrator", 650_000, 450_000)) && r.contains(&line("cos", cos, fresh_at(450_000, cos))), "{r}");
    assert!(r.contains("o1 is up and compacts at 500,000 tokens, by what it was started with or what its model takes: it is replaced at 350,000."), "{r}");
    assert!(r.contains("cos is up and compacts at 200,000 tokens, by what it was started with or what its model takes: it is replaced at 120,000."), "{r}");
    assert!(!r.contains("o2 is up") && r.matches("<li>").count() == 4, "{r}");
    // a node that goes by what the settings say has no line of its own
    w.s.seat_ctx("o1", 60_000, 1_000_000, 650_000).unwrap();
    assert!(!row(&get(&app, "/settings").await.1, "node_fresh").contains("o1 is up"));
    // with the fleet down no node is up
    let down = App { probe: Arc::new(Fake { up: false, ..Default::default() }), ..app.clone() };
    assert_eq!(row(&get(&down, "/settings").await.1, "node_fresh").matches("<li>").count(), 2);
    // at 0 no session is replaced for its size, and there is nothing to work out
    w.s.set_cfg("node_fresh", "0").unwrap();
    let r = get(&app, "/settings").await.1;
    let r = row(&r, "node_fresh");
    assert!(r.contains("<span class=\"num\">0 tokens</span>") && !r.contains("<li>") && !r.contains("it keeps"), "{r}");
}

#[tokio::test]
async fn a_file_that_is_kept_elsewhere_is_named_with_the_link_that_leads_to_it() {
    let w = world();
    let app = App { kh: w.s.kh.clone(), probe: Arc::new(Fake::default()), local: true };
    w.s.set_cfg("max_agents", "5").unwrap();
    let to = format!("{}/config/kfk/settings.json", w.s.kh);
    w.s.keep_settings_at(&to).unwrap();
    let real = std::fs::canonicalize(&to).unwrap().to_string_lossy().into_owned();
    let page = get(&app, "/settings").await.1;
    assert!(page.contains(&format!("Settings file: <code>{real}</code> kfk reads it through the link <code>{}/settings.json</code>.", w.s.kh)), "{}", page.split("Settings file").nth(1).unwrap_or_default().chars().take(400).collect::<String>());
    assert!(row(&page, "max_agents").contains("Set in the file; the default is 8."));
    // a data home that cannot be opened gives the page that says so, not a table of defaults
    let (st, page) = get(&App { kh: "/dev/null/nope".into(), ..app.clone() }, "/settings").await;
    assert!(st == StatusCode::INTERNAL_SERVER_ERROR && page.contains("The page could not be built.") && !page.contains("<tr id=\"s-"));
}
