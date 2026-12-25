mod common;
use common::*;
use kfk_store::How;

/// a ticket under another: a goal or a milestone where `kind` says so, else a task (a sub task under a task) that
/// is whole and waits for `deps`
fn add(s: &Store, kind: &str, title: &str, parent: Option<i64>, deps: &[i64]) -> i64 {
    let whole = if kind.is_empty() { "x" } else { "" };
    let deps = deps.iter().map(|d| d.to_string()).collect::<Vec<_>>().join(",");
    s.add_task(&Task { title: title.into(), kind: kind.into(), parent, spec: whole.into(), dod: whole.into(), chk: whole.into(), class: "impl".into(), deps, ..Default::default() }).unwrap()
}

/// no loop on record is alive
fn none(_: i64, _: Option<i64>) -> bool {
    false
}

/// how a milestone stands, and why each task that is to do beneath it has not begun
fn of(s: &Store, m: i64, alive: &dyn Fn(i64, Option<i64>) -> bool) -> (Stand, Vec<Why>) {
    let all = standing(s, alive).unwrap();
    let x = all.miles.iter().find(|x| x.task.id == m).unwrap_or_else(|| panic!("milestone {m} is not among the open ones"));
    (x.stand, x.todo.clone())
}

#[test]
fn a_task_that_is_to_do_has_not_begun_for_a_reason_that_the_store_knows() {
    let s = Store::temp();
    assert_eq!((standing(&s, &none).unwrap().line(), standing(&s, &none).unwrap().todo_line()), ("open milestones: 0".to_string(), "tasks to do beneath them: 0".to_string()));
    let g = add(&s, "goal", "a goal", None, &[]);
    let m = add(&s, "milestone", "a milestone", Some(g), &[]);
    let free = add(&s, "", "free", Some(m), &[]);
    // It could begin, and nothing runs the milestone: someone has to start a loop.
    assert_eq!(of(&s, m, &none), (Stand::CanStart, vec![Why::NoLoop]));
    // A loop that is alive runs it: on the milestone, or on the goal over it. One whose process is gone does not.
    s.exec_loop_put(m, 4242, Some(7), 0).unwrap();
    assert_eq!(of(&s, m, &|pid, born| (pid, born) == (4242, Some(7))), (Stand::CanStart, vec![Why::Ready]));
    assert_eq!(of(&s, m, &none).1, [Why::NoLoop]);
    s.exec_loop_drop(m).unwrap();
    s.exec_loop_put(g, 4243, None, 0).unwrap();
    assert_eq!(of(&s, m, &|pid, _| pid == 4243).1, [Why::Ready]);
    s.exec_loop_drop(g).unwrap();
    // A task that was split is run as its parts, and a loop on the task runs those.
    let part = add(&s, "", "a part of free", Some(free), &[]);
    assert_eq!(of(&s, m, &none).1, [Why::NoLoop]);
    s.exec_loop_put(free, 4244, None, 0).unwrap();
    assert_eq!(of(&s, m, &|pid, _| pid == 4244).1, [Why::Ready]);
    s.exec_loop_drop(free).unwrap();
    // What waits says for what: a ticket that is to do, one that an agent is on, one that as things are is never
    // done (blocked, failed, cancelled, or gone). Of several it is the worst that is said.
    let after_todo = add(&s, "", "after the part", Some(m), &[part]);
    assert_eq!(of(&s, m, &none), (Stand::CanStart, vec![Why::NoLoop, Why::BehindTodo]));
    s.set_status(part, "running", None).unwrap();
    assert_eq!(of(&s, m, &none), (Stand::AtWork, vec![Why::BehindWork]));
    let (blocked, failed, dropped) = (add(&s, "", "blocked", Some(m), &[]), add(&s, "", "failed", Some(m), &[]), add(&s, "", "dropped", Some(m), &[]));
    s.set_status(blocked, "blocked", Some("it waits")).unwrap();
    s.set_status(failed, "failed", Some("it failed")).unwrap();
    s.set_status(dropped, "cancelled", None).unwrap();
    for (never, title) in [(blocked, "after one that is blocked"), (failed, "after one that failed"), (dropped, "after one that was dropped"), (99_999, "after one that is gone")] {
        let t = add(&s, "", title, Some(m), &[never]);
        assert_eq!(of(&s, m, &none).1.last(), Some(&Why::BehindStuck), "{title}");
        s.set_status(t, "cancelled", None).unwrap();
    }
    let worst = add(&s, "", "after one at work, one to do and one that is blocked", Some(m), &[part, after_todo, blocked]);
    assert_eq!(of(&s, m, &none).1, [Why::BehindWork, Why::BehindStuck]);
    s.set_field(worst, "deps", &format!("{},{}", s.task(part).unwrap().label, s.task(after_todo).unwrap().label)).unwrap();
    assert_eq!(of(&s, m, &none).1, [Why::BehindWork, Why::BehindTodo]);
    // What the milestone itself waits for, every task beneath it waits for: here another milestone, which is open.
    let first = add(&s, "milestone", "comes first", Some(g), &[]);
    let second = add(&s, "milestone", "comes second", Some(g), &[first]);
    add(&s, "", "of the second", Some(second), &[]);
    assert_eq!(of(&s, second, &none), (Stand::Waits, vec![Why::BehindTodo]));
    s.set_status(first, "done", Some("r")).unwrap();
    assert_eq!(of(&s, second, &none), (Stand::CanStart, vec![Why::NoLoop]));
    // A task that is paused says so, whatever else it waits for; and one with no check cannot be run at all.
    s.pause(worst, How::IfIdle).unwrap();
    let bare = s.add_task(&Task { title: "no spec, no check".into(), parent: Some(m), class: "impl".into(), ..Default::default() }).unwrap();
    assert_eq!(of(&s, m, &none).1, [Why::BehindWork, Why::Paused, Why::NotWhole]);
    assert_eq!(s.task(bare).unwrap().status, "todo");
    // In one line, from the reason nearest to beginning to the one furthest from it.
    s.set_status(part, "done", Some("r")).unwrap();
    let ready = add(&s, "", "can start, with a loop", Some(second), &[]);
    s.exec_loop_put(second, 4245, None, 0).unwrap();
    add(&s, "", "behind one that is to do", Some(m), &[after_todo]);
    add(&s, "", "behind what is stuck", Some(m), &[blocked]);
    add(&s, "", "behind work", Some(m), &[ready]);
    s.set_status(ready, "running", None).unwrap();
    let all = standing(&s, &|pid, _| pid == 4245).unwrap();
    assert_eq!(all.by_why(), [(Why::Ready, 1), (Why::NoLoop, 1), (Why::BehindWork, 1), (Why::BehindTodo, 1), (Why::BehindStuck, 1), (Why::Paused, 1), (Why::NotWhole, 1)]);
    assert_eq!(all.todo_line(), "tasks to do beneath them: 7 | 1 can start, and a loop is there to start them | 1 can start, and no loop runs them | 1 wait for a ticket that is at work | 1 wait for a ticket that is to do | 1 wait for a ticket that is blocked, failed or cancelled | 1 paused | 1 without a spec, a definition of done or a check");
}

