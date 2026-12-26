mod common;
use common::*;

/// a ticket with a brief, one level below its parent; `kind` says what a ticket on its own is
fn add(s: &Store, title: &str, kind: &str, parent: Option<i64>, deps: &[i64]) -> Task {
    let deps = deps.iter().map(|d| d.to_string()).collect::<Vec<_>>().join(",");
    let id = s.add_task(&Task { title: title.into(), kind: kind.into(), parent, deps, spec: "s".into(), dod: "d".into(), chk: "true".into(), class: "impl".into(), ..Default::default() }).unwrap();
    s.task(id).unwrap()
}

#[test]
fn a_leaf_is_a_task_with_nothing_beneath_it_and_waits_for_everything_above_it() {
    let s = Store::temp();
    let outside = add(&s, "something else", "", None, &[]);
    let goal = add(&s, "goal", "goal", None, &[]);
    let m = add(&s, "milestone", "", Some(goal.id), &[outside.id]);
    let a = add(&s, "a", "", Some(m.id), &[]);
    let b = add(&s, "b, split in two", "", Some(m.id), &[a.id]);
    let (b1, b2) = (add(&s, "b1", "", Some(b.id), &[]), add(&s, "b2", "", Some(b.id), &[]));
    s.set_field(b2.id, "deps", &b1.label).unwrap();
    let dropped = add(&s, "dropped, with a part that was already running", "", Some(m.id), &[]);
    let d1 = add(&s, "d1", "", Some(dropped.id), &[]);
    s.c.execute("update tasks set status='cancelled' where id=?1", [dropped.id]).unwrap();
    let closed = add(&s, "closed by hand with a part left open", "", Some(m.id), &[]);
    let c1 = add(&s, "c1", "", Some(closed.id), &[]);
    s.c.execute("update tasks set status='done' where id=?1", [closed.id]).unwrap();
    let empty = add(&s, "a milestone not yet cut", "", Some(goal.id), &[]);
    let wants = |root: &Task| -> Vec<(String, Vec<i64>)> {
        let above: Vec<Task> = std::iter::once(root.clone()).chain(s.ancestors(root.id).unwrap()).collect();
        leaves(&s.descendants(root.id).unwrap(), &above).into_iter().map(|l| (l.task.label.clone(), l.deps)).collect()
    };
    // from the goal: the milestone's dependency gates every task under it; a task that holds parts is not run itself
    assert_eq!(wants(&goal), [("T-2".to_string(), vec![outside.id]), ("T-3.1".to_string(), vec![a.id, outside.id]), ("T-3.2".to_string(), vec![b1.id, a.id, outside.id])]);
    // from the milestone, or from the split task: the tickets above still count
    assert_eq!(wants(&m), wants(&goal));
    assert_eq!(wants(&b), [("T-3.1".to_string(), vec![a.id, outside.id]), ("T-3.2".to_string(), vec![b1.id, a.id, outside.id])]);
    assert!(wants(&empty).is_empty() && wants(&a).is_empty());
    let _ = (d1, c1);
    // a pause holds the ticket and whatever is beneath it, from wherever the work is run
    let held = |root: &Task| -> Vec<bool> {
        let above: Vec<Task> = std::iter::once(s.task(root.id).unwrap()).chain(s.ancestors(root.id).unwrap()).collect();
        leaves(&s.descendants(root.id).unwrap(), &above).iter().map(|l| l.held).collect()
    };
    assert_eq!(held(&goal), [false, false, false]);
    s.pause(b.id, kfk_store::How::Finish).unwrap();
    assert_eq!((held(&goal), held(&b)), (vec![false, true, true], vec![true, true]));
    s.resume(b.id).unwrap();
    s.pause(b1.id, kfk_store::How::Finish).unwrap();
    assert_eq!(held(&m), [false, true, false]);
    s.resume(b1.id).unwrap();
    s.pause(goal.id, kfk_store::How::Finish).unwrap();
    assert_eq!((held(&goal), held(&m), held(&b)), (vec![true, true, true], vec![true, true, true], vec![true, true]));
}

