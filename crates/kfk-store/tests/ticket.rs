mod common;
use common::*;

#[test]
fn a_kind_follows_the_parent_and_the_levels_are_enforced() {
    for (asked, parent, kind) in [("", None, "task"), ("goal", None, "goal"), ("milestone", None, "milestone"), ("task", None, "task"), ("", Some("goal"), "milestone"), ("milestone", Some("goal"), "milestone"),
        ("", Some("milestone"), "task"), ("task", Some("milestone"), "task"), ("", Some("task"), "sub"), ("sub", Some("task"), "sub")] {
        assert_eq!(kind_for(asked, parent).unwrap(), kind, "{asked:?} under {parent:?}");
    }
    let no = |asked: &str, parent: Option<&str>| kind_for(asked, parent).unwrap_err().to_string();
    assert!(no("", Some("sub")).starts_with("a ticket cannot go under a sub task: a goal holds milestones"));
    assert!(no("goal", Some("goal")).starts_with("a goal cannot go under a goal"));
    assert!(no("sub", None).starts_with("a sub task cannot go on its own"));
    assert!(no("task", Some("goal")).starts_with("a task cannot go under a goal"));
    assert!(no("milestone", Some("milestone")).starts_with("a milestone cannot go under a milestone"));
    assert_eq!(no("epic", None), "kind is one of goal, milestone, task, sub (got \"epic\")");
    assert_eq!(KINDS.map(kind_name), ["goal", "milestone", "task", "sub task"]);
}

#[test]
fn what_someone_types_is_read_as_a_label() {
    for (typed, label) in [("G-3", "G-3"), ("g3", "G-3"), ("M-5", "M-5"), ("m5", "M-5"), ("T-7", "T-7"), ("T7", "T-7"), ("t7", "T-7"), ("7", "T-7"), (" 7 ", "T-7"), ("T-007", "T-7"), ("T-7.2", "T-7.2"), ("7.2", "T-7.2"), ("t7.02.3", "T-7.2.3")] {
        assert_eq!(canon(typed).as_deref(), Some(label), "{typed:?}");
    }
    for typed in ["", " ", "T", "T-", "G-1.2", "M-1.1", "x7", "7.", ".7", "7..2", "T--7", "7a", "+7", "é7", "T-7 2"] {
        assert_eq!(canon(typed), None, "{typed:?}");
    }
}

#[test]
fn tickets_are_numbered_within_their_kind_and_found_by_label() {
    let s = temp();
    let (g1, g2) = (add(&s, "a website", "goal", None), add(&s, "release", "goal", None));
    let m1 = add(&s, "deployed", "", Some(g1.id));
    let m2 = add(&s, "a milestone with no goal", "milestone", None);
    let t1 = add(&s, "login screen", "", Some(m1.id));
    let t2 = add(&s, "a task on its own", "", None);
    let (s1, s2) = (add(&s, "first part", "", Some(t1.id)), add(&s, "second part", "sub", Some(t1.id)));
    let s3 = add(&s, "part of the other task", "", Some(t2.id));
    let labels: Vec<&str> = [&g1, &g2, &m1, &m2, &t1, &t2, &s1, &s2, &s3].iter().map(|x| x.label.as_str()).collect();
    assert_eq!(labels, ["G-1", "G-2", "M-1", "M-2", "T-1", "T-2", "T-1.1", "T-1.2", "T-2.1"]);
    assert_eq!([&g1, &m2, &t2, &s2].map(|x| (x.kind.as_str(), x.num, x.kind_name())), [("goal", 1, "goal"), ("milestone", 2, "milestone"), ("task", 2, "task"), ("sub", 2, "sub task")]);
    assert_eq!((s2.slug(), s2.env_id(), t1.slug(), t1.env_id(), m1.slug(), m1.env_id()), ("T1.2".to_string(), "1.2", "T1".to_string(), "1", "M1".to_string(), "M-1"));
    for (typed, id) in [("G-2", g2.id), ("m1", m1.id), ("1", t1.id), ("T2", t2.id), ("t-1.2", s2.id), ("2.1", s3.id)] {
        assert_eq!(s.find(typed).unwrap().id, id, "{typed}");
    }
    assert_eq!(s.find("T-9").unwrap_err().to_string(), "no ticket T-9");
    assert!(s.find("nine").unwrap_err().to_string().starts_with("no ticket \"nine\": a ticket is written G-1"));
    // the levels hold: nothing goes under a sub task, and a goal is always on top
    assert!(s.add_task(&t("too deep", Some(s1.id))).is_err());
    assert!(s.add_task(&Task { kind: "goal".into(), ..t("a goal in a goal", Some(g1.id)) }).is_err());
    // two processes adding at once take turns and get different numbers
    let other = Store::open(&s.kh).unwrap();
    assert_eq!((add(&other, "x", "", Some(m1.id)).label, add(&s, "y", "", Some(m1.id)).label), ("T-3".to_string(), "T-4".to_string()));
}

