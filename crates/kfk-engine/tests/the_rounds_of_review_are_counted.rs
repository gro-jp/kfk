mod common;
use common::*;

/// an attempt of a review that ended with the word of its check: 0, it approves; 69, it asks for changes
fn verdict(s: &Store, review: &Task, rc: i64) {
    s.c.execute_batch(&format!("insert into runs(task,attempt,slot,model,effort,status,started,check_rc) values({},1,0,'m','e','{}',0,{rc})", review.id, if rc == 0 { "pass" } else { "fail" })).unwrap();
}

#[test]
fn a_review_is_told_where_its_piece_of_work_stands_once_that_matters() {
    let s = Store::temp();
    let (work, other) = (task(&s, "the importer", "x", "true", ""), task(&s, "another piece", "x", "true", ""));
    let review = |piece: &Task, n: usize| {
        let r = task(&s, &format!("review {n}"), "x", "true", "");
        s.set_field(r.id, "reviews", &piece.label).unwrap();
        s.task(r.id).unwrap()
    };
    let told = |r: &Task| review_notes(&s, &s.task(r.id).unwrap()).unwrap();
    let checks_only = |piece: &Task| vec![format!("{} has its 2 full reviews: this one only checks that the findings before it were mended (its spec names them)", piece.label)];
    let no_further = vec![format!("changes were asked 3 times on {}: no further round. What happens next is decided above its orchestrator (M-<m> ask: ...)", work.label)];
    // a task that is no review is told nothing
    assert!(told(&work).is_empty());
    // the first two reviews of a piece of work are full ones: nothing to say
    let (first, second) = (review(&work, 1), review(&work, 2));
    assert!(told(&first).is_empty() && told(&second).is_empty());
    // One that is added after those only checks that the findings before it were mended, also while the two are
    // still to give their verdict. A review that was dropped before it gave one is no round.
    let third = review(&work, 3);
    assert_eq!(told(&third), checks_only(&work));
    s.set_status(second.id, "cancelled", None).unwrap();
    assert!(told(&third).is_empty());
    s.set_status(second.id, "todo", None).unwrap();
    // A round is a verdict, whichever review gave it. The first asks for changes: one round, and it may read all
    // of the work once more. Opened again after the mend it asks again: the work has had its two full reviews, and
    // whichever review runs next only checks.
    verdict(&s, &first, 69);
    assert!(told(&first).is_empty());
    verdict(&s, &first, 69);
    assert_eq!(told(&first), checks_only(&work));
    assert_eq!(told(&second), checks_only(&work));
    // Once changes were asked three times there is no further round: a review that is added is told so, and so is
    // one that is opened again. kfk says it, and refuses nothing.
    verdict(&s, &second, 69);
    let fourth = review(&work, 4);
    assert_eq!(told(&fourth), no_further);
    assert_eq!(told(&first), no_further);
    // An approval is a round too, in which nothing was asked; and the rounds of one piece of work are not those of
    // another.
    let once = review(&other, 1);
    verdict(&s, &once, 0);
    assert!(told(&once).is_empty());
    verdict(&s, &once, 0);
    assert_eq!(told(&review(&other, 2)), checks_only(&other));
}
