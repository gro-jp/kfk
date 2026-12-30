use kfk_report::*;
use kfk_store::{Store, Task};

const HOUR: f64 = 3600.0;
/// noon of some day, and three columns of an hour that end half an hour after the last began
const NOW: f64 = 500_000.5 * HOUR;
fn starts() -> Vec<f64> {
    [499_998.0, 499_999.0, 500_000.0].map(|h| h * HOUR).to_vec()
}
/// `minutes` before now
fn ago(minutes: f64) -> f64 {
    NOW - minutes * 60.0
}

fn task(s: &Store, title: &str) -> i64 {
    s.add_task(&Task { title: title.into(), spec: "s".into(), dod: "d".into(), chk: "true".into(), class: "impl".into(), owner: "o1".into(), ..Default::default() }).unwrap()
}
fn review(s: &Store, of: i64) -> i64 {
    s.add_task(&Task { title: "read it".into(), spec: "s".into(), dod: "d".into(), chk: "true".into(), class: "impl".into(), owner: "o1".into(), reviews: Some(of), ..Default::default() }).unwrap()
}
/// an attempt of ten minutes that ended when it says, and used as many tokens
fn ran(s: &Store, task: i64, status: &str, rc: Option<i64>, ended: f64, tokens: i64) -> i64 {
    s.c.execute("insert into runs(task,attempt,slot,model,effort,status,check_rc,started,ended,in_tok) values(?1,1,0,'opus','high',?2,?3,?4,?5,?6)", (task, status, rc, ended - 600.0, ended, tokens)).unwrap();
    s.c.last_insert_rowid()
}
fn node(s: &Store, seat: &str, model: &str, at: f64, tokens: i64) {
    s.session_open(seat, seat, if seat == "cos" { "cos" } else { "orch" }, 1, model, "high").unwrap();
    s.session_progress(seat, "/p", 1, "", &[((at / HOUR) as i64, [tokens, 0, 0, 0], 1)]).unwrap();
}
fn of(s: &Store) -> Trend {
    trend(s, starts(), 3.0 * HOUR, NOW).unwrap().unwrap()
}

#[test]
fn an_empty_store_has_no_trend() {
    assert_eq!(trend(&Store::temp(), starts(), HOUR, NOW).unwrap(), None);
}

#[test]
fn the_columns_add_up_to_the_headline() {
    let s = Store::temp();
    let (a, b) = (task(&s, "a"), task(&s, "b"));
    ran(&s, a, "fail", Some(1), ago(140.0), 100);
    ran(&s, a, "pass", Some(0), ago(70.0), 200);
    ran(&s, b, "pass", Some(0), ago(10.0), 400);
    ran(&s, b, "running", None, ago(5.0), 0);
    s.c.execute("update runs set ended=null where status='running'", []).unwrap();
    node(&s, "cos", "fable", ago(80.0), 1000);
    node(&s, "o1", "opus", ago(5.0), 3000);
    let t = of(&s);
    let sum = |of: fn(&Column) -> i64| t.columns.iter().map(of).sum::<i64>();
    let numbers: [fn(&Column) -> i64; 9] = [|c| c.agents, |c| c.orchestrators, |c| c.cos, Column::total, Column::runs, |c| c.tasks, |c| c.judged, |c| c.first, Column::nodes];
    assert_eq!(numbers.map(sum), numbers.map(|of| of(&t.whole)));
    assert_eq!(numbers.map(sum), [700, 3000, 1000, 4700, 3, 2, 2, 1, 4000]);
    assert_eq!(t.columns.iter().map(|c| (c.agents, c.nodes())).collect::<Vec<_>>(), [(100, 0), (200, 1000), (400, 3000)]);
    assert_eq!((t.whole.per_pass(), t.whole.per_pass_agents(), t.whole.first_share()), (Some(2350), Some(350), Some(50.0)));
    assert_eq!(t.whole.coordination().map(|x| x.round()), Some(85.0));
    // by model, the most used first
    assert_eq!(t.models, [ModelUse { model: "opus".into(), agents: 700, nodes: 3000 }, ModelUse { model: "fable".into(), agents: 0, nodes: 1000 }]);
    // (the one at work began five minutes before the last one ended)
    assert_eq!(t.columns.iter().map(|c| c.at_most).collect::<Vec<_>>(), [1, 1, 2]);
}