/// a ticket as a release before the levels wrote it: no kind, no label; `owner` is the orchestrator a stream was given
fn old(s: &Store, id: i64, parent: Option<i64>, owner: &str) {
    s.c.execute("insert into tasks(id,parent,owner,title,created,updated) values(?1,?2,?3,?4,1.0,1.0)", rusqlite::params![id, parent, owner, format!("old {id}")]).unwrap();
}

#[test]
fn tickets_from_before_the_levels_are_adopted_once() {
    let s = temp();
    old(&s, 1, None, "o1"); // a stream ...
    old(&s, 2, Some(1), "o1"); // ... and its two tasks
    old(&s, 3, Some(1), "o1");
    old(&s, 4, None, "o2"); // a stream not yet cut into tasks
    old(&s, 5, None, "o1"); // a task with an owner that someone ran directly
    s.c.execute("insert into runs(task,attempt,status) values(5,1,'pass')", []).unwrap();
    old(&s, 6, Some(2), "o1"); // a task under a task
    old(&s, 7, Some(99), ""); // its parent is gone
    old(&s, 8, None, ""); // a task added by hand and never run: nobody owns it and it holds nothing
    let s = Store::open(&s.kh).unwrap();
    let got: Vec<(String, String, String)> = s.all_tasks().unwrap().into_iter().map(|t| (t.label, t.kind, t.old)).collect();
    let want = [("M-1", "milestone", "T-1"), ("T-2", "task", ""), ("T-3", "task", ""), ("M-2", "milestone", "T-4"), ("T-5", "task", ""), ("T-2.1", "sub", "T-6"), ("T-7", "task", ""), ("T-8", "task", "")];
    assert_eq!(got, want.map(|(l, k, o)| (l.to_string(), k.to_string(), o.to_string())));
    // what a node still calls T1 or T4 is found; a task keeps its number, so its branch keeps its name
    assert_eq!([s.find("T1").unwrap().label, s.find("4").unwrap().label, s.find("T-6").unwrap().label, s.find("T2").unwrap().slug()], ["M-1", "M-2", "T-2.1", "T2"]);
    // a hand-made task can be run as before, and a ticket whose parent is gone simply has nothing above it
    s.c.execute("update tasks set spec='s', dod='d', chk='true' where id=8", []).unwrap();
    assert!(s.claim(8, me()).unwrap());
    assert!(s.ancestors(7).unwrap().is_empty());
    add(&s, "a part of the orphan", "", Some(7));
    // new tickets count on: no task is ever given a number that was once written T<n>
    assert_eq!((add(&s, "next task", "", Some(1)).label, add(&s, "next milestone", "milestone", None).label, add(&s, "first goal", "goal", None).label), ("T-9".to_string(), "M-3".to_string(), "G-1".to_string()));
    // opening again changes nothing
    let again = Store::open(&s.kh).unwrap();
    assert_eq!(again.all_tasks().unwrap().iter().map(|t| t.label.clone()).collect::<Vec<_>>(), ["M-1", "T-2", "T-3", "M-2", "T-5", "T-2.1", "T-7", "T-8", "T-7.1", "T-9", "M-3", "G-1"]);
    // a release from before, still running somewhere, adds tickets after the adoption: they are adopted too
    let goal = again.find("G-1").unwrap().id;
    old(&again, 20, Some(goal), "o1"); // under a goal: a milestone
    again.c.execute("update tasks set num=30, label='T-30' where label='T-9'", []).unwrap();
    old(&again, 30, Some(1), "o1"); // its key is already a task's number: it gets the next one and remembers its own
    let late = Store::open(&s.kh).unwrap();
    assert_eq!([late.task(20).unwrap().label, late.task(30).unwrap().label, late.task(30).unwrap().old], ["M-4", "T-31", "T-30"]);
    assert_eq!(late.find("T-30").unwrap().title, "next task");
}

