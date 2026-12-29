mod common;
use common::*;

/// an attempt as the store keeps it: (task, attempt, status, check_rc, started, ended)
fn ran(s: &Store, task: i64, attempt: i64, status: &str, rc: Option<i64>, started: f64, ended: Option<f64>) -> i64 {
    s.c.execute("insert into runs(task,attempt,slot,model,effort,status,check_rc,started,ended,in_tok) values(?1,?2,0,'opus','high',?3,?4,?5,?6,10)", (task, attempt, status, rc, started, ended)).unwrap();
    s.c.last_insert_rowid()
}
fn hour(s: &Store, seat: &str, role: &str, model: &str, hour: i64, out: i64) {
    let sid = format!("{seat}-{model}");
    s.session_open(&sid, seat, role, 1, model, "high").unwrap();
    s.session_progress(&sid, "/p", 1, "", &[(hour, [0, 0, 0, out], 1)]).unwrap();
}

#[test]
fn a_run_counts_by_when_it_ended_and_one_at_work_is_among_them() {
    let s = temp();
    let a = add(&s, "a", "task", None).id;
    ran(&s, a, 1, "fail", Some(1), 10.0, Some(99.0));
    ran(&s, a, 2, "pass", Some(0), 20.0, Some(100.0));
    let waits = ran(&s, a, 3, "running", None, 30.0, None);
    ran(&s, a, 4, "running", None, 40.0, None);
    s.c.execute("update runs set pending_since=55 where id=?1", [waits]).unwrap();
    let runs = s.past_runs(100.0).unwrap();
    assert_eq!(runs.iter().map(|r| (r.started, r.left, r.ended)).collect::<Vec<_>>(), [(20.0, Some(100.0), Some(100.0)), (30.0, Some(55.0), None), (40.0, None, None)]);
    assert_eq!((runs[0].status.as_str(), runs[0].model.as_str(), runs[0].weighted, runs[0].check_rc), ("pass", "opus", 10, Some(0)));
}

#[test]
fn a_first_verdict_is_told_from_a_refusal_and_from_a_reopened_task() {
    let s = temp();
    let a = add(&s, "a", "task", None).id;
    // refused by its account, lost, told "not yet", set aside: none of them is a verdict on the work
    for (i, (status, rc)) in [("limit", None), ("lost", None), ("fail", Some(75)), ("fail", Some(69)), ("fail", Some(1)), ("pass", Some(0)), ("pass", Some(0))].into_iter().enumerate() {
        // (each by the number that an attempt has once the count was taken back)
        ran(&s, a, 1, status, rc, i as f64, Some(i as f64));
    }
    let runs = s.past_runs(0.0).unwrap();
    assert_eq!(runs.iter().map(PastRun::verdict).collect::<Vec<_>>(), [None, None, None, None, Some(false), Some(true), Some(true)]);
    assert_eq!(runs.iter().map(|r| r.first_verdict).collect::<Vec<_>>(), [true, true, true, true, true, false, false]);
    assert_eq!(runs.iter().map(|r| r.first_pass).collect::<Vec<_>>(), [true, true, true, true, true, true, false]);
    // an attempt from before the first of the period counts among those before it
    assert!(!s.past_runs(5.0).unwrap()[0].first_verdict);
}

#[test]
fn a_run_whose_task_is_gone_is_still_there_and_a_review_is_known() {
    let s = temp();
    let a = add(&s, "a", "task", None).id;
    let review = s.add_task(&Task { reviews: Some(a), timeout_s: Some(600), ..t("read a", None) }).unwrap();
    ran(&s, 9999, 1, "error", None, 1.0, Some(2.0));
    ran(&s, review, 1, "pass", Some(0), 1.0, Some(3.0));
    let runs = s.past_runs(0.0).unwrap();
    assert_eq!(runs.iter().map(|r| (r.review, r.timeout_s, r.first_pass)).collect::<Vec<_>>(), [(false, None, true), (true, Some(600), true)]);
}

#[test]
fn the_hours_of_the_nodes_come_by_role_and_model() {
    let s = temp();
    hour(&s, "o1", "orch", "opus", 100, 1);
    hour(&s, "o2", "orch", "opus", 100, 2);
    hour(&s, "cos", "cos", "fable", 100, 3);
    hour(&s, "cos", "cos", "fable", 101, 4);
    hour(&s, "o1", "orch", "opus", 99, 5);
    let at = |hour: f64, role: &str, model: &str, weighted| PastHour { at: hour * 3600.0, role: role.into(), model: model.into(), weighted };
    // (an hour counts when it began at the moment asked for or later: one that began before cannot be cut)
    assert_eq!(s.past_hours(99.5 * 3600.0).unwrap(), [at(100.0, "cos", "fable", 15), at(100.0, "orch", "opus", 15), at(101.0, "cos", "fable", 20)]);
    assert_eq!(s.past_hours(100.0 * 3600.0).unwrap().len(), 3);
    assert_eq!(s.past_hours(99.0 * 3600.0).unwrap().len(), 4);
}

#[test]
fn the_record_begins_with_the_first_run_or_the_first_hour() {
    let s = temp();
    assert_eq!(s.record_begins().unwrap(), None);
    let a = add(&s, "a", "task", None).id;
    ran(&s, a, 1, "pass", Some(0), 7200.0, Some(7300.0));
    assert_eq!(s.record_begins().unwrap(), Some(7200.0));
    hour(&s, "cos", "cos", "fable", 1, 1);
    assert_eq!(s.record_begins().unwrap(), Some(3600.0));
}