/// an attempt on record as running for a task, whatever the task's own status says
fn at_work(s: &Store, task: i64) {
    s.c.execute_batch(&format!("insert into runs(task,attempt,slot,model,effort,status,started) values({task},1,0,'opus','high','running',{})", now())).unwrap();
}

/// a ticket last changed at `t`
fn changed(s: &Store, id: i64, t: f64) {
    s.c.execute("update tasks set updated=?1 where id=?2", (t, id)).unwrap();
}

#[test]
fn an_open_milestone_stands_by_what_is_beneath_it() {
    let s = Store::temp();
    let mile = |title: &str| add(&s, "milestone", title, None, &[]);
    let task = |m: i64, status: &str| {
        let t = add(&s, "", "a task", Some(m), &[]);
        if status != "todo" {
            s.set_status(t, status, Some("said")).unwrap();
        }
        t
    };
    // An agent is on a task beneath it: by the task's status, or by an attempt on record.
    let (work, by_record) = (mile("at work"), mile("at work by the record"));
    task(work, "running");
    at_work(&s, task(by_record, "todo"));
    // It is paused, or what is to do beneath it is; an agent that still works under a pause is at work.
    let (paused, held, pausing) = (mile("paused"), mile("its task is paused"), mile("paused, and an attempt runs to its end"));
    task(paused, "todo");
    s.pause(paused, How::IfIdle).unwrap();
    s.pause(task(held, "todo"), How::IfIdle).unwrap();
    task(held, "blocked");
    task(pausing, "running");
    s.pause(pausing, How::Finish).unwrap();
    // A task can start: also where the milestone itself was blocked, and where other tasks beneath it wait.
    let (start, asked) = (mile("can start"), mile("blocked itself, with a task that can start"));
    let first = task(start, "todo");
    add(&s, "", "after the first", Some(start), &[first]);
    task(asked, "todo");
    s.set_status(asked, "blocked", Some("needs owner: which of the two")).unwrap();
    // It was set aside itself, and nothing beneath it can start: its own word comes before what is beneath it.
    let (aside, failed) = (mile("blocked itself"), mile("failed itself"));
    task(aside, "done");
    s.set_status(aside, "blocked", Some("needs owner: the merge")).unwrap();
    s.set_status(failed, "failed", Some("it cannot be done so")).unwrap();
    // Nothing is beneath it yet. One that waits for another ticket (itself, or a goal over it does) is not there
    // to be cut yet: its turn has not come; and behind a ticket that failed it does not come as things are.
    let uncut = mile("not cut yet");
    let (turn, under, never) = (add(&s, "milestone", "after the one that can start", None, &[start]), add(&s, "milestone", "under a goal that waits", Some(add(&s, "goal", "after the one at work", None, &[work])), &[]), add(&s, "milestone", "after the one that failed", None, &[failed]));
    // What is to do waits for a ticket that can still be done, though another task beneath it is blocked.
    let waits = mile("waits");
    add(&s, "", "after a task of another milestone", Some(waits), &[first]);
    task(waits, "blocked");
    // What is open is blocked or failed, or waits behind that.
    let (stuck, behind, bare) = (mile("a task failed"), mile("a task waits behind a blocked one"), mile("a task has no check"));
    task(stuck, "failed");
    task(stuck, "done");
    let b = task(behind, "blocked");
    add(&s, "", "after the blocked one", Some(behind), &[b]);
    s.add_task(&Task { title: "no check".into(), parent: Some(bare), class: "impl".into(), ..Default::default() }).unwrap();
    // Nothing is left to run or to mend: every task is closed; or one waits only to be closed itself, its parts
    // being done; and a part that is blocked beneath a task that was closed over it is nobody's work any more.
    let (finished, parts, over) = (mile("every task is closed"), mile("a task whose parts are done"), mile("a blocked part under a closed task"));
    task(finished, "done");
    task(finished, "cancelled");
    let whole = task(parts, "todo");
    s.set_status(add(&s, "", "its part", Some(whole), &[]), "done", Some("r")).unwrap();
    let closed = task(over, "todo");
    s.set_status(add(&s, "", "its part", Some(closed), &[]), "blocked", Some("x")).unwrap();
    s.set_status(closed, "done", Some("r")).unwrap();
    // A milestone that is closed is not among them.
    s.set_status(mile("done"), "done", Some("r")).unwrap();
    s.set_status(mile("dropped"), "cancelled", None).unwrap();
    let all = standing(&s, &none).unwrap();
    let stand = |m: i64| all.miles.iter().find(|x| x.task.id == m).map(|x| x.stand);
    assert_eq!([work, by_record, pausing].map(stand), [Some(Stand::AtWork); 3]);
    assert_eq!([paused, held].map(stand), [Some(Stand::Paused); 2]);
    assert_eq!([start, asked].map(stand), [Some(Stand::CanStart); 2]);
    assert_eq!([aside, failed].map(stand), [Some(Stand::SetAside); 2]);
    assert_eq!((stand(uncut), stand(waits)), (Some(Stand::NotCut), Some(Stand::Waits)));
    assert_eq!([turn, under].map(stand), [Some(Stand::Waits); 2]);
    assert_eq!([stuck, behind, bare, never].map(stand), [Some(Stand::Stuck); 4]);
    assert_eq!([finished, parts, over].map(stand), [Some(Stand::Finished); 3]);
    assert_eq!(all.miles.len(), 20);
    assert_eq!(all.line(), "open milestones: 20 | 3 at work | 2 with a task that can start | 3 waiting for another ticket | 2 paused | 2 blocked or failed themselves | 4 with only blocked or failed work left | 3 finished beneath and not closed | 1 not cut into tasks yet");
    // How long it has stood still is counted from the last change of it or of a ticket beneath it, and of those
    // that stand one way the one that has stood still the longest comes first.
    for (m, t) in [(finished, 500.0), (parts, 100.0), (over, 300.0)] {
        for k in s.descendants(m).unwrap() {
            changed(&s, k.id, t - 50.0);
        }
        changed(&s, m, t);
    }
    changed(&s, whole, 900.0);
    let all = standing(&s, &none).unwrap();
    let last = all.by_stand().into_iter().find(|(st, _)| *st == Stand::Finished).unwrap().1;
    assert_eq!(last.iter().map(|x| (x.task.id, x.still)).collect::<Vec<_>>(), [(over, 300.0), (finished, 500.0), (parts, 900.0)]);
    assert_eq!(all.by_stand().iter().map(|(st, v)| (*st, v.len())).collect::<Vec<_>>(), [(Stand::AtWork, 3), (Stand::CanStart, 2), (Stand::Waits, 3), (Stand::Paused, 2), (Stand::SetAside, 2), (Stand::Stuck, 4), (Stand::Finished, 3), (Stand::NotCut, 1)]);
}