#[test]
fn an_end_on_an_edge_belongs_to_the_later_column() {
    let s = Store::temp();
    let a = task(&s, "a");
    ran(&s, a, "pass", Some(0), starts()[1], 10);
    ran(&s, a, "pass", Some(0), starts()[1] - 0.5, 1);
    node(&s, "o1", "opus", starts()[2], 100);
    ran(&s, a, "pass", Some(0), NOW + 60.0, 7); // (a clock that was set back: it counts once that time has come)
    let t = of(&s);
    assert_eq!(t.columns.iter().map(|c| (c.agents, c.orchestrators)).collect::<Vec<_>>(), [(1, 0), (10, 0), (0, 100)]);
    assert_eq!((t.whole.agents, t.models[0].agents), (11, 11));
}

#[test]
fn every_run_that_ended_has_one_outcome() {
    let s = Store::temp();
    let a = task(&s, "a");
    for (status, rc) in [("pass", Some(0)), ("fail", Some(1)), ("fail", None), ("limit", None), ("fail", Some(69)), ("fail", Some(75)), ("lost", None), ("paused", None), ("error", None), ("a word of a later kfk", None)] {
        ran(&s, a, status, rc, ago(1.0), 1);
    }
    let c = of(&s).whole;
    assert_eq!((c.pass, c.fail, c.limit, c.aside, c.runs(), c.asked), (1, 2, 1, 6, 10, 0));
}

#[test]
fn a_task_passes_once_and_a_review_is_no_task_passed() {
    let s = Store::temp();
    let a = task(&s, "a");
    let r = review(&s, a);
    ran(&s, a, "pass", Some(0), ago(100.0), 60);
    ran(&s, r, "fail", Some(69), ago(90.0), 10); // it asked for changes
    ran(&s, a, "pass", Some(0), ago(80.0), 20); // the task was opened again, and passed once more
    ran(&s, r, "pass", Some(0), ago(5.0), 10);
    let c = of(&s).whole;
    assert_eq!((c.pass, c.tasks, c.reviews, c.aside, c.asked), (3, 1, 1, 1, 1));
    assert_eq!((c.review_tokens, c.review_share(), c.per_pass()), (20, Some(20.0), Some(100)));
    // the tasks judged are those that are no review
    assert_eq!((c.judged, c.first), (1, 1));
}

#[test]
fn a_first_try_is_a_first_verdict_and_not_attempt_one() {
    let s = Store::temp();
    // refused by its account and then passed: that was its first try
    let a = task(&s, "a");
    ran(&s, a, "limit", None, ago(20.0), 0);
    ran(&s, a, "pass", Some(0), ago(15.0), 1);
    // failed the day before, opened again, and passed as "attempt 1": it was not
    let b = task(&s, "b");
    ran(&s, b, "fail", Some(1), ago(3000.0), 1);
    ran(&s, b, "pass", Some(0), ago(10.0), 1);
    let c = of(&s).whole;
    assert_eq!((c.tasks, c.judged, c.first, c.first_share()), (2, 1, 1, Some(100.0)));
}

#[test]
fn a_lost_run_holds_its_place_no_longer_than_it_could_have() {
    let s = Store::temp();
    s.set_cfg("timeout_s", "600").unwrap();
    s.set_cfg("check_timeout_s", "300").unwrap();
    let (a, b) = (task(&s, "a"), task(&s, "b"));
    s.c.execute("update tasks set timeout_s=1500 where id=?1", [b]).unwrap();
    // each began as the first column did; kfk noticed two and a half hours later that they were gone
    for (id, status) in [(a, "lost"), (b, "lost")] {
        let run = ran(&s, id, status, None, NOW - 1.0, 0);
        s.c.execute("update runs set started=?1 where id=?2", (starts()[0], run)).unwrap();
    }
    let t = of(&s);
    // 15 minutes of the one, and 30 of the other, which has a time of its own
    assert_eq!(t.columns.iter().map(|c| (c.at_once, c.at_most)).collect::<Vec<_>>(), [(0.75, 2), (0.0, 0), (0.0, 0)]);
    // one that is at work holds its place until now
    s.c.execute("update runs set status='running', ended=null where task=?1", [a]).unwrap();
    assert_eq!(of(&s).columns.iter().map(|c| c.at_most).collect::<Vec<_>>(), [2, 1, 1]);
}