#[test]
fn exec_runs_what_is_under_a_goal_in_order_and_waits_for_what_is_above() {
    let s = Store::temp();
    let outside = add(&s, "must be done first", "", None, &[]);
    let goal = add(&s, "goal", "goal", None, &[]);
    let (m1, m2) = (add(&s, "first milestone", "", Some(goal.id), &[]), add(&s, "second milestone", "", Some(goal.id), &[outside.id]));
    let a = add(&s, "a", "", Some(m1.id), &[]);
    let b = add(&s, "b, in parts", "", Some(m1.id), &[a.id]);
    let (b1, b2) = (add(&s, "b1", "", Some(b.id), &[]), add(&s, "b2", "", Some(b.id), &[]));
    let c = add(&s, "c, under the second milestone", "", Some(m2.id), &[]);
    let mut order = vec![];
    let go = |root: i64, order: &mut Vec<i64>| exec_stream(&s, root, 4, &mut |_| {}, &mut |id| {
        order.push(id);
        stand_in(&s.kh, id, "done")
    }).unwrap();
    // the second milestone waits for a ticket that is not done: nothing under it starts, from either level
    go(m2.id, &mut order);
    assert!(order.is_empty());
    go(goal.id, &mut order);
    assert_eq!(order[0], a.id);
    assert_eq!({ let mut rest = order[1..].to_vec(); rest.sort(); rest }, [b1.id, b2.id]);
    let st = |id: i64| s.task(id).unwrap().status;
    assert_eq!([st(b.id), st(c.id), st(m1.id)], ["todo", "todo", "todo"]); // what holds tickets is closed by hand
    s.claim(outside.id, me()).unwrap();
    s.finish(outside.id, me(), "done", "").unwrap();
    order.clear();
    go(goal.id, &mut order);
    assert_eq!(order, [c.id]);
    assert_eq!(s.events(Some(goal.id), &["exec-settled"], 9).unwrap().len(), 2);
}

#[test]
fn exec_joins_work_that_someone_elses_runner_is_on() {
    let s = Store::temp();
    let m = add(&s, "milestone", "milestone", None, &[]);
    let a = add(&s, "a, started by hand", "", Some(m.id), &[]);
    let b = add(&s, "b, after a", "", Some(m.id), &[a.id]);
    let c = add(&s, "c", "", Some(m.id), &[]);
    let d = add(&s, "d, its runner is dead", "", Some(m.id), &[]);
    s.claim(a.id, me()).unwrap(); // `kfk run`, or another `kfk exec` that outlived its node, has it: a runner that lives
    let mut dead = std::process::Command::new("true").spawn().unwrap();
    dead.wait().unwrap();
    s.claim(d.id, dead.id() as i64).unwrap(); // and this one's runner is gone
    // that other runner gives its verdict after a while
    let (kh, a_id) = (s.kh.clone(), a.id);
    let other = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(2500));
        assert!(Store::open(&kh).unwrap().finish(a_id, me(), "done", "by the other runner").unwrap());
    });
    let began = std::time::Instant::now();
    let mut started = vec![];
    exec_stream(&s, m.id, 4, &mut |_| {}, &mut |id| {
        started.push((id, began.elapsed().as_millis()));
        stand_in(&s.kh, id, "done")
    })
    .unwrap();
    other.join().unwrap();
    // it did not start a twice, and did not end while a was at an agent's hands: it waited, and then ran b
    let at = |id: i64| started.iter().find(|x| x.0 == id).map(|x| x.1);
    assert!(at(a.id).is_none() && at(c.id).unwrap() < 2000 && at(b.id).unwrap() >= 2400, "{started:?}");
    // the task whose runner was dead went back in the queue, and this loop ran it
    assert!(at(d.id).is_some() && s.events(Some(d.id), &["requeued"], 9).unwrap().len() == 1, "{started:?}");
    let st = |id: i64| s.task(id).unwrap().status;
    assert_eq!([st(a.id), st(b.id), st(c.id), st(d.id)], ["done", "done", "done", "done"]);
    assert_eq!(s.task(a.id).unwrap().result, "by the other runner");
}
