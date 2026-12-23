use kfk_diwan::{mark_left, notice_mark, reset_at, Notice, CAP_S, FALLBACK_S};
use kfk_store::Store;
use kfk_usage::{util, Said, Win, Wins};

/// 2026-12-04 10:00 in Tokyo, 01:00 UTC
const NOW: i64 = 1_796_346_000;
const TOKYO: i64 = 9 * 3600;

fn notice(model: Option<&str>, resets: Option<&str>) -> Notice {
    Notice { model: model.map(str::to_string), resets: resets.map(str::to_string) }
}

fn one(w: &Wins) -> (&str, &Win) {
    assert_eq!(w.len(), 1);
    w.iter().next().map(|(k, w)| (k.as_str(), w)).unwrap()
}

fn reset(text: &str) -> Option<i64> {
    reset_at(text, NOW, TOKYO)
}

#[test]
fn a_model_notice_marks_that_family_only() {
    let w = notice_mark(&notice(Some("Fable"), Some("Dec 9 at 6pm (Asia/Tokyo)")), "opus", NOW as f64, TOKYO);
    let (key, win) = one(&w);
    assert_eq!(key, "notice@fable");
    assert_eq!((win.util, win.status.as_deref(), win.reset), (Some(100.0), Some("rejected"), Some(1_796_806_800.0)));
    assert_eq!(util(&w, "claude-fable-5-2", NOW as f64).0, Some(100.0));
    assert_eq!(util(&w, "opus", NOW as f64).0, None);
    assert_eq!(util(&w, "haiku", NOW as f64).0, None);
    // a name with a version is still its family
    assert_eq!(one(&notice_mark(&notice(Some("Opus 4.1"), None), "fable", NOW as f64, TOKYO)).0, "notice@opus");
}

#[test]
fn a_model_name_kfk_does_not_know_marks_the_seats_family() {
    let w = notice_mark(&notice(Some("Quill 7"), Some("3pm")), "claude-sonnet-5-5", NOW as f64, TOKYO);
    assert_eq!(one(&w).0, "notice@sonnet");
    assert_eq!(util(&w, "sonnet", NOW as f64).0, Some(100.0));
    assert_eq!(util(&w, "fable", NOW as f64).0, None);
}

#[test]
fn the_general_notice_marks_every_family() {
    let w = notice_mark(&notice(None, Some("3pm")), "fable", NOW as f64, TOKYO);
    assert_eq!(one(&w).0, "notice@");
    for m in ["fable", "opus", "sonnet", "haiku", "claude-opus-5-5", ""] {
        assert_eq!(util(&w, m, NOW as f64), (Some(100.0), Some(1_796_364_000.0)), "{m}");
    }
    // and it is over at its reset
    assert_eq!(util(&w, "fable", 1_796_364_001.0).0, None);
}

#[test]
fn a_date_time_and_zone_are_read_in_this_machines_zone() {
    assert_eq!(reset("Dec 9 at 6pm (Asia/Tokyo)"), Some(1_796_806_800));
    assert_eq!(reset("dec 9, 6 PM"), Some(1_796_806_800));
    assert_eq!(reset("December 9 at 18:00"), Some(1_796_806_800));
    // a date before today is next year's
    assert_eq!(reset("Jan 2 at 6pm (Asia/Tokyo)"), Some(1_798_880_400));
    assert_eq!(reset_at("Jan 2 at 6pm", 1_798_678_800, TOKYO), Some(1_798_880_400)); // seen on Dec 31
    // early in the year, a later date is this year's
    assert_eq!(reset_at("Feb 3 at 6pm", 1_799_974_800, TOKYO), Some(1_801_645_200));
    // a 29th of February only in a leap year
    assert_eq!(reset_at("Feb 29 at 1am", 1_827_882_000, TOKYO), Some(1_835_366_400));
    assert_eq!(reset("Feb 29 at 1am"), None);
    assert_eq!(reset_at("Feb 29 at 1am", 4_100_029_200, TOKYO), None); // 2100 is not a leap year
}

#[test]
fn a_time_alone_is_later_today_or_else_tomorrow() {
    assert_eq!(reset("3pm"), Some(1_796_364_000));
    assert_eq!(reset("3:30pm"), Some(1_796_365_800));
    assert_eq!(reset("6pm (Asia/Tokyo)"), Some(1_796_374_800));
    assert_eq!(reset("18:00"), Some(1_796_374_800));
    assert_eq!(reset("9am"), Some(1_796_428_800)); // already past: tomorrow
    assert_eq!(reset("12am"), Some(1_796_396_400)); // midnight
    assert_eq!(reset("10am"), Some(NOW + 86400)); // this very minute: tomorrow
    // west of UTC
    assert_eq!(reset_at("3pm", 1_796_414_400, -5 * 3600), Some(1_796_414_400 + 86400));
}

#[test]
fn what_cannot_be_read_safely_gets_the_fallback() {
    for bad in ["soon", "in 2 hours", "13pm", "0am", "6", "6:5pm", "6:75pm", "x:30pm", "25:00", "Feb 30 at 6pm", "Foo 9 at 6pm", "Dec x at 6pm", "Dec 4 at 9am", ""] {
        assert_eq!(reset(bad), None, "{bad}");
        let w = notice_mark(&notice(Some("Fable"), Some(bad)), "fable", NOW as f64, TOKYO);
        assert_eq!(one(&w).1.reset, Some((NOW + FALLBACK_S) as f64), "{bad}");
    }
    let w = notice_mark(&notice(None, None), "fable", NOW as f64, TOKYO);
    assert_eq!(one(&w).1.reset, Some((NOW + FALLBACK_S) as f64));
}

