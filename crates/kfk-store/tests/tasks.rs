mod common;
use common::*;

#[test]
fn every_ticket_read_at_once_is_what_each_is_when_read_alone() {
    // `all_tasks` reads the columns by position, `task` by name: the same ticket, field for field. Also in a data
    // home whose table got its later columns added one by one, in another order than a new one has them.
    let s = temp();
    s.c.execute_batch("alter table tasks rename to old_tasks; create table tasks(id integer primary key autoincrement, title text not null, parent integer, status text default 'todo', owner text default '', spec text default '', dod text default '', chk text default '', repo text default '', base text default '', class text default 'impl', model text default '', effort text default '', timeout_s integer, max_attempts integer, deps text default '', attempts integer default 0, runner integer, result text default '', created real, updated real); drop table old_tasks;").unwrap();
    let s = Store::open(&s.kh).unwrap(); // the columns that came later are added at the end, as on an old data home
    let g = add(&s, "a goal", "goal", None);
    let m = s.add_task(&Task { kind: "milestone".into(), owner: "o3".into(), deps: "7,8".into(), timeout_s: Some(90), max_attempts: Some(5), model: "opus".into(), effort: "high".into(), base: "main".into(), repo: "/r".into(), tests: "the tests".into(), eval: "the eval".into(), ..t("a milestone", Some(g.id)) }).unwrap();
    let task = add(&s, "a task", "", Some(m));
    s.claim(task.id, 4242).unwrap();
    s.pause(m, How::Finish).unwrap();
    s.set_status(g.id, "done", Some("the result")).unwrap();
    let all = s.all_tasks().unwrap();
    assert_eq!(all.len(), 3);
    for one in &all {
        assert_eq!(format!("{one:?}"), format!("{:?}", s.task(one.id).unwrap()));
    }
    let milestone = &all[1];
    assert_eq!((milestone.label.as_str(), milestone.kind.as_str(), milestone.owner.as_str(), milestone.dep_ids(), milestone.timeout_s, milestone.max_attempts, milestone.paused, milestone.tests.as_str(), milestone.eval.as_str(), milestone.base.as_str()), ("M-1", "milestone", "o3", vec![7, 8], Some(90), Some(5), true, "the tests", "the eval", "main"));
    assert_eq!((all[2].status.as_str(), all[2].runner, all[0].result.as_str()), ("running", Some(4242), "the result"));
}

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
    // what a ticket says of how it stands is set by hand, and taken off with no value; the fields are named to
    // whoever names one that is none
    let notes = |id: i64| s.events(Some(id), &["note"], 10).unwrap().into_iter().map(|e| e.3).collect::<Vec<_>>();
    s.set_field(b, "result", "needs owner: which region?").unwrap();
    assert_eq!(s.task(b).unwrap().result, "needs owner: which region?");
    s.set_field(b, "result", "needs owner: which region?").unwrap();
    s.set_field(b, "result", "").unwrap();
    assert_eq!(s.task(b).unwrap().result, "");
    // what it said before stays in its history: one note for the one time it was changed, none for what was
    // said again or for a ticket that said nothing
    assert_eq!(notes(b), ["its result was set by hand; it had said: needs owner: which region?"]);
    assert!(s.set_field(b, "status", "done").unwrap_err().to_string().ends_with("owner deps parent reviews result)"));
    let tb = s.task(b).unwrap();
    assert_eq!((tb.chk.as_str(), tb.timeout_s, tb.title.as_str(), tb.tests.as_str(), tb.eval.as_str()), ("false", Some(9), "renamed", "it rejects an empty name", "no new dependency"));
    // A timeout and a number of attempts are whole numbers. Anything else is refused and nothing is written: text
    // in those columns is a ticket that no command can read again, nor a list that holds it. No value takes the
    // ticket's own off, so that the setting holds for it again.
    for (key, bad) in [("timeout", "20m"), ("timeout", "1800s"), ("timeout", "9.5"), ("max_attempts", "five"), ("max_attempts", "3 4")] {
        assert_eq!(s.set_field(b, key, bad).unwrap_err().to_string(), format!("{key} is a whole number, or nothing ({key}=) to go by the setting again: not {bad:?}"));
    }
    assert_eq!((s.task(b).unwrap().timeout_s, s.task(b).unwrap().max_attempts, s.tasks(&TaskFilter::default()).unwrap().len()), (Some(9), None, 2));
    s.set_field(b, "max_attempts", " 5 ").unwrap();
    s.set_field(b, "timeout", "").unwrap();
    assert_eq!((s.task(b).unwrap().timeout_s, s.task(b).unwrap().max_attempts), (None, Some(5)));
    s.set_field(b, "max_attempts", "").unwrap();
    s.set_field(b, "timeout", "9").unwrap();
    assert_eq!((s.task(b).unwrap().timeout_s, s.task(b).unwrap().max_attempts), (Some(9), None));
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
    // The result of a ticket that is closed is put right by hand without closing it anew: when it was closed is
    // what "closed since" and the cleanup of its worktree go by. A ticket that is open says when it was last
    // changed, as with every field.
    s.c.execute("update tasks set updated=1000.0 where id in (?1, ?2)", [a, b]).unwrap();
    s.set_field(b, "result", "why, and where").unwrap();
    s.set_field(a, "result", "half done").unwrap();
    assert_eq!((s.task(b).unwrap().result.as_str(), s.task(b).unwrap().updated), ("why, and where", 1000.0));
    assert!(s.task(a).unwrap().updated > 1000.0 && s.task(a).unwrap().status == "todo");
    s.set_field(a, "result", "").unwrap();
    s.set_field(b, "result", "why").unwrap();
    s.set_status(b, "todo", None).unwrap();
    assert_eq!((s.task(b).unwrap().status, s.task(b).unwrap().result), ("todo".to_string(), "why".to_string()));
    s.set_status(a, "cancelled", None).unwrap();
    assert_eq!(s.task(b).unwrap().status, "cancelled");
    assert_eq!(s.events(Some(b), &["failed", "todo"], 10).unwrap().len(), 2);
    assert_eq!(s.events(None, &["add"], 1).unwrap().len(), 1);
}

