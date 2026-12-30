mod common;
use common::*;
use kfk_web::lane::Lane;
use kfk_web::page::parts::*;
use kfk_web::model::{history, EVENTS_PER_PAGE};
use kfk_web::page::{history_page, log_part, shell_page, term_part};
use kfk_web::shell::ShellView;
use kfk_web::source::log;

#[test]
fn small_pieces_say_what_they_mean() {
    assert_eq!((dur(59.0), dur(125.0), dur(3725.0), dur(-5.0)), ("0m 59s".to_string(), "2m 05s".to_string(), "1h 02m".to_string(), "0m 00s".to_string()));
    assert_eq!((dash(" "), dash("x")), ("–", "x"));
    for (state, class) in [("up", "st-ok"), ("running", "st-go"), ("failed", "st-bad"), ("limit", "st-warn"), ("todo", "st-wait"), ("stopped", "st-off"), ("paused", "st-off")] {
        let h = state_badge(state).into_string();
        assert!(h.contains(class) && h.contains(state), "{h}");
    }
    assert!(state_badge("paused").into_string().contains("#icon-paused")); // an attempt stopped by a pause has its own mark
    // a node or an account that wants attention has a mark of its own: Needs you is the owner's alone
    for state in ["limit", "blocked", "down", "unknown"] {
        let h = state_badge(state).into_string();
        assert!(h.contains("st-warn") && h.contains(&format!("#icon-{state}")) && !h.contains("#icon-needs"), "{h}");
    }
    assert!(meter(None, "x").into_string().contains("unknown"));
    for (pct, class, shown) in [(12.4, "m-ok", "12%"), (85.0, "m-warn", "85%"), (99.0, "m-bad", "99%"), (250.0, "m-bad", "100%")] {
        let h = meter(Some(pct), "usage").into_string();
        assert!(h.contains(class) && h.contains(shown) && h.contains("aria-label=\"usage\""), "{h}");
    }
    assert!(when(None).into_string().contains("–") && when(Some(0.0)).into_string().contains("–"));
    assert!(when(Some(kfk_util::now() - 120.0)).into_string().contains("2m ago"));
    // where the exact time matters it is written out, not left to a tooltip
    assert!(when_full(None).into_string().contains("–") && when_full(Some(0.0)).into_string().contains("–"));
    let full = when_full(Some(kfk_util::now() - 120.0)).into_string();
    assert!(full.contains("2m ago (") && full.contains(&date(kfk_util::now() - 120.0)) && !full.contains("title="), "{full}");
    assert_eq!(running(3).into_string(), "<span class=\"running\">3 running</span>");
    assert!(clock(None).into_string().contains("–") && clock(Some(86400.0 * 400.0)).into_string().contains("<time datetime=\"1971-"));
    assert!(tok(1500).into_string().contains("1,500 weighted tokens"));
    assert_eq!(block("Spec", "  ").into_string(), "");
    assert!(block("Spec", " a<b ").into_string().contains("<pre>a&lt;b</pre>"));
    assert!(!stat("l", "v", maud::html! { "v" }, "").into_string().contains("stat-n"));
    assert!(stat("l", "v", maud::html! { "v" }, "n").into_string().contains("stat-n"));
    assert!(stat("l", "1,234", maud::html! { "1,234" }, "n").into_string().contains("data-watch=\"l\" data-value=\"1,234\"")); // the number, not its note
    // The day's weighted tokens: the card says 55k and keeps the exact count in its tooltip. A turn that adds a token
    // leaves what it shows, and so what a live update compares, as it was.
    let tokens = |nodes: i64| {
        let h = kfk_web::page::numbers(&kfk_report::Column { agents: 50_000, cos: nodes, ..Default::default() }).into_string();
        let value = h.split("data-watch=\"weighted tokens\" data-value=\"").nth(1).unwrap().split('"').next().unwrap().to_string();
        (value, h.contains(&format!("{} weighted tokens", kfk_web::i18n::number(50_000 + nodes))))
    };
    assert_eq!((tokens(5_000), tokens(5_001)), (("55k".to_string(), true), ("55k".to_string(), true)));
    // of three runs that passed, one was a review and one a task that had passed before: one task passed
    let h = kfk_web::page::numbers(&kfk_report::Column { pass: 3, tasks: 1, reviews: 1, ..Default::default() }).into_string();
    assert!(h.contains("data-watch=\"tasks passed\" data-value=\"1\"") && h.contains("Agent runs: 3"), "{h}");
    // the lanes as one bar: as wide as each lane's count, the empty ones left out, hidden from screen readers
    let bar = kfk_web::page::lane_bar(&[(Lane::Planned, 2), (Lane::Done, 0), (Lane::Stuck, 1)]).into_string();
    assert!(bar.starts_with("<div class=\"lanebar\" aria-hidden=\"true\">") && bar.contains("<span class=\"lb-planned\" style=\"flex-grow:2\">") && bar.contains("lb-stuck\" style=\"flex-grow:1\"") && bar.contains("#icon-stuck") && !bar.contains("lb-done"), "{bar}");
    // a ticket link leads to the ticket's page, and with the page script opens it in the drawer instead
    assert_eq!(task_link("T-7.1").into_string(), "<a class=\"id\" href=\"/task/T-7.1\" hx-get=\"/part/item/T-7.1\" hx-target=\"#drawer-body\" hx-swap=\"innerHTML\" hx-sync=\"#drawer-body:replace\">T-7.1</a>");
    assert!(opens("M-2", maud::html! { "the title" }, "t-title", Some("gt-M-2".into())).into_string().contains("<a id=\"gt-M-2\" class=\"t-title\" href=\"/task/M-2\""));
    assert_eq!(kind_tag("sub").into_string(), "<span class=\"kind kind-sub\">sub task</span>");
    assert_eq!(progress(0, 0).into_string(), "");
    assert!(progress(1, 4).into_string().contains("scaleX(0.25)") && progress(1, 4).into_string().contains("1/4"));
    assert!(empty("nothing").into_string().contains("nothing"));
}

