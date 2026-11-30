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
    let set = |label: &str, status: &str| s.c.execute(&format!("update tasks set status='{status}' where label=?1"), [label]).unwrap();
    assert_eq!(stands(&goal), (String::new(), String::new(), [0; 6], false)); // nothing to do is not "all done"
    // a milestone that finished the ordinary way
    let m1 = add(&s, "finished", "", Some(goal.id), "done");
    add(&s, "a", "", Some(m1.id), "done"); // T-1
    assert_eq!(stands(&goal), ("T-1".into(), String::new(), [1, 1, 0, 0, 0, 0], true));
    // One closed by hand with work left open (kfk task done --force). What had finished counts; what waited or
    // failed is left out; what an agent is still on counts, wherever it is, until it has ended.
    let m2 = add(&s, "closed by hand", "", Some(goal.id), "done");
    add(&s, "b", "", Some(m2.id), "done"); // T-2
    add(&s, "c", "", Some(m2.id), "todo"); // T-3
    add(&s, "d", "", Some(m2.id), "failed"); // T-4
    let split = add(&s, "e, split", "", Some(m2.id), "todo"); // T-5
    add(&s, "e1", "", Some(split.id), "done"); // T-5.1
    add(&s, "e2", "", Some(split.id), "running"); // T-5.2
    assert_eq!(stands(&goal), ("T-1 T-2 T-5.1 T-5.2".into(), "T-3 T-4".into(), [4, 3, 0, 0, 0, 0], false));
    set("T-5.2", "failed");
    assert_eq!(stands(&goal), ("T-1 T-2 T-5.1".into(), "T-3 T-4 T-5.2".into(), [3, 3, 0, 0, 0, 0], true));
    // One that was dropped takes what is under it with it, finished or not; but for what an agent is still on.
    let m3 = add(&s, "dropped", "", Some(goal.id), "cancelled");
    add(&s, "f", "", Some(m3.id), "done"); // T-6
    add(&s, "g", "", Some(m3.id), "blocked"); // T-7
    add(&s, "h", "", Some(m3.id), "running"); // T-8
    add(&s, "i", "", Some(m3.id), "cancelled"); // T-9: dropped itself, as ever among the counted and not in the number
    assert_eq!(stands(&goal), ("T-1 T-2 T-5.1 T-8 T-9".into(), "T-3 T-4 T-5.2 T-6 T-7".into(), [4, 3, 0, 0, 0, 0], false));
    set("T-8", "done");
    assert_eq!(stands(&goal), ("T-1 T-2 T-5.1 T-9".into(), "T-3 T-4 T-5.2 T-6 T-7 T-8".into(), [3, 3, 0, 0, 0, 0], true));
    // and one still open: everything in it counts, a dropped task aside
    let m4 = add(&s, "open", "", Some(goal.id), "todo");
    let j = add(&s, "j", "", Some(m4.id), "todo"); // T-10
    add(&s, "k", "", Some(m4.id), "todo"); // T-11
    add(&s, "l", "", Some(m4.id), "cancelled"); // T-12
    add(&s, "m", "", Some(m4.id), "blocked"); // T-13
    add(&s, "n", "", Some(m4.id), "failed"); // T-14
    s.pause(j.id, kfk_store::How::IfIdle).unwrap();
    assert_eq!(stands(&goal), ("T-1 T-2 T-5.1 T-9 T-10 T-11 T-12 T-13 T-14".into(), "T-3 T-4 T-5.2 T-6 T-7 T-8".into(), [7, 3, 1, 1, 1, 1], false));
    // seen from the milestone that was closed by hand, its open work is still its own
    assert_eq!(stands(&m2), ("T-2 T-3 T-4 T-5.1 T-5.2".into(), String::new(), [5, 2, 2, 0, 0, 1], false));
    // tickets that somehow hold each other do not send the count round in circles
    s.c.execute("update tasks set parent=?1 where id=?2", [split.id, m2.id]).unwrap();
    assert!(tally(&s.all_tasks().unwrap(), &[]).n > 0);
}
