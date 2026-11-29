mod common;
use common::*;

fn add(s: &Store, title: &str, kind: &str, parent: Option<i64>, status: &str) -> Task {
    let id = s.add_task(&Task { title: title.into(), kind: kind.into(), parent, spec: "s".into(), dod: "d".into(), chk: "true".into(), class: "impl".into(), ..Default::default() }).unwrap();
    s.c.execute(&format!("update tasks set status='{status}' where id=?1"), [id]).unwrap();
    s.task(id).unwrap()
}

#[test]
fn what_was_left_open_under_a_closed_ticket_is_not_counted() {
    let s = Store::temp();
    let goal = add(&s, "goal", "goal", None, "todo");
    let stands = |root: &Task| {
        let (below, above) = (s.descendants(root.id).unwrap(), std::iter::once(s.task(root.id).unwrap()).chain(s.ancestors(root.id).unwrap()).collect::<Vec<_>>());
        let t = tally(&below, &above);
        let labels = |v: &[&Task]| v.iter().map(|k| k.label.clone()).collect::<Vec<_>>().join(" ");
        (labels(&t.counted), labels(&t.skipped), [t.n, t.done, t.failed, t.blocked, t.paused, t.waiting], t.all())
    };
    assert_eq!(stands(&goal), (String::new(), String::new(), [0; 6], false)); // nothing to do is not "all done"
    // a milestone that finished the ordinary way
    let m1 = add(&s, "finished", "", Some(goal.id), "done");
    add(&s, "a", "", Some(m1.id), "done"); // T-1
    assert_eq!(stands(&goal), ("T-1".into(), String::new(), [1, 1, 0, 0, 0, 0], true));
    // one closed by hand with work left open (kfk task done --force): what had finished counts, the rest is left out
    let m2 = add(&s, "closed by hand", "", Some(goal.id), "done");
    add(&s, "b", "", Some(m2.id), "done"); // T-2
    add(&s, "c", "", Some(m2.id), "todo"); // T-3
    add(&s, "d", "", Some(m2.id), "failed"); // T-4
    let split = add(&s, "e, split", "", Some(m2.id), "todo"); // T-5
    add(&s, "e1", "", Some(split.id), "done"); // T-5.1
    add(&s, "e2", "", Some(split.id), "running"); // T-5.2
    assert_eq!(stands(&goal), ("T-1 T-2 T-5.1".into(), "T-3 T-4 T-5.2".into(), [3, 3, 0, 0, 0, 0], true));
    // one that was dropped: the same
    let m3 = add(&s, "dropped", "", Some(goal.id), "cancelled");
    add(&s, "f", "", Some(m3.id), "done"); // T-6
    add(&s, "g", "", Some(m3.id), "blocked"); // T-7
    assert_eq!(stands(&goal), ("T-1 T-2 T-5.1 T-6".into(), "T-3 T-4 T-5.2 T-7".into(), [4, 4, 0, 0, 0, 0], true));
    // and one still open: everything in it counts, a dropped task aside
    let m4 = add(&s, "open", "", Some(goal.id), "todo");
    let h = add(&s, "h", "", Some(m4.id), "todo"); // T-8
    add(&s, "i", "", Some(m4.id), "todo"); // T-9
    add(&s, "j", "", Some(m4.id), "cancelled"); // T-10
    add(&s, "k", "", Some(m4.id), "blocked"); // T-11
    add(&s, "l", "", Some(m4.id), "failed"); // T-12
    s.pause(h.id, kfk_store::How::IfIdle).unwrap();
    assert_eq!(stands(&goal), ("T-1 T-2 T-5.1 T-6 T-8 T-9 T-10 T-11 T-12".into(), "T-3 T-4 T-5.2 T-7".into(), [8, 4, 1, 1, 1, 1], false));
    // seen from the milestone that was closed by hand, its open work is still its own
    assert_eq!(stands(&m2), ("T-2 T-3 T-4 T-5.1 T-5.2".into(), String::new(), [5, 2, 1, 0, 0, 1], false));
}
