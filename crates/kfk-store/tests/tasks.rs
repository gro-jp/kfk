mod common;
use common::*;

#[test]
fn tasks_crud_and_filters() {
    let s = temp();
    let a = s.add_task(&t("holds another", None)).unwrap();
    let b = s.add_task(&Task { deps: "x,77".into(), timeout_s: Some(5), ..t("child", Some(a)) }).unwrap();
    assert!(s.add_task(&Task { class: "odd".into(), ..t("x", None) }).is_err());
    assert!(s.add_task(&t("orphan", Some(99))).is_err());
    assert!(s.task(99).unwrap_err().to_string().starts_with("no ticket"));
    let tb = s.task(b).unwrap();
    assert_eq!((tb.parent, tb.status.as_str(), tb.dep_ids(), tb.timeout_s), (Some(a), "todo", vec![77], Some(5)));
    assert_eq!(s.children(a).unwrap().len(), 1);
    assert_eq!(s.open_children(a).unwrap(), 1);
    assert!(s.busy("o1").unwrap() && !s.busy("o9").unwrap());
    assert_eq!(s.open_counts("o1").unwrap(), (0, 2, 0));
    // What was left open under a ticket that was closed above it no longer counts as open: nothing will run it,
    // so it must not keep its orchestrator up. What an agent is still on counts wherever it is.
    let (shut, top) = (Store::open(&s.kh).unwrap(), s.add_task(&Task { owner: "o7".into(), kind: "milestone".into(), ..t("closed by hand with work left under it", None) }).unwrap());
    let kid = |title: &str, parent: i64, status: &str| {
        let id = shut.add_task(&Task { owner: "o7".into(), ..t(title, Some(parent)) }).unwrap();
        shut.c.execute(&format!("update tasks set status='{status}' where id=?1"), [id]).unwrap();
        id
    };
    let (waiting, split) = (kid("waiting", top, "todo"), kid("split", top, "todo"));
    let _parts = [kid("blocked part", split, "blocked"), kid("running part", split, "running"), kid("waiting part", split, "todo")];
    assert_eq!((s.open_counts("o7").unwrap(), s.busy("o7").unwrap()), ((1, 4, 1), true));
    s.c.execute("update tasks set status='done' where id=?1", [top]).unwrap();
    assert_eq!((s.open_counts("o7").unwrap(), s.busy("o7").unwrap()), ((1, 0, 0), true));
    s.c.execute("update tasks set status='done' where status='running' and owner='o7'", []).unwrap();
    assert_eq!((s.open_counts("o7").unwrap(), s.busy("o7").unwrap()), ((0, 0, 0), false));
    s.c.execute("update tasks set status='todo' where id=?1", [top]).unwrap();
    s.c.execute("update tasks set status='cancelled' where id=?1", [split]).unwrap(); // dropped: what was under it is gone too
    assert_eq!(s.open_counts("o7").unwrap(), (0, 2, 0));
    s.c.execute("update tasks set parent=?1 where id=?2", [waiting, top]).unwrap(); // a loop of parents ends
    assert_eq!(s.open_counts("o7").unwrap(), (0, 2, 0));
    s.c.execute("delete from tasks where owner='o7'", []).unwrap();
    s.set_field(b, "check", "false").unwrap();
    s.set_field(b, "timeout", "9").unwrap();
    s.set_field(b, "title", "renamed").unwrap();
    s.set_field(b, "tests", "it rejects an empty name").unwrap();
    s.set_field(b, "eval", "no new dependency").unwrap();
    assert!(s.set_field(b, "status", "done").is_err());
    assert!(s.set_field(99, "title", "x").is_err());
    let tb = s.task(b).unwrap();
    assert_eq!((tb.chk.as_str(), tb.timeout_s, tb.title.as_str(), tb.tests.as_str(), tb.eval.as_str()), ("false", Some(9), "renamed", "it rejects an empty name", "no new dependency"));
    let f = |f: TaskFilter| s.tasks(&f).unwrap().iter().map(|x| x.id).collect::<Vec<_>>();
    assert_eq!(f(TaskFilter::default()), vec![a, b]);
    assert_eq!(f(TaskFilter { kind: Some("task".into()), ..Default::default() }), vec![a]);
    assert_eq!(f(TaskFilter { kind: Some("sub".into()), ..Default::default() }), vec![b]);
    assert_eq!(f(TaskFilter { parent: Some(a), open: true, limit: 5, ..Default::default() }), vec![b]);
    assert_eq!(f(TaskFilter { owner: Some("zz".into()), ..Default::default() }), Vec::<i64>::new());
    assert_eq!(f(TaskFilter { status: Some("done".into()), ..Default::default() }), Vec::<i64>::new());
    assert_eq!(s.all_tasks().unwrap().len(), 2);
    s.set_status(b, "failed", Some("why")).unwrap();
    assert_eq!(s.task(b).unwrap().result, "why");
    s.set_status(b, "todo", None).unwrap();
    assert_eq!((s.task(b).unwrap().status, s.task(b).unwrap().result), ("todo".to_string(), "why".to_string()));
    s.set_status(a, "cancelled", None).unwrap();
    assert_eq!(s.task(b).unwrap().status, "cancelled");
    assert_eq!(s.events(Some(b), &["failed", "todo"], 10).unwrap().len(), 2);
    assert_eq!(s.events(None, &["add"], 1).unwrap().len(), 1);
}