#[test]
fn the_time_before_is_there_only_where_the_record_covers_it() {
    let s = Store::temp();
    let a = task(&s, "a");
    ran(&s, a, "pass", Some(0), ago(1.0), 5);
    assert_eq!(of(&s).before, None);
    // the record begins as the stretch of time before does, to the second
    let first = ran(&s, a, "fail", Some(1), starts()[0] - 3.0 * HOUR + 600.0, 7);
    let t = of(&s);
    assert_eq!((t.begins, t.cut, t.columns.len()), (starts()[0] - 3.0 * HOUR, false, 3));
    assert_eq!(t.before.map(|c| (c.agents, c.fail, c.runs())), Some((7, 1, 1)));
    // It ends as far back as the period lies: what came between is in neither. (Now is half past; the stretch before
    // ends half an hour before the period begins.)
    ran(&s, a, "fail", Some(1), starts()[0] - 60.0, 11);
    let t = of(&s);
    assert_eq!((t.before.unwrap().agents, t.whole.agents), (7, 5));
    s.c.execute("update runs set started=started+1 where id=?1", [first]).unwrap();
    assert_eq!(of(&s).before, None);
}

#[test]
fn the_time_before_ends_at_the_same_minute_and_not_in_the_period() {
    let s = Store::temp();
    let a = task(&s, "a");
    ran(&s, a, "pass", Some(0), ago(1000.0), 1);
    // A node that uses the same in every hour: the one that is under way has half of it by now, half an hour in. Three
    // hours earlier that hour is over, and of it too only the half up to that minute is taken.
    for hour in 0..12 {
        node(&s, "cos", "fable", ago(f64::from(hour) * 60.0), if hour == 0 { 500 } else { 1000 });
    }
    let t = of(&s);
    assert_eq!((t.whole.cos, t.before.unwrap().cos), (2500, 2500));
    // A day of 25 hours lies in the period, which is longer by that hour than the days it is counted back by: what
    // is compared with it ends where it begins, and nothing counts in both.
    ran(&s, a, "limit", None, starts()[0] + 60.0, 7);
    let t = trend(&s, starts(), 2.0 * HOUR, NOW).unwrap().unwrap();
    assert_eq!((t.whole.limit, t.before.unwrap().limit), (1, 0));
}

#[test]
fn no_column_stands_before_the_record() {
    let s = Store::temp();
    let a = task(&s, "a");
    ran(&s, a, "pass", Some(0), starts()[1] + 900.0, 5); // it began five minutes into the second column
    let t = of(&s);
    assert_eq!((t.cut, t.starts.as_slice(), t.columns.len()), (true, &starts()[1..], 2));
    // An average goes by the time on record: ten minutes of work in the 55 since it began.
    assert!((t.columns[0].at_once - 10.0 / 55.0).abs() < 1e-9 && t.columns[0].at_most == 1);
    // a record that begins in the time to come leaves the column that is still filling
    s.c.execute("update runs set started=?1, ended=?1", [NOW + 60.0]).unwrap();
    let t = of(&s);
    assert_eq!((t.columns.len(), t.whole.runs(), t.whole.at_most), (1, 0, 0));
}

#[test]
fn nothing_passed_is_no_price_and_nothing_used_is_no_share() {
    let s = Store::temp();
    let a = task(&s, "a");
    ran(&s, a, "limit", None, ago(1.0), 0);
    let t = of(&s);
    let c = &t.whole;
    assert_eq!((c.per_pass(), c.per_pass_agents(), c.first_share(), c.coordination(), c.review_share()), (None, None, None, None, None));
    assert!(t.models.is_empty(), "a model that used nothing is not among them");
}

