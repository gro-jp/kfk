mod common;
use common::*;
use kfk_web::lane::Lane;
use kfk_web::model::*;
use kfk_web::source::{lines, log};

#[test]
fn the_overview_sorts_work_into_lanes_and_lists_what_needs_the_owner() {
    let w = world();
    let o = overview(&w.s, &Fake::default()).unwrap();
    assert!(o.fleet_up == Some(true) && o.diwan);
    assert_eq!(o.nodes.iter().map(|n| (n.seat.seat.as_str(), n.state.as_str())).collect::<Vec<_>>(), [("cos", "up"), ("o1", "up"), ("o2", "stopped")]);
    let cos = &o.nodes[0];
    // (its context is measured against where its session compacts: the setting, 650000, with nothing known of its model)
    assert_eq!((cos.account.as_str(), cos.util, cos.window), ("1 · one@x", Some(100.0), 650_000));
    let o1 = &o.nodes[1];
    assert_eq!((o1.running, o1.todo, o1.blocked), (1, 5, 1));
    assert_eq!(o.agents.len(), 1);
    assert_eq!((o.agents[0].title.as_str(), o.agents[0].label.as_str(), o.agents[0].under.as_deref()), ("a running child", "T-1", Some("M-1")));
    // an attempt whose check only waits for something outside has no agent at work
    w.s.run_pending(w.s.running().unwrap()[0].id).unwrap();
    assert!(overview(&w.s, &Fake::default()).unwrap().agents.is_empty());
    // how many goals and milestones stand in each lane, in the order of the board; the dropped one is in none
    assert_eq!(o.lanes, [(Lane::Planned, 1), (Lane::Queued, 1), (Lane::InFlight, 1), (Lane::Paused, 0), (Lane::Stuck, 1), (Lane::NeedsYou, 2), (Lane::Done, 1)]);
    assert_eq!(o.needs.iter().map(|n| (n.who.clone(), n.href.clone())).collect::<Vec<_>>(), [("cos".to_string(), "/node/cos".to_string()), ("M-5".to_string(), "/task/M-5".to_string())]);
    // a second question, asked later, is listed first; and a task that stands alone counts with the milestones
    let lone = w.s.add_task(&kfk_store::Task { title: "a task on its own".into(), class: "impl".into(), ..Default::default() }).unwrap();
    w.s.set_status(lone, "blocked", Some("needs owner: may it run?")).unwrap();
    let later = overview(&w.s, &Fake::default()).unwrap();
    assert_eq!(later.needs.iter().map(|n| n.who.as_str()).collect::<Vec<_>>(), ["cos", "T-5", "M-5"]);
    assert_eq!(later.lanes.iter().find(|l| l.0 == Lane::NeedsYou).unwrap().1, 3);
    w.s.set_status(lone, "cancelled", None).unwrap();
    // a goal that asks the owner itself is listed too, as the lane counts it
    let goal = w.s.add_task(&kfk_store::Task { title: "a goal that asks".into(), kind: "goal".into(), class: "impl".into(), ..Default::default() }).unwrap();
    w.s.set_status(goal, "blocked", Some("needs owner: may the disk be chowned?")).unwrap();
    let asked = overview(&w.s, &Fake::default()).unwrap();
    let g = asked.needs.iter().find(|n| n.href.starts_with("/task/G-")).expect("the goal is listed");
    assert_eq!(g.what, "needs owner: may the disk be chowned?");
    assert_eq!(asked.needs.len(), 3, "cos, the goal and M-5: the goal under which M-5 asks is not listed again");
    w.s.set_status(goal, "cancelled", None).unwrap();
    assert_eq!(o.needs[1].what, "needs owner: which region?");
    assert!(o.day.nodes() > 0);
    assert_eq!(account_label(&w.s, None), "saved login");
    assert_eq!(account_label(&w.s, Some(9)), "9");
    assert_eq!((account_label_short(-1), account_label_short(4)), ("login".to_string(), "4".to_string()));
    // a milestone that asks through its own status shows its title when it gave no reason
    w.s.set_status(w.ask, "blocked", Some("needs owner")).unwrap();
    w.s.c.execute("update tasks set result='' where id=?1", [w.ask]).unwrap();
    assert!(!overview(&w.s, &Fake::default()).unwrap().needs.is_empty());
    // a paused milestone stands in the Paused lane, and so does what it holds; resumed, it is back where it was
    w.s.pause(w.flight, kfk_store::How::Finish).unwrap();
    let count = |o: &Overview, l: Lane| o.lanes.iter().find(|x| x.0 == l).unwrap().1;
    let paused = overview(&w.s, &Fake::default()).unwrap();
    assert_eq!((count(&paused, Lane::Paused), count(&paused, Lane::InFlight)), (1, 0));
    assert_eq!(task_view(&w.s, "T-2", true).unwrap().card.lane, Lane::Paused);
    w.s.resume(w.flight).unwrap();
    assert_eq!(count(&overview(&w.s, &Fake::default()).unwrap(), Lane::InFlight), 1);
    // a question for the owner stays in front of the owner while its milestone is paused
    w.s.set_status(w.ask, "todo", None).unwrap();
    w.s.pause(w.ask, kfk_store::How::Finish).unwrap();
    let (held, f) = (overview(&w.s, &Fake::default()).unwrap(), forest(&w.s).unwrap());
    let i = f.find("M-5").unwrap();
    assert!(i.lane == Lane::Paused && i.asks && held.needs.iter().any(|n| n.who == "M-5" && n.what == "needs owner: which region?"));
    w.s.resume(w.ask).unwrap();
    // a fleet that is down shows no node note
    let down = overview(&w.s, &Fake { up: false, ..Default::default() }).unwrap();
    assert!(down.fleet_up == Some(false) && down.needs.iter().all(|n| n.who != "cos"));
}