/// What a ticket asked its owner belongs to the ticket while it is blocked. Reopened or closed by hand, it has the
/// question no more, and its history has it: a ticket that is to do does not look as if it still waited.
#[test]
fn what_a_ticket_asked_its_owner_is_taken_off_once_it_is_blocked_no_more() {
    let s = temp();
    let notes = |id: i64| s.events(Some(id), &["note"], 10).unwrap().into_iter().map(|e| e.3).collect::<Vec<_>>();
    for (status, left) in [("todo", ""), ("done", ""), ("cancelled", ""), ("failed", "")] {
        let t = add(&s, "which region", "", None).id;
        s.set_status(t, "blocked", Some("needs owner: which region?")).unwrap();
        assert!(s.task(t).unwrap().asks_owner() && notes(t).is_empty());
        s.set_status(t, status, None).unwrap();
        assert_eq!((s.task(t).unwrap().status.as_str(), s.task(t).unwrap().result.as_str(), notes(t)), (status, left, vec!["it had asked: needs owner: which region?".to_string()]), "{status}");
    }
    // a result that comes with the new status is the ticket's result, and the question is not noted: it is
    // answered by what is said
    let t = add(&s, "which region", "", None).id;
    s.set_status(t, "blocked", Some("needs owner: which region?")).unwrap();
    s.set_status(t, "done", Some("eu-west, as the owner said")).unwrap();
    assert_eq!((s.task(t).unwrap().result.as_str(), notes(t).len()), ("eu-west, as the owner said", 0));
    // blocked once more without a word, it still asks
    s.set_status(t, "blocked", Some("needs owner: and which zone?")).unwrap();
    s.set_status(t, "blocked", None).unwrap();
    assert_eq!((s.task(t).unwrap().result.as_str(), notes(t).len()), ("needs owner: and which zone?", 0));
    // What was never the owner's stays on the ticket: another reason to be blocked, why it failed, and what a
    // check said when it set the task aside.
    let aside = format!("set aside: {CHECK_UNUSABLE} (exit 69): needs owner: sign in first");
    for (from, said) in [("blocked", "waits for the vendor's answer"), ("failed", "needs owner: the upstream API is gone"), ("blocked", aside.as_str())] {
        let t = add(&s, "another", "", None).id;
        s.set_status(t, from, Some(said)).unwrap();
        s.set_status(t, "todo", None).unwrap();
        assert_eq!((s.task(t).unwrap().result.as_str(), notes(t).len()), (said, 0), "{said}");
    }
}

#[test]
fn a_ticket_waits_for_the_owner_when_a_node_said_so_and_not_when_a_check_did() {
    let t = |status: &str, result: &str| Task { status: status.into(), result: result.into(), ..Default::default() };
    // blocked, and said to need the owner: by a node, or by the owner, in their own words
    for said in ["needs owner: which region?", "Needs owner", "the copy waits; needs owner: may it start?"] {
        assert!(t("blocked", said).asks_owner(), "{said}");
    }
    // not while it is not blocked (a ticket that an older kfk reopened still has the question as its result)
    for status in ["todo", "running", "done", "failed", "cancelled"] {
        assert!(!t(status, "needs owner: which region?").asks_owner(), "{status}");
    }
    // not for any other reason
    assert!(!t("blocked", "no account has headroom").asks_owner() && !t("blocked", "").asks_owner());
    // And not on the word of a check: a task that its check set aside is its orchestrator's, as kfk says it now
    // and as it once did, and whatever the check printed.
    for said in [
        format!("set aside: {CHECK_UNUSABLE} (exit 69): REVIEW SAYS CHANGES"),
        format!("needs owner: {CHECK_UNUSABLE} (exit 69): no licence"),
        format!("set aside: {CHECK_UNUSABLE} (exit 69): needs owner: sign in first"),
    ] {
        assert!(!t("blocked", &said).asks_owner(), "{said}");
    }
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