#[test]
fn a_long_transcript_is_paged_oldest_to_newest() {
    let s = kfk_store::Store::temp();
    let path = format!("{}/long.jsonl", s.kh);
    let text: String = (0..400).map(|i| format!("{{\"type\":\"user\",\"message\":{{\"content\":\"line {i}\"}}}}\n")).collect();
    std::fs::write(&path, text).unwrap();
    let p = Fake::default();
    let last = log_part(&log(&s, &p, &path, None, false), "/session/x").into_string();
    assert!(last.contains("Page 3 of 3") && last.contains("line 399") && !last.contains("line 299<") && last.contains("href=\"/session/x?page=2\"") && !last.contains("Newer"));
    let mid = log_part(&log(&s, &p, &path, Some(2), true), "/session/x").into_string();
    assert!(mid.contains("Page 2 of 3") && mid.contains("line 150") && mid.contains("href=\"/session/x?page=1&amp;all=1\"") && mid.contains("href=\"/session/x?page=3&amp;all=1\"") && mid.contains("Newest"));
    let first = log_part(&log(&s, &p, &path, Some(1), false), "/session/x").into_string();
    assert!(first.contains("line 0<") && !first.contains("Older"));
    // a folded entry says how long it is; an error is marked in words
    std::fs::write(&path, "{\"type\":\"user\",\"message\":{\"content\":[{\"type\":\"tool_result\",\"content\":\"a\\nb\",\"is_error\":true}]}}\n{\"type\":\"result\",\"result\":\"\"}\n").unwrap();
    let h = log_part(&log(&s, &p, &path, None, false), "/run/1").into_string();
    assert!(h.contains("<details>") && h.contains("2 lines") && h.contains("! error") && !h.contains("Page 1 of"));
    let none = log_part(&log(&s, &p, "/gone", None, false), "/run/1").into_string();
    assert!(none.contains("Nothing to show on this page."));
}