#[test]
fn a_task_view_carries_children_runs_and_the_failing_output() {
    let w = world();
    let v = task_view(&w.s, "T-2", true).unwrap();
    assert_eq!((v.card.task.id, v.parent.as_ref().unwrap().id, v.deps.clone()), (w.failed_kid, w.flight, vec!["T-1".to_string()]));
    // what the drawer needs beside the brief: what is above it, who is at work, what holds it, whether buttons are offered
    assert_eq!(v.above, [("G-1".to_string(), "the goal".to_string()), ("M-1".to_string(), "milestone in flight".to_string())]);
    assert_eq!((v.busy.len(), v.held.clone(), v.acts, v.notice.as_str()), (0, None, Ok(()), ""));
    assert_eq!((v.runs.len(), v.check_tail.as_str(), v.last_words.as_str()), (1, "check said no", "last words"));
    assert!(v.events.iter().any(|e| e.2 == "note" && e.3 == "a note from o1"));
    let st = task_view(&w.s, "m1", true).unwrap();
    assert!(st.above.len() == 1 && st.busy.len() == 1 && st.busy[0].starts_with("T-1 run "));
    // on a network address, or switched off, the buttons are not offered, and the page says why
    assert!(task_view(&w.s, "m1", false).unwrap().acts.unwrap_err().contains("listens on a network address"));
    w.s.set_cfg("web_actions", "off").unwrap();
    assert!(task_view(&w.s, "m1", true).unwrap().acts.unwrap_err().contains("kfk config web_actions on"));
    w.s.set_cfg("web_actions", "on").unwrap();
    assert_eq!((st.kids.len(), st.runs.len(), st.check_tail.as_str(), st.parent.as_ref().unwrap().id), (2, 0, "", w.goal));
    // a goal takes its lane from everything beneath it, and counts its milestones
    let g = task_view(&w.s, "G-1", true).unwrap();
    assert!(g.parent.is_none());
    assert_eq!((g.card.lane, g.card.done, g.card.total, g.card.running, g.kids.len()), (Lane::NeedsYou, 1, 6, 1, 7));
    assert!(task_view(&w.s, "9999", true).err().unwrap().to_string().starts_with("no ticket"));
}