#[test]
fn what_is_beneath_a_ticket_is_found_at_any_depth() {
    let s = temp();
    let g = add(&s, "goal", "goal", None);
    let m = add(&s, "milestone", "", Some(g.id));
    let (t1, t2) = (add(&s, "task one", "", Some(m.id)), add(&s, "task two", "", Some(m.id)));
    let sub = add(&s, "a part of task one", "", Some(t1.id));
    let other = add(&s, "another goal", "goal", None);
    let ids = |v: Vec<Task>| v.iter().map(|x| x.id).collect::<Vec<_>>();
    assert_eq!(ids(s.descendants(g.id).unwrap()), vec![m.id, t1.id, t2.id, sub.id]);
    assert_eq!(ids(s.descendants(t1.id).unwrap()), vec![sub.id]);
    assert!(s.descendants(other.id).unwrap().is_empty());
    assert_eq!(ids(s.ancestors(sub.id).unwrap()), vec![t1.id, m.id, g.id]);
    assert!(s.ancestors(g.id).unwrap().is_empty());
    assert_eq!((s.open_children(g.id).unwrap(), s.open_children(t1.id).unwrap(), s.open_children(other.id).unwrap()), (4, 1, 0));
    // What was left open under a ticket that was closed between it and the one asked about is nobody's work any
    // more, and does not keep the one above from being closed; what an agent is on counts wherever it is.
    let set = |id: i64, status: &str| s.c.execute(&format!("update tasks set status='{status}' where id=?1"), [id]).unwrap();
    set(t1.id, "done"); // closed by hand, its part left open
    assert_eq!((s.open_children(g.id).unwrap(), s.open_children(m.id).unwrap(), s.open_children(t1.id).unwrap()), (2, 1, 1)); // the milestone and task two; seen from task one, its part is its own
    set(sub.id, "running");
    assert_eq!((s.open_children(g.id).unwrap(), s.open_children(m.id).unwrap()), (3, 2));
    set(sub.id, "blocked");
    set(m.id, "cancelled"); // dropped: what was under it went with it
    assert_eq!((s.open_children(g.id).unwrap(), s.open_children(m.id).unwrap()), (0, 1));
    s.c.execute("update tasks set parent=?1 where id=?2", [sub.id, m.id]).unwrap(); // tickets that hold each other: the count ends
    assert!(s.open_children(g.id).unwrap() <= 4);
    s.c.execute("update tasks set parent=?1 where id=?2", [g.id, m.id]).unwrap();
    for id in [m.id, t1.id, sub.id] {
        set(id, "todo");
    }
    // dropping a goal drops everything still open beneath it, and leaves what was finished or is running
    s.set_status(t2.id, "done", None).unwrap();
    s.claim(sub.id, me()).unwrap();
    s.set_status(g.id, "cancelled", None).unwrap();
    let st = |id: i64| s.task(id).unwrap().status;
    assert_eq!([st(m.id), st(t1.id), st(t2.id), st(sub.id), st(other.id)], ["cancelled", "cancelled", "done", "running", "todo"]);
}