#[test]
fn the_history_pager_walks_from_newest_to_oldest_and_keeps_the_period() {
    let w = world();
    // few events: a count, no pager
    let one = history_page(&history(&w.s, 7.0, None).unwrap()).into_string();
    assert!(one.contains(" of ") && !one.contains("Event pages"));
    let extra = 3 * EVENTS_PER_PAGE - w.s.events_count().unwrap() as usize;
    for i in 0..extra { w.s.event(None, "note", &format!("n{i}")); }
    let page = |n| history_page(&history(&w.s, 7.0, n).unwrap()).into_string();
    let first = page(None);
    assert!(first.contains("Events 1 to 50 of 150.") && first.contains("Page 1 of 3"));
    assert!(first.contains("/history?days=7&amp;page=2#h-events") && first.contains("Oldest »") && !first.contains("Newest"));
    let mid = page(Some(2));
    assert!(mid.contains("Events 51 to 100 of 150.") && mid.contains("‹ Newer") && mid.contains("Older ›"));
    assert!(mid.contains("page=1#h-events") && mid.contains("page=3#h-events"));
    let last = page(Some(3));
    assert!(last.contains("Events 101 to 150 of 150.") && last.contains("« Newest") && !last.contains("Older"));
}

#[test]
fn the_terminal_component_says_what_it_is_and_how_to_use_it() {
    let t = term_part("o1", true, "up", false).into_string();
    for needle in ["data-term=\"o1\"", "data-auto=\"1\"", "role=\"status\"", "Full screen", "#icon-fullscreen", "href=\"/shell/o1\"", "mouse wheel scrolls", "/assets/xterm.js", "/assets/term.js", "needs JavaScript",
        "data-cols=\"80\"", "data-rows=\"24\"", "data-screen=\"Terminal screen of o1\""] {
        assert!(t.contains(needle), "{needle:?}");
    }
    // the way back from the terminal is always in sight, not folded away with the rest of the controls
    assert!(t.find("id=\"term-keys\"").unwrap() < t.find("<details").unwrap() && t.contains("Ctrl+Shift+Enter"));
    assert!(!t.contains("term-max"));
    let alone = term_part("cos", false, "down", true).into_string();
    assert!(alone.contains("term-max") && alone.contains("data-auto=\"0\"") && alone.contains("Back to cos") && !alone.contains("data-term-full aria-pressed"));
}

#[test]
fn the_terminal_page_is_the_terminal_or_the_reason_there_is_none() {
    let page = |state: &str, usable| shell_page(&ShellView { seat: "o1".into(), state: state.into(), usable }).into_string();
    assert!(page("up", Ok(())).contains("data-auto=\"1\"") && page("dead", Ok(())).contains("data-auto=\"1\""));
    assert!(page("stopped", Ok(())).contains("data-auto=\"0\""));
    let off = page("up", Err("Terminals are turned off."));
    assert!(off.contains("Terminals are turned off.") && !off.contains("data-term") && off.contains("href=\"/node/o1\""));
}

#[test]
fn quantities_times_and_linked_sentences_follow_the_language() {
    use kfk_web::i18n::{format::relative, Lang};
    let t = 400.0 * 86400.0;
    assert_eq!((relative(0), relative(3600), relative(86400)), ("0s ago".into(), "1h ago".into(), "1d ago".into()));
    Lang::Ja.with(|| {
        assert_eq!(qty(100_000_000), "1.0億");
        assert_eq!(qty(12_000), "1.2万");
        assert_eq!(qty(1_234), "1,234");
        assert!(date(t).contains("1971年"));
        assert_eq!(relative(120), "2分前");
        assert_eq!(dur(3725.0), "1時間02分");
    });
    Lang::Tr.with(|| {
        assert_eq!(qty(1_200_000), "1,2 Mn");
        assert_eq!(qty(9000), "9 bin");
        assert!(date(t).contains(".1971"));
        assert_eq!(dur(125.0), "2 dk 05 sn");
        assert!(with_markup("in {parent}", "{parent}", task_link("<")).into_string().contains("Üst kayıt <a"));
        assert!(meter(Some(95.0), "oran").into_string().contains("aria-valuetext=\"%95\""));
    });
}