#[test]
fn runs_and_sessions_read_their_transcripts_from_disk_or_the_archive() {
    let w = world();
    let p = Fake::default();
    let v = run_view(&w.s, &p, w.run, None, false).unwrap();
    assert_eq!((v.prompt.as_str(), v.result.as_str(), v.check.as_str()), ("the prompt", "last words", "check said no"));
    assert_eq!((v.log.origin.as_str(), v.log.paging.total, v.log.entries.len()), ("disk", 4, 4)); // system, text, tool, result
    assert_eq!(run_view(&w.s, &p, w.run, Some(1), true).unwrap().log.entries.len(), 5); // and the bookkeeping line
    assert!(run_view(&w.s, &p, 9999, None, false).err().unwrap().to_string().starts_with("no run"));
    let sv = session_view(&w.s, &p, "sid-cos", None, false).unwrap();
    assert_eq!((sv.log.entries.len(), sv.spend.turns), (1, 5));
    assert!(session_view(&w.s, &p, "nope", None, false).err().unwrap().to_string().starts_with("no session"));
    // the file is gone: the archive answers, or the page says why it is empty
    std::fs::remove_file(format!("{}/cos.jsonl", w.s.kh)).unwrap();
    let gone = session_view(&w.s, &p, "sid-cos", None, false).unwrap();
    assert!(gone.log.entries.is_empty() && gone.log.origin.contains("neither on disk nor in the log archive"));
    let kept = Fake { archive: Some(vec!["{\"type\":\"user\",\"message\":{\"content\":\"from the archive\"}}".into()]), ..Default::default() };
    let l = log(&w.s, &kept, "/gone.jsonl", None, false);
    assert_eq!((l.origin.as_str(), l.entries[0].body.as_str()), ("archive", "from the archive"));
    assert!(lines(&w.s, &p, "/gone.jsonl").is_err());
}

#[test]
fn a_node_view_shows_its_screen_queue_sessions_and_hours() {
    let w = world();
    let p = Fake::default();
    let v = node_view(&w.s, &p, true, "cos").unwrap();
    assert!(v.term.is_ok() && v.pane.is_empty()); // a live terminal: no still picture is taken
    let still = node_view(&w.s, &p, false, "cos").unwrap();
    assert!(still.term.unwrap_err().contains("network address"));
    assert_eq!(still.pane, " ❯ working on T1\n  cos | Fable | ctx 10k");
    assert_eq!((v.sessions.len(), v.hours.len()), (1, 24));
    assert_eq!(v.hours.iter().filter(|h| h.1 > 0).count(), 2);
    assert_eq!(v.hours.last().unwrap().1, kfk_util::weighted(1000, 0, 0, 10));
    let o1 = node_view(&w.s, &p, true, "o1").unwrap();
    assert!(o1.queue.len() >= 5);
    let o2 = node_view(&w.s, &p, true, "o2").unwrap();
    assert_eq!((o2.pane.as_str(), o2.row.state.as_str()), ("", "stopped"));
    assert!(node_view(&w.s, &p, true, "o9").err().unwrap().to_string().starts_with("no node"));
    let all = nodes(&w.s, &p).unwrap();
    assert_eq!(all.iter().map(|(n, sp)| (n.seat.seat.as_str(), sp.turns)).collect::<Vec<_>>(), [("cos", 5), ("o1", 0), ("o2", 0)]);
    assert_eq!(pane_tail("a\n\nb\nc\n", 2), "b\nc");
    assert_eq!(fill_hours(&[(5, 9)], 4, 6), [(4, 0), (5, 9), (6, 0)]);
}

#[test]
fn accounts_show_live_windows_and_who_is_on_them() {
    let w = world();
    let a = accounts(&w.s).unwrap();
    assert_eq!(a.len(), 2);
    assert_eq!(a[0].windows.iter().map(|x| (x.name.as_str(), x.util, x.full)).collect::<Vec<_>>(), [("5 hours", None, true), ("week", Some(97.0), false)]); // the expired window is gone
    assert_eq!((a[0].seats.clone(), a[0].agents), (vec!["cos".to_string(), "o1".to_string()], 1));
    assert!(a[1].account.off && a[1].windows.is_empty() && a[1].seats.is_empty());
    // a window of one model family is named by the family, whatever Claude Code calls it; another name is put in words
    assert_eq!(["seven_day", "five_hour", "seven_day_opus@opus", "seven_day_overage_included@fable", "five_hour_x@sonnet"].map(window_name), ["week", "5 hours", "week · opus", "week · fable", "5 hours · sonnet"]);
    assert_eq!(["blocked@opus", "seven_day_overage_included", "odd"].map(window_name), ["blocked · opus", "seven day overage included", "odd"]);
}

