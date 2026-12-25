mod common;
use common::*;

#[test]
fn a_review_is_told_where_its_piece_of_work_stands_once_that_matters() {
    let s = Store::temp();
    let work = task(&s, "the importer", "x", "true", "");
    let review = |n: usize| {
        let r = task(&s, &format!("review {n}"), "x", "true", "");
        s.set_field(r.id, "reviews", &work.label).unwrap();
        s.task(r.id).unwrap()
    };
    // a task that is no review is told nothing
    assert!(review_notes(&s, &work).unwrap().is_empty());
    // the first two reviews of a piece of work are full ones: nothing to say
    let (first, second) = (review(1), review(2));
    assert!(review_notes(&s, &first).unwrap().is_empty() && review_notes(&s, &second).unwrap().is_empty());
    // one after those only checks that the findings before it were mended
    let third = review(3);
    let checks_only = [format!("{} has had its 2 full reviews: this one only checks that the findings before it were mended (its spec names them)", work.label)];
    assert_eq!(review_notes(&s, &third).unwrap(), checks_only);
    // Once changes were asked three times there is no further round. kfk says so; it refuses nothing.
    for r in [&first, &second, &third] {
        s.set_status(r.id, "blocked", Some("changes asked (exit 69): two findings")).unwrap();
    }
    let fourth = review(4);
    assert_eq!(review_notes(&s, &fourth).unwrap(), [format!("changes were asked 3 times on {}: no further round. What happens next is decided above its orchestrator (M-<m> ask: ...)", work.label)]);
    // (only the reviews before one count for it: what the third is told is what it was told)
    assert_eq!(review_notes(&s, &s.task(third.id).unwrap()).unwrap(), checks_only);
    // A review that approved asked for nothing, and one that was dropped is no round.
    s.set_status(second.id, "done", Some("check passed")).unwrap();
    assert_eq!(review_notes(&s, &fourth).unwrap(), checks_only);
    s.set_status(first.id, "cancelled", None).unwrap();
    s.set_status(third.id, "cancelled", None).unwrap();
    assert!(review_notes(&s, &fourth).unwrap().is_empty());
}