#[test]
fn dependencies_and_parents_are_written_as_labels_and_checked() {
    let s = temp();
    let g = add(&s, "goal", "goal", None);
    let m = add(&s, "milestone", "milestone", None);
    let (a, b, c) = (add(&s, "a", "", Some(m.id)), add(&s, "b", "", Some(m.id)), add(&s, "c on its own", "", None));
    let part = add(&s, "a part of a", "", Some(a.id));
    s.set_field(b.id, "deps", "T-1, t3 ").unwrap();
    assert_eq!(s.task(b.id).unwrap().dep_ids(), vec![a.id, c.id]);
    s.set_field(b.id, "deps", "").unwrap();
    assert!(s.task(b.id).unwrap().dep_ids().is_empty());
    assert_eq!(s.set_field(b.id, "deps", "T-99").unwrap_err().to_string(), "no ticket T-99");
    // a ticket cannot wait for itself, for what holds it or for what it holds
    for (id, dep) in [(a.id, "T-1"), (part.id, "T-1"), (part.id, "M-1"), (a.id, "T-1.1"), (m.id, "T-1.1")] {
        assert!(s.set_field(id, "deps", dep).unwrap_err().to_string().starts_with("a ticket cannot depend on itself"), "{dep}");
    }
    assert!(s.add_task(&Task { deps: m.id.to_string(), ..t("waits for its own milestone", Some(a.id)) }).is_err());
    // a milestone moves under a goal and a task under a milestone; nothing else moves
    s.set_field(m.id, "parent", "G-1").unwrap();
    s.set_field(c.id, "parent", "m1").unwrap();
    assert_eq!((s.task(m.id).unwrap().parent, s.task(c.id).unwrap().parent), (Some(g.id), Some(m.id)));
    for (id, to) in [(c.id, "G-1"), (part.id, "T-2"), (g.id, "G-1"), (m.id, "T-1")] {
        assert!(s.set_field(id, "parent", to).unwrap_err().to_string().contains("cannot"), "{to}");
    }
    assert!(s.set_field(c.id, "parent", "M-9").is_err());
    // a move must not leave a ticket waiting for one it is now under, nor a ticket above waiting for what it now holds
    let (g2, m2) = (add(&s, "another goal", "goal", None), add(&s, "another milestone", "milestone", None));
    let lone = add(&s, "a task on its own", "", None);
    s.set_field(lone.id, "deps", "M-2").unwrap(); // fine while they are apart ...
    assert!(s.set_field(lone.id, "parent", "M-2").unwrap_err().to_string().contains("would then wait for a ticket it is under"));
    s.set_field(lone.id, "deps", "").unwrap();
    s.set_field(g2.id, "deps", &lone.label).unwrap(); // ... and the other way round: the goal waits for the task
    s.set_field(lone.id, "parent", "M-2").unwrap();
    assert!(s.set_field(m2.id, "parent", "G-2").unwrap_err().to_string().contains("would then wait"));
    s.set_field(g2.id, "deps", "").unwrap();
    s.set_field(m2.id, "parent", "G-2").unwrap();
}

#[test]
fn only_a_task_or_sub_task_with_nothing_beneath_it_is_run() {
    let s = temp();
    let g = add(&s, "goal", "goal", None);
    let m = add(&s, "milestone", "", Some(g.id));
    let task = add(&s, "task", "", Some(m.id));
    for id in [g.id, m.id] {
        assert!(s.claim(id, me()).unwrap_err().to_string().contains("agents run tasks and sub tasks"));
    }
    // a task being run cannot be split; a failed one can, and goes back to todo so its parts show
    assert!(s.claim(task.id, me()).unwrap());
    assert!(s.add_task(&t("too early", Some(task.id))).unwrap_err().to_string().starts_with("T-1 is being run by an agent now"));
    s.finish(task.id, me(), "failed", "check still failing").unwrap();
    let part = add(&s, "a smaller part", "", Some(task.id));
    assert_eq!((s.task(task.id).unwrap().status.as_str(), part.label.as_str()), ("todo", "T-1.1"));
    assert!(s.claim(task.id, me()).unwrap_err().to_string().contains("kfk exec T-1"));
    assert!(s.claim(part.id, me()).unwrap());
    // a blocked task is split the same way; a done one keeps its state
    let (blocked, done) = (add(&s, "blocked", "", Some(m.id)), add(&s, "done", "", Some(m.id)));
    s.set_status(blocked.id, "blocked", None).unwrap();
    s.set_status(done.id, "done", None).unwrap();
    add(&s, "x", "", Some(blocked.id));
    add(&s, "y", "", Some(done.id));
    assert_eq!([s.task(blocked.id).unwrap().status, s.task(done.id).unwrap().status], ["todo", "done"]);
}