#[test]
fn history_takes_a_sane_period() {
    let w = world();
    assert_eq!(history(&w.s, 7.0, None).unwrap().days, 7.0);
    assert_eq!(history(&w.s, -1.0, None).unwrap().days, 1.0);
    assert_eq!(history(&w.s, f64::NAN, None).unwrap().days, 1.0);
    assert_eq!(history(&w.s, 1e9, None).unwrap().days, 3650.0);
    let h = history(&w.s, 1.0, None).unwrap();
    assert!(h.events.len() > 10 && h.summary.whole.runs() == 1); // (the other attempt is at work)
}

/// The same time is the same numbers, whichever page shows them (but for how many are at work at once on average, which
/// moves with the clock).
#[test]
fn overview_history_and_analytics_say_the_same_of_a_period() {
    let w = world();
    let now = kfk_util::now();
    // (and one just before each period begins, which shows where that is)
    let before = [1.0, 7.0, 30.0, 90.0].map(|days| (w.kid, kfk_report::begins(days, now) - 1.0));
    for (task, ended) in [(w.kid, now - 300.0), (w.failed_kid, now - 3.0 * 86400.0), (w.flight, now - 40.0 * 86400.0)].into_iter().chain(before) {
        w.s.c.execute("insert into runs(task,attempt,slot,model,effort,status,check_rc,started,ended,in_tok) values(?1,1,1,'opus','high','pass',0,?2,?3,100)", (task, ended - 60.0, ended)).unwrap();
    }
    let still = |c: &kfk_report::Column| kfk_report::Column { at_once: 0.0, ..c.clone() };
    let page = |days: u32| still(&analytics(&w.s, &Fake::default(), Some(&days.to_string())).unwrap().shown.unwrap().trend.whole);
    let day = page(1);
    assert!(day.tasks > 0 && day.nodes() > 0 && day.agents > 0, "{day:?}");
    assert_eq!(still(&overview(&w.s, &Fake::default()).unwrap().day), day);
    assert_eq!([7, 90].map(|days| page(days).tasks), [2, 3]);
    for days in [1, 7, 30, 90] {
        assert_eq!(still(&history(&w.s, f64::from(days), None).unwrap().summary.whole), page(days), "{days} days");
    }
}

#[test]
fn history_shows_events_a_page_at_a_time_newest_first() {
    let w = world();
    let before = w.s.events_count().unwrap() as usize;
    for i in 0..(2 * EVENTS_PER_PAGE) { w.s.event(None, "note", &format!("n{i}")); }
    let total = before + 2 * EVENTS_PER_PAGE;
    // no page asked: the newest
    let h = history(&w.s, 1.0, None).unwrap();
    assert_eq!((h.paging.page, h.paging.total, h.events.len()), (1, total, EVENTS_PER_PAGE));
    assert_eq!(h.paging.pages, total.div_ceil(EVENTS_PER_PAGE));
    assert_eq!(h.events[0].4, format!("n{}", 2 * EVENTS_PER_PAGE - 1));
    // the second page carries on where the first stopped
    let h2 = history(&w.s, 1.0, Some(2)).unwrap();
    assert_eq!((h2.paging.page, h2.events[0].4.clone()), (2, format!("n{}", EVENTS_PER_PAGE - 1)));
    // the last page holds the oldest events; a page past the end is the last one
    let last = history(&w.s, 1.0, Some(9999)).unwrap();
    assert_eq!((last.paging.page, last.events.len()), (last.paging.pages, total - (last.paging.pages - 1) * EVENTS_PER_PAGE));
    assert_eq!(history(&w.s, 1.0, Some(0)).unwrap().paging.page, 1);
}