/// `kfk report`, Overview and History say of a period what the Analytics page says of it: a review is no task, a task
/// passes once, and an attempt counts where it ended.
#[test]
fn the_report_says_of_a_period_what_the_page_says() {
    let s = Store::temp();
    assert_eq!(summarise(&s, starts()[0], NOW).unwrap().whole, Column::default());
    let (a, b) = (task(&s, "a"), task(&s, "b"));
    ran(&s, a, "pass", Some(0), ago(100.0), 100);
    ran(&s, b, "fail", Some(1), ago(80.0), 50);
    ran(&s, b, "fail", Some(75), ago(60.0), 50);
    ran(&s, review(&s, a), "pass", Some(0), ago(45.0), 1);
    ran(&s, a, "pass", Some(0), ago(30.0), 1); // passed once more
    ran(&s, b, "lost", None, ago(20.0), 1);
    ran(&s, b, "pass", Some(0), starts()[0] + 60.0, 1); // began before the period, ended in it
    ran(&s, task(&s, "c"), "pass", Some(0), starts()[0] - 1.0, 1000); // ended before it
    ran(&s, b, "running", None, NOW, 0); // at work: how it goes is not known yet
    s.c.execute("update runs set ended=null where status='running'", []).unwrap();
    node(&s, "cos", "fable", ago(30.0), 700);
    let (r, t) = (summarise(&s, starts()[0], NOW).unwrap(), of(&s));
    assert_eq!(r.whole, t.whole);
    assert_eq!((r.whole.tasks, r.whole.reviews, r.whole.runs(), r.whole.agents, r.whole.nodes()), (2, 1, 7, 204, 700));
    // the tables under it are of the same attempts and the same hours
    assert_eq!(r.rungs.iter().map(|g| (g.runs, g.weighted, g.fail)).collect::<Vec<_>>(), [(7, 204, 1)]);
    assert_eq!(r.spend.iter().map(|x| x.weighted()).sum::<i64>(), 700);
    // (that hour began a minute before this period does: it is in neither)
    let later = summarise(&s, ago(29.0), NOW).unwrap();
    assert!(later.whole.nodes() == 0 && later.spend.is_empty());
}

/// What the columns of a period are, whoever asks: hours up to a day and for a part of one, days up to a month, and
/// weeks for more. The last is the one that is under way.
#[test]
fn a_period_begins_with_a_whole_hour_day_or_week() {
    let of = |days: f64| columns(days, NOW);
    let hours = of(1.0);
    assert_eq!((hours.0, hours.1.len(), hours.1[0], hours.1[23]), (Step::Hour, 24, 499_977.0 * HOUR, 500_000.0 * HOUR));
    assert_eq!([0.5, 1.5].map(|d| (of(d).0, of(d).1.len())), [(Step::Hour, 12), (Step::Hour, 36)]);
    let midnight = |t: f64| kfk_util::stamp(t, "%H:%M") == "00:00";
    for (days, step, count) in [(2.0, Step::Day, 2), (7.0, Step::Day, 7), (31.0, Step::Day, 31), (32.0, Step::Week, 5), (90.0, Step::Week, 13), (365.0, Step::Week, 53)] {
        let (s, starts) = of(days);
        assert_eq!((s, starts.len()), (step, count), "{days}");
        assert!(starts.iter().all(|t| midnight(*t)) && starts[count - 1] <= NOW, "{days}");
        assert!(step == Step::Day || starts.iter().all(|t| kfk_util::stamp(*t, "%u") == "1"), "{days}");
    }
    // what is no period is the hour under way, and none reaches back further than a hundred years
    assert_eq!([0.0, -3.0, f64::NAN].map(|d| of(d).1), [(); 3].map(|_| vec![500_000.0 * HOUR]));
    assert_eq!(of(f64::INFINITY).1.len(), 5215);
    assert_eq!([1.0, 7.0].map(|d| begins(d, NOW)), [1.0, 7.0].map(|d| of(d).1[0]));
}