#[test]
fn a_busy_ticket_without_a_run_says_it_is_about_to_start() {
    let w = world();
    let t = task(&w.s, "A queued worker", Some(w.flight), "o1");
    w.s.c.execute("UPDATE tasks SET status = 'running' WHERE id = ?1", [t]).unwrap();
    let label = w.s.task(t).unwrap().label;
    let view = kfk_web::i18n::Lang::Ja.with(|| kfk_web::model::task_view(&w.s, &label, true)).unwrap();
    assert_eq!((view.busy.len(), view.waiting.clone()), (0, vec![format!("{label} 開始準備中")]));
    // unpaused, it is counted with the agents at work, and both ways to pause are offered
    let shown = kfk_web::i18n::Lang::Ja.with(|| kfk_web::page::actions(&view, false).into_string());
    assert!(shown.contains("作業中のエージェント：1") && shown.contains(&format!("<li class=\"num\">{label} 開始準備中</li>")) && shown.contains("pause-stop"), "{shown}");
}

/// A task a runner has claimed, with no attempt under way, while a paused ticket holds it: its runner begins nothing
/// until that ticket is resumed. It is not listed with the agents still at work, and its line says what it waits for.
#[test]
fn a_claimed_task_under_a_paused_ticket_waits_and_says_for_what() {
    use kfk_web::i18n::Lang;
    use kfk_web::page::actions;
    let w = world();
    let t = task(&w.s, "A queued worker", Some(w.flight), "o1");
    w.s.c.execute("UPDATE tasks SET status = 'running' WHERE id = ?1", [t]).unwrap();
    let (label, above) = (w.s.task(t).unwrap().label, w.s.task(w.flight).unwrap().label);
    let still = "These agents are still at work here. Nothing new starts until it is resumed.";
    // the ticket above it is paused, and an agent is still at work on its other task: the agent is listed under the
    // hint, the waiting task after it in its own words
    w.s.c.execute("UPDATE tasks SET paused = 1 WHERE id = ?1", [w.flight]).unwrap();
    let view = kfk_web::model::task_view(&w.s, &above, true).unwrap();
    assert_eq!((view.busy.len(), view.waiting.clone()), (1, vec![format!("{label} waits until {above} is resumed")]));
    let shown = actions(&view, false).into_string();
    let (hint, agent, waits) = (shown.find(still).unwrap(), shown.find(" run ").unwrap(), shown.find(&format!("{label} waits until {above} is resumed")).unwrap());
    assert!(hint < agent && agent < waits && shown.contains("d-resume"), "{shown}");
    // its own drawer: held by the ticket above, so it waits for that one, and the page says what holds it
    let own = Lang::Tr.with(|| kfk_web::model::task_view(&w.s, &label, true)).unwrap();
    assert_eq!(own.waiting, [format!("{label}, {above} devam ettirilene kadar bekliyor")]);
    let shown = Lang::Tr.with(|| actions(&own, false).into_string());
    assert!(!shown.contains("başlamak üzere") && shown.contains("duraklatıldığı için bekliyor"), "{shown}");
    // with nothing at work but the waiting task, the paused ticket says no agent is at work
    w.s.c.execute("UPDATE runs SET status = 'pass' WHERE status = 'running'", []).unwrap();
    let view = Lang::Ja.with(|| kfk_web::model::task_view(&w.s, &above, true)).unwrap();
    let shown = Lang::Ja.with(|| actions(&view, false).into_string());
    assert!(!shown.contains("以下のエージェントはまだ作業中です") && shown.contains(&format!("<li class=\"num\">{label} は {above} の再開待ち</li>")), "{shown}");
    // paused itself: it waits until it is resumed
    w.s.c.execute("UPDATE tasks SET paused = 1 WHERE id = ?1", [t]).unwrap();
    assert_eq!(kfk_web::model::task_view(&w.s, &label, true).unwrap().waiting, [format!("{label} waits until it is resumed")]);
}
