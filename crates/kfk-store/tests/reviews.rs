mod common;
use common::*;

/// an attempt of a ticket that ended so, with what its check said
fn ended(s: &Store, task: i64, status: &str, rc: Option<i64>) {
    s.c.execute_batch(&format!("insert into runs(task,attempt,slot,model,effort,status,started,check_rc) values({task},1,0,'m','e','{status}',0,{})", rc.map_or("null".to_string(), |x| x.to_string()))).unwrap();
}

#[test]
fn the_rounds_of_review_of_a_piece_of_work_are_the_verdicts_its_reviews_have_given() {
    let s = temp();
    let (work, other) = (s.add_task(&t("the importer", None)).unwrap(), s.add_task(&t("another piece", None)).unwrap());
    let review = |title: &str, piece: i64| s.add_task(&Task { reviews: Some(piece), ..t(title, None) }).unwrap();
    let (first, second, dropped, elsewhere) = (review("review 1", work), review("review 2", work), review("dropped", work), review("of the other", other));
    s.set_status(dropped, "cancelled", None).unwrap();
    // The reviews of a piece of work are the tasks that say they read it, in the order they were added. None has
    // given a verdict yet: those that were not dropped are rounds to come.
    let of = |piece: i64| s.reviews_of(piece).unwrap();
    assert_eq!(of(work).iter().map(|r| (r.id, r.verdicts, r.asked, r.to_come())).collect::<Vec<_>>(), [(first, 0, 0, true), (second, 0, 0, true), (dropped, 0, 0, false)]);
    assert_eq!(of(other), [Review { id: elsewhere, label: s.task(elsewhere).unwrap().label, status: "todo".into(), verdicts: 0, asked: 0 }]);
    assert_eq!((of(first).len(), rounds(&of(work)), rounds(&[])), (0, (0, 0), (0, 0)));
    // read at once or alone, a task says what it reviews
    assert!(s.all_tasks().unwrap().iter().all(|one| one.reviews == s.task(one.id).unwrap().reviews));
    assert_eq!((s.task(first).unwrap().reviews, s.task(work).unwrap().reviews), (Some(work), None));
    // A verdict is an attempt that ended with the word of its check: it passed, or the check set it aside (69). An
    // attempt that failed otherwise, was lost while its check waited, hit a limit or is still running, is none.
    ended(&s, first, "fail", Some(1));
    ended(&s, first, "lost", Some(SET_ASIDE));
    ended(&s, first, "limit", None);
    ended(&s, first, "running", None);
    assert_eq!(rounds(&of(work)), (0, 0));
    ended(&s, first, "fail", Some(SET_ASIDE)); // it asked for changes
    ended(&s, first, "fail", Some(SET_ASIDE)); // opened again after the mend, it asked again: one more round
    ended(&s, first, "pass", Some(0)); // and then it approved
    ended(&s, second, "fail", Some(SET_ASIDE));
    ended(&s, dropped, "fail", Some(SET_ASIDE)); // a round that there was stays one, whatever became of its review
    ended(&s, elsewhere, "pass", Some(0));
    assert_eq!(of(work).iter().map(|r| (r.verdicts, r.asked, r.to_come())).collect::<Vec<_>>(), [(3, 2, false), (1, 1, false), (1, 1, false)]);
    assert_eq!((rounds(&of(work)), rounds(&of(other))), ((5, 4), (1, 0)));
    // what a task reviews is a ticket there is
    assert!(s.add_task(&Task { reviews: Some(999), ..t("of nothing", None) }).unwrap_err().to_string().starts_with("no ticket"));
    // A task is made a review, or one of another piece, by the label of what it reads; with no value it is none
    // any more. It is never one of itself.
    let plain = s.add_task(&t("plain", None)).unwrap();
    s.set_field(plain, "reviews", &s.task(other).unwrap().label).unwrap();
    assert_eq!(of(other).iter().map(|r| r.id).collect::<Vec<_>>(), [elsewhere, plain]);
    assert!(s.set_field(plain, "reviews", &s.task(plain).unwrap().label).unwrap_err().to_string().contains("cannot review itself"));
    assert!(s.set_field(plain, "reviews", "T-999").is_err());
    assert_eq!(s.task(plain).unwrap().reviews, Some(other));
    s.set_field(plain, "reviews", " ").unwrap();
    assert_eq!((s.task(plain).unwrap().reviews, of(other).len()), (None, 1));
    // A review that its check set aside asked for changes. That is its verdict: it calls for nobody, whatever the
    // check printed. One that passed did not, and a task that is no review is not read so.
    s.set_status(first, "blocked", Some(&format!("{CHANGES_ASKED} (exit 69): needs owner: two findings"))).unwrap();
    s.set_status(second, "done", Some("check passed")).unwrap();
    s.set_status(work, "blocked", Some(&format!("{CHANGES_ASKED} (exit 69): x"))).unwrap();
    let asked = |id: i64| s.task(id).unwrap().asked_changes();
    assert!(asked(first) && !asked(second) && !asked(work) && !asked(elsewhere) && !s.task(first).unwrap().asks_owner());
}
