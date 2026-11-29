mod common;
use common::*;
use std::os::unix::process::CommandExt;
use std::process::Command;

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
        leaves(&s.descendants(root.id).unwrap(), &above).into_iter().map(|(t, deps)| (t.label.clone(), deps)).collect()
    };
    // from the goal: the milestone's dependency gates every task under it; a task that holds parts is not run itself
    assert_eq!(wants(&goal), [("T-2".to_string(), vec![outside.id]), ("T-3.1".to_string(), vec![a.id, outside.id]), ("T-3.2".to_string(), vec![b1.id, a.id, outside.id])]);
    // from the milestone, or from the split task: the tickets above still count
    assert_eq!(wants(&m), wants(&goal));
    assert_eq!(wants(&b), [("T-3.1".to_string(), vec![a.id, outside.id]), ("T-3.2".to_string(), vec![b1.id, a.id, outside.id])]);
    assert!(wants(&empty).is_empty() && wants(&a).is_empty());
    let _ = (d1, c1);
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
    let other = Store::open(&s.kh).unwrap();
    let mut order = vec![];
    let go = |root: i64, order: &mut Vec<i64>| exec_stream(&s, root, 4, &mut |id| {
        order.push(id);
        other.finish(id, "done", "").unwrap();
        Ok(Command::new("true").spawn()?)
    }).unwrap();
    // the second milestone waits for a ticket that is not done: nothing under it starts, from either level
    go(m2.id, &mut order);
    assert!(order.is_empty());
    go(goal.id, &mut order);
    assert_eq!(order[0], a.id);
    assert_eq!({ let mut rest = order[1..].to_vec(); rest.sort(); rest }, [b1.id, b2.id]);
    let st = |id: i64| s.task(id).unwrap().status;
    assert_eq!([st(b.id), st(c.id), st(m1.id)], ["todo", "todo", "todo"]); // what holds tickets is closed by hand
    s.claim(outside.id).unwrap();
    s.finish(outside.id, "done", "").unwrap();
    order.clear();
    go(goal.id, &mut order);
    assert_eq!(order, [c.id]);
    assert_eq!(s.events(Some(goal.id), &["exec-settled"], 9).unwrap().len(), 2);
}

#[test]
fn exec_waits_for_a_task_started_elsewhere_and_takes_back_one_whose_runner_died() {
    let s = Store::temp();
    let m = add(&s, "milestone", "milestone", None, &[]);
    let a = add(&s, "a, started by hand", "", Some(m.id), &[]);
    let b = add(&s, "b, after a", "", Some(m.id), &[a.id]);
    // a is run by someone else, whose runner is alive (this process)
    s.claim(a.id).unwrap();
    s.set_runner(a.id, std::process::id() as i64).unwrap();
    let kh = s.kh.clone();
    let elsewhere = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(1200));
        Store::open(&kh).unwrap().finish(a.id, "done", "").unwrap();
    });
    let other = Store::open(&s.kh).unwrap();
    let mut started = vec![];
    exec_stream(&s, m.id, 2, &mut |id| {
        started.push((id, other.task(a.id).unwrap().status));
        other.finish(id, "done", "").unwrap();
        Ok(Command::new("true").spawn()?)
    })
    .unwrap();
    elsewhere.join().unwrap();
    assert_eq!(started, [(b.id, "done".to_string())]); // b started only once a had settled
    // c was claimed by a runner that died, and its agent is still alive: the task comes back and the agent is stopped
    let c = add(&s, "c, orphaned", "", Some(m.id), &[]);
    s.claim(c.id).unwrap();
    s.set_runner(c.id, 0).unwrap(); // no such process
    let kfk_store::Gate::Started { run, .. } = s.begin_run(c.id, 1, "sonnet", "medium", &[]).unwrap() else { panic!() };
    let mut agent = Command::new("sleep").arg("30").process_group(0).spawn().unwrap();
    s.run_pid(run, agent.id() as i64).unwrap();
    let mut started = vec![];
    exec_stream(&s, m.id, 2, &mut |id| {
        started.push(id);
        other.finish(id, "done", "").unwrap();
        Ok(Command::new("true").spawn()?)
    })
    .unwrap();
    assert_eq!(started, [c.id]);
    assert!(!agent.wait().unwrap().success()); // stopped by a signal
    assert_eq!(s.runs_of(c.id).unwrap()[0].status, "lost");
}