#[test]
fn what_diwan_noted_on_a_node_is_said_in_the_readers_language() {
    use kfk_diwan::Wait;
    use kfk_web::i18n::Lang;
    let held = format!("{}; diwan restarted it 3 times in the last hour, and does not move it before Wed 18:00", Wait::Limit.note());
    // English is the note as diwan wrote it
    assert_eq!(Lang::En.with(|| node_note(&held)), held);
    assert_eq!(Lang::En.with(|| node_note(Wait::Trust.note())), Wait::Trust.note());
    // every note diwan writes has its Japanese and Turkish
    for w in [Wait::Trust, Wait::Bypass, Wait::Login, Wait::Limit] {
        for l in [Lang::Ja, Lang::Tr] {
            assert_ne!(l.with(|| node_note(w.note())), w.note(), "{w:?} in {l:?}");
        }
    }
    for l in [Lang::Ja, Lang::Tr] {
        assert_ne!(l.with(|| node_note(kfk_diwan::NOT_SEEN)), kfk_diwan::NOT_SEEN);
    }
    assert_eq!(Lang::Ja.with(|| node_note(Wait::Limit.note())), "アカウントが使用上限に達しました");
    // the time stays as it was written
    assert!(Lang::Tr.with(|| node_note(&held)).contains("Wed 18:00 öncesinde"));
    assert!(Lang::Ja.with(|| node_note(&held)).contains("Wed 18:00まで"));
    // a note this view does not know is shown as it is
    assert_eq!(Lang::Ja.with(|| node_note("something new")), "something new");
}

/// A node that tmux does not show while its process is alive waits for its owner: it is listed, and its row says why.
#[test]
fn a_node_that_is_at_work_out_of_sight_is_the_owners_to_look_at() {
    let w = world();
    // (that its process is alive is not said of one that has ended since diwan looked, nor that tmux does not show it
    // once it does)
    let mut ended = std::process::Command::new("/bin/sleep").arg("60").spawn().unwrap();
    w.s.seat_started("o1", "sid-o1", ended.id() as i64).unwrap();
    w.s.seat_note("o1", kfk_diwan::NOT_SEEN).unwrap();
    let said = |unseen: bool| overview(&w.s, &Fake { unseen, ..Fake::default() }).unwrap().needs.iter().any(|n| n.who == "o1" && n.what == kfk_diwan::NOT_SEEN);
    assert_eq!((said(true), said(false)), (true, false));
    ended.kill().and_then(|_| ended.wait()).unwrap();
    assert!(!said(true));
    w.s.seat_started("o1", "sid-o1", std::process::id() as i64).unwrap();
    w.s.seat_note("o1", kfk_diwan::NOT_SEEN).unwrap();
    let o = overview(&w.s, &Fake { unseen: true, ..Fake::default() }).unwrap();
    assert_eq!((o.nodes[1].seat.seat.as_str(), o.nodes[1].state.as_str()), ("o1", "unknown"));
    assert!(o.needs.iter().any(|n| n.who == "o1" && n.what == kfk_diwan::NOT_SEEN));
    assert!(kfk_web::page::nodes_table(o.nodes.iter()).into_string().contains(kfk_diwan::NOT_SEEN));
    // and where tmux gives no answer, the page says that of the fleet, in the reader's language, and not that it is down
    use kfk_web::i18n::Lang;
    use kfk_web::page::{node_part, overview_part, term_part};
    let strip = overview_part(&o).into_string();
    assert!(o.fleet_up.is_none() && strip.contains("tmux does not answer, so whether the nodes are up is not known."), "{strip}");
    assert!(strip.contains(">? of 3 nodes up<"), "{strip}");
    assert!(!overview_part(&overview(&w.s, &Fake::default()).unwrap()).into_string().contains("tmux does not answer"));
    assert!(term_part("o1", false, "unknown", false).into_string().contains(">tmux does not show this node.</span>"));
    let still = node_view(&w.s, &Fake { unseen: true, ..Fake::default() }, false, "o1").unwrap();
    assert!(node_part(&still).into_string().contains("tmux does not show this node, so there is no screen to show."));
    for l in [Lang::Ja, Lang::Tr] {
        let page = l.with(|| overview_part(&o).into_string() + &node_part(&still).into_string() + &term_part("o1", false, "unknown", false).into_string());
        assert!(!page.contains("tmux does not"), "{l:?}: {page}");
    }
}