#[test]
fn a_mark_never_lasts_more_than_eight_days() {
    // Jan 2 is next year's, four weeks away
    let w = notice_mark(&notice(Some("Fable"), Some("Jan 2 at 6pm (Asia/Tokyo)")), "fable", NOW as f64, TOKYO);
    assert_eq!(one(&w).1.reset, Some((NOW + CAP_S) as f64));
    assert_eq!(CAP_S, 8 * 86400);
}

/// a node's screen ending in the notice for `model`, with the reset in `resets`
fn pane(model: &str, resets: &str) -> String {
    let rule = "─".repeat(60);
    format!("⏺ Reading the queue.\n  ⎿  You've hit your {model} {} · resets {resets}\n\n{rule}\n❯ \n{rule}\n", ["lim", "it"].concat())
}

/// The store chooses an account by the real clock, so what goes through it cannot stand on NOW: the notice names the
/// full hour 12 hours from now, as Claude Code writes it in Tokyo, and that hour in unix seconds comes with it.
fn in_12_hours(t: f64) -> (String, f64) {
    let hour = (t as i64 + TOKYO) / 3600 + 12;
    let half = if hour % 24 < 12 { "am" } else { "pm" };
    (format!("{}{half} (Asia/Tokyo)", (hour + 11) % 12 + 1), (hour * 3600 - TOKYO) as f64)
}

fn fleet() -> Store {
    let s = Store::temp();
    for slot in [1, 2] {
        s.put_account(slot, "a@b", "").unwrap();
    }
    s.put_seat("cos", "cos", "fable", "high").unwrap();
    s.put_seat("o1", "orch", "opus", "high").unwrap();
    s.seat_slot("cos", 1).unwrap();
    s.seat_slot("o1", 1).unwrap();
    s
}

#[test]
fn a_seat_at_a_model_notice_leaves_its_account_marked_for_its_family() {
    let s = fleet();
    let (cos, o1) = (s.seat("cos").unwrap().unwrap(), s.seat("o1").unwrap().unwrap());
    let t = kfk_util::now();
    let (resets, at) = in_12_hours(t);
    mark_left(&s, &cos, "❯ ", t, TOKYO).unwrap();
    assert!(s.account(1).unwrap().unwrap().wins.is_empty());
    let p = pane("Fable", &resets);
    mark_left(&s, &cos, &p, t, TOKYO).unwrap();
    let wins = s.account(1).unwrap().unwrap().wins;
    assert_eq!(wins.get("notice@fable").and_then(|w| w.reset), Some(at));
    // a fable seat is not put back on it
    let spread = std::collections::HashMap::new();
    assert_eq!(kfk_usage::pick(&[kfk_usage::Cand { slot: 1, off: false, wins: wins.clone() }], "fable", &[], 80.0, &spread, t), None);
    assert_eq!(s.pick_slot("fable", &[2], 80.0, &spread).unwrap(), None);
    // the opus seat on the same account, its own pane quiet, adds nothing
    mark_left(&s, &o1, "❯ ", t, TOKYO).unwrap();
    assert_eq!(s.account(1).unwrap().unwrap().wins.len(), 1);
}

#[test]
fn the_general_notice_marks_the_account_for_every_family() {
    let s = fleet();
    let o1 = s.seat("o1").unwrap().unwrap();
    let t = kfk_util::now();
    let p = pane("", &in_12_hours(t).0).replace("your  ", "your ");
    mark_left(&s, &o1, &p, t, TOKYO).unwrap();
    let spread = std::collections::HashMap::new();
    for m in ["fable", "opus", "haiku"] {
        assert_eq!(s.pick_slot(m, &[2], 80.0, &spread).unwrap(), None, "{m}");
        assert_eq!(s.pick_slot(m, &[], 80.0, &spread).unwrap(), Some(2), "{m}");
    }
}

#[test]
fn an_account_that_answered_since_the_notice_is_not_marked() {
    let s = fleet();
    let cos = s.seat("cos").unwrap().unwrap();
    let marked = |t: f64| {
        mark_left(&s, &cos, &pane("Fable", "Dec 9 at 6pm (Asia/Tokyo)"), t, TOKYO).unwrap();
        s.account(1).unwrap().unwrap().wins.contains_key("notice@fable")
    };
    let before = kfk_util::now() - 10.0;
    for said in [Said::Ok, Said::Full] {
        s.record_probe(1, "fable", said, &Wins::new()).unwrap();
        assert!(!marked(before), "{said:?}");
    }
    // an answer from before the notice says nothing of it
    assert!(marked(kfk_util::now() + 10.0));
    // a question that got no answer is none, and leaves the mark
    s.record_probe(1, "fable", Said::Failed, &Wins::new()).unwrap();
    assert!(marked(before));
}

#[test]
fn an_answer_replaces_the_marks_of_its_family_and_of_the_general_notice() {
    let s = fleet();
    let t = NOW as f64;
    for (seat, p) in [("cos", pane("Fable", "Dec 9 at 6pm (Asia/Tokyo)")), ("o1", pane("Opus 4.1", "Dec 9 at 6pm (Asia/Tokyo)")), ("o1", pane("", "Dec 9 at 6pm (Asia/Tokyo)").replace("your  ", "your "))] {
        mark_left(&s, &s.seat(seat).unwrap().unwrap(), &p, t, TOKYO).unwrap();
    }
    let keys = || s.account(1).unwrap().unwrap().wins.into_keys().collect::<Vec<_>>();
    assert_eq!(keys(), ["notice@", "notice@fable", "notice@opus"]);
    s.record_probe(1, "fable", Said::Failed, &Wins::new()).unwrap();
    assert_eq!(keys().len(), 3);
    s.record_probe(1, "fable", Said::Ok, &Wins::new()).unwrap();
    assert_eq!(keys(), ["notice@opus"]);
}
