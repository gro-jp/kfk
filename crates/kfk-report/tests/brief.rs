use kfk_report::*;
use kfk_store::{Store, Task};

/// a ticket of a kind, owned by `owner`
fn ticket(s: &Store, kind: &str, title: &str, parent: Option<i64>, owner: &str) -> Task {
    let id = s.add_task(&Task { title: title.into(), kind: kind.into(), parent, spec: "s".into(), dod: "d".into(), chk: "true".into(), class: "impl".into(), owner: owner.into(), ..Default::default() }).unwrap();
    s.task(id).unwrap()
}
/// where a ticket stands, set as it is: these pages read the store, they do not run anything
fn at(s: &Store, t: &Task, status: &str, result: &str) {
    s.c.execute("update tasks set status=?1, result=?2 where id=?3", (status, result, t.id)).unwrap();
}
fn node(s: &Store, name: &str, up: bool) {
    s.put_seat(name, if name == "cos" { "cos" } else { "orch" }, "opus", "high").unwrap();
    s.seat_started(name, &format!("sid-{name}"), 1).unwrap();
    s.seat_state(name, if up { "up" } else { "stopped" }).unwrap();
}
fn page(s: &Store, name: &str) -> String {
    brief(s, &s.seat(name).unwrap().unwrap(), kfk_util::now()).unwrap()
}

#[test]
fn an_orchestrator_is_shown_its_open_milestones_with_what_runs_what_is_blocked_and_what_failed() {
    let s = Store::temp();
    node(&s, "o1", true);
    // a seat with nothing: the page says so, and what to do
    let empty = page(&s, "o1");
    assert!(empty.starts_with("kfk brief for o1 (orchestrator), 20") && empty.contains("\nNo hand-off is on record for this seat.\n") && empty.contains("\nyou own no open milestone\nnext: for each milestone"), "{empty}");
    let m = ticket(&s, "milestone", &format!("the first milestone, with a title that is a good deal longer than seventy characters {}", "x".repeat(30)), None, "o1");
    let tasks: Vec<Task> = (1..=9).map(|i| ticket(&s, "task", &format!("task {i}"), Some(m.id), "o1")).collect();
    at(&s, &tasks[0], "running", "");
    at(&s, &tasks[1], "running", "");
    for t in &tasks[2..6] {
        at(&s, t, "blocked", &format!("needs owner: the answer to question {}\nand a second line", t.label));
    }
    at(&s, &tasks[6], "failed", "its check failed three times");
    at(&s, &tasks[7], "done", "");
    s.event(Some(m.id), "note", "integrate on the branch release/2");
    s.c.execute("update tasks set paused=1 where id=?1", [m.id]).unwrap();
    let empty_one = ticket(&s, "milestone", "nothing cut yet", None, "o1");
    at(&s, &empty_one, "blocked", "needs owner: which region?");
    let loose = ticket(&s, "task", "a task on its own", None, "o1");
    ticket(&s, "milestone", "another orchestrator's", None, "o2");
    let p = page(&s, "o1");
    assert!(p.contains("\nyour open milestones (2):\n"), "{p}");
    // the milestone: where it stands, its title cut, and beneath it
    assert!(p.contains(&format!("\n{} todo (paused) | 9 below: 2 running, 1 todo, 4 blocked, 1 failed, 1 done | {}...\n", m.label, m.title.chars().take(70).collect::<String>())), "{p}");
    assert!(p.contains(&format!("\n    running: {}, {}\n", tasks[0].label, tasks[1].label)), "{p}");
    // the three newest that are blocked, each on one line, and how to see the rest
    assert!(p.contains(&format!("\n    blocked {}: needs owner: the answer to question {} and a second line\n", tasks[5].label, tasks[5].label)) && !p.contains(&format!("blocked {}:", tasks[2].label)), "{p}");
    assert!(p.contains(&format!("\n    and 1 more blocked: kfk task ls --parent {} --status blocked\n", m.label)), "{p}");
    assert!(p.contains(&format!("\n    failed {}: its check failed three times\n", tasks[6].label)) && !p.contains("more failed"), "{p}");
    assert!(p.contains("\n    note by owner, 0s ago: integrate on the branch release/2\n"), "{p}");
    // a milestone that is blocked itself says why, and one with nothing beneath it says so
    assert!(p.contains(&format!("\n{} blocked | nothing below it yet | nothing cut yet\n    blocked: needs owner: which region?\n", empty_one.label)), "{p}");
    // what it owns beside them, and nothing of another orchestrator's
    assert!(p.contains(&format!("\nopen tickets of yours under none of them: {}\n", loose.label)) && !p.contains("another orchestrator's"), "{p}");
    // more of those than the page names
    for i in 0..31 {
        ticket(&s, "task", &format!("on its own {i}"), None, "o1");
    }
    assert!(page(&s, "o1").contains(" and 2 more (kfk task ls --owner o1 --open)\n"));
    // a milestone with a branch on record says which, and which tasks may not be on it: those done since, and no review
    let whole = ticket(&s, "milestone", "integrated, not closed", None, "o1");
    s.landing_put(&kfk_store::Landing { task: whole.id, repo: "/code/app/.git".into(), top: "/code/app".into(), branch: "feat/x".into(), sha: "3f2a91c0aa".into(), at: kfk_util::now() - 3600.0 }).unwrap();
    assert!(page(&s, "o1").contains("\n    branch on record: feat/x at 3f2a91c in /code/app, 1h ago\n"), "{}", page(&s, "o1"));
    let (late, review) = (ticket(&s, "task", "a mend", Some(whole.id), "o1"), ticket(&s, "task", "a review", Some(whole.id), "o1"));
    s.c.execute("update tasks set reviews=?1 where id=?2", (late.id, review.id)).unwrap();
    [&late, &review].iter().for_each(|t| at(&s, t, "done", ""));
    assert!(page(&s, "o1").contains(&format!("\n    branch on record: feat/x at 3f2a91c in /code/app, 1h ago; done or changed since: {}\n", late.label)), "{}", page(&s, "o1"));
}

#[test]
fn cos_is_shown_the_goals_the_milestones_what_closed_what_waits_for_the_owner_and_the_orchestrators() {
    let s = Store::temp();
    node(&s, "cos", true);
    let none = page(&s, "cos");
    assert!(none.starts_with("kfk brief for cos (chief of staff), 20") && none.contains("\nopen goals and their open milestones (0 and 0):\norchestrators: none yet\nnext: what closed"), "{none}");
    assert!(!none.contains("blocked tickets:") && !none.contains("milestones closed"), "{none}");
    node(&s, "o1", true);
    node(&s, "o2", false);
    let g = ticket(&s, "goal", "ship the importer", None, "cos");
    let m1 = ticket(&s, "milestone", "parse the files", Some(g.id), "o1");
    let m2 = ticket(&s, "milestone", "load them", Some(g.id), "o2");
    let m3 = ticket(&s, "milestone", "nobody has it", Some(g.id), "");
    let t = ticket(&s, "task", "the parser", Some(m1.id), "o1");
    at(&s, &t, "blocked", "needs owner: which encoding do the files have?");
    let other = ticket(&s, "task", "the loader", Some(m2.id), "o2");
    // (set aside by its check: blocked, and its orchestrator's, though kfk once wrote on such a task that it needs
    // the owner)
    at(&s, &other, "blocked", "needs owner: its check says what it needs is not there (exit 69): no licence");
    let bare = ticket(&s, "goal", "write the manual", None, "cos");
    at(&s, &bare, "blocked", "needs owner: for whom?");
    s.c.execute("update tasks set paused=1 where id=?1", [bare.id]).unwrap();
    let done_goal = ticket(&s, "goal", "a goal that is done", None, "cos");
    let left = ticket(&s, "milestone", "left open under a closed goal", Some(done_goal.id), "o1");
    s.set_status(done_goal.id, "done", None).unwrap();
    let closed = ticket(&s, "milestone", "the schema", Some(g.id), "o1");
    s.set_status(closed.id, "done", Some("on the branch kfk/schema")).unwrap();
    let failed = ticket(&s, "milestone", "the old loader", Some(g.id), "");
    s.set_status(failed.id, "failed", None).unwrap();
    let p = page(&s, "cos");
    assert!(p.contains("\nopen goals and their open milestones (2 and 4):\n"), "{p}");
    assert!(p.contains(&format!("\n{} todo | ship the importer\n  {} o1 todo | 1 below: 1 blocked | parse the files\n", g.label, m1.label)), "{p}");
    assert!(p.contains(&format!("\n      blocked {}: needs owner: which encoding do the files have?\n", t.label)), "{p}");
    // whose node is not running, and whose milestone has no orchestrator (what is left open under a closed goal is
    // nobody's work: it is not counted for its orchestrator below)
    assert!(p.contains(&format!("\n  {} o2 (not running) todo | 1 below: 1 blocked | load them\n", m2.label)) && p.contains(&format!("\n  {} (no orchestrator) todo | nothing below it yet | nobody has it\n", m3.label)), "{p}");
    // a goal that is blocked says why; one with no open milestone says so
    assert!(p.contains(&format!("\n{} blocked (paused) | write the manual\n    blocked: needs owner: for whom?\n  no open milestone under it\n", bare.label)), "{p}");
    assert!(p.contains(&format!("\nopen milestones under no open goal:\n  {} o1 todo | nothing below it yet | left open under a closed goal\n", left.label)), "{p}");
    // what closed since the session before: nothing is on record of it here, so the last twelve hours
    assert!(p.contains("\nmilestones closed in the last 12h (since "), "{p}");
    assert!(p.contains(&format!("\n  {} failed (-, 0s ago)\n  {} done (o1, 0s ago): on the branch kfk/schema\n", failed.label, closed.label)), "{p}");
    // what is blocked, and what of it waits for the owner, the newest first
    assert!(p.contains(&format!("\nblocked tickets: 3, 2 of them waiting for the owner (kfk task ls --status blocked); the newest of those:\n  {} (cos): needs owner: for whom?\n  {} (o1): needs owner: which encoding do the files have?\n", bare.label, t.label)), "{p}");
    assert!(p.contains("\norchestrators: o1 up (0 running, 1 todo, 1 blocked); o2 not running (0 running, 1 todo, 1 blocked)\nnext: what closed is the owner's to hear of"), "{p}");
    // blocked tickets none of which waits for the owner
    at(&s, &t, "blocked", "its check cannot run here");
    at(&s, &bare, "todo", "");
    assert!(page(&s, "cos").contains("\nblocked tickets: 2, 0 of them waiting for the owner (kfk task ls --status blocked)\norchestrators:"));
}

#[test]
fn what_the_session_before_left_comes_first_and_what_it_said_after_it() {
    let s = Store::temp();
    node(&s, "cos", true);
    // it said something and wrote no hand-off: a session that ended with no time to write
    s.seat_said("cos", "Waiting for M-4\nfrom o2.").unwrap();
    let p = page(&s, "cos");
    assert!(p.contains("\nNo hand-off is on record for this seat.\nthe last thing it said, 0s ago: Waiting for M-4 from o2.\n\nopen goals"), "{p}");
    // with what it was told before that
    s.seat_told("cos", "o2: M-4 is\nblocked on T-9").unwrap();
    s.c.execute("update seats set told_at=said_at-30 where seat='cos'", []).unwrap();
    let p = page(&s, "cos");
    assert!(p.contains("\nthe last thing it was told, 30s ago: o2: M-4 is blocked on T-9\nthe last thing it said, 0s ago: Waiting for M-4 from o2.\n\nopen goals"), "{p}");
    // a hand-off after that: the hand-off as it was written, and not what was told and said before it
    s.seat_handoff("cos", "The owner asked for the importer first.\n- M-4 waits for o2", Some("x")).unwrap();
    s.c.execute("update seats set said_at=handoff_at-60, told_at=handoff_at-90 where seat='cos'", []).unwrap();
    let p = page(&s, "cos");
    assert!(p.contains("\n\nleft for you by the session before, 0s ago:\nThe owner asked for the importer first.\n- M-4 waits for o2\n(end of what it left)\n\nopen goals"), "{p}");
    assert!(!p.contains("the last thing it"), "{p}");
    // what it said after its hand-off is shown too
    s.c.execute("update seats set said_at=handoff_at+60 where seat='cos'", []).unwrap();
    assert!(page(&s, "cos").contains("(end of what it left)\nthe last thing it said, 0s ago: Waiting for M-4 from o2.\n\nopen goals"));
    // and what it was told after that, which it had not answered when its session ended
    s.c.execute("update seats set said_at=handoff_at+60, told_at=handoff_at+90 where seat='cos'", []).unwrap();
    let p = page(&s, "cos");
    assert!(p.contains("(end of what it left)\nthe last thing it said, 0s ago: Waiting for M-4 from o2.\nthe last thing it was told, 0s ago, which it had not answered: o2: M-4 is blocked on T-9\n\nopen goals"), "{p}");
    s.c.execute("update seats set told_at=null, told=null where seat='cos'", []).unwrap();
    // what closed is counted from when that session last wrote or spoke
    let m = ticket(&s, "milestone", "closed before it ended", None, "o1");
    s.set_status(m.id, "done", None).unwrap();
    s.c.execute("update tasks set updated=updated-3600 where id=?1", [m.id]).unwrap();
    assert!(!page(&s, "cos").contains("milestones closed"));
    s.c.execute("update seats set handoff_at=handoff_at-7200, said_at=null where seat='cos'", []).unwrap();
    assert!(page(&s, "cos").contains("\nmilestones closed in the last 2h (since ") && page(&s, "cos").contains(&format!("\n  {} done (o1, 1h ago)\n", m.label)));
    // A session was replaced since that wrote no hand-off: the one on record is from before it, and the page says
    // so, since what it asks for may be done by now.
    s.seat_started("cos", "sid-2", 2).unwrap();
    s.seat_renewed("cos", "it had been compacted 3 times in one turn, which had not ended").unwrap();
    let p = page(&s, "cos");
    assert!(p.contains("\n\nThe session before yours left no hand-off. The one on record is older: a session before that one wrote it, 2h ago. Some of it may be done or overtaken since: where it and the tickets differ, the tickets are right.\nThe owner asked for the importer first.\n- M-4 waits for o2\n(end of the older hand-off)\n"), "{p}");
    assert!(!p.contains("left for you by the session before"), "{p}");
}

#[test]
fn a_page_that_grows_past_its_bound_is_cut_and_says_so() {
    let s = Store::temp();
    node(&s, "o1", true);
    for i in 0..260 {
        let m = ticket(&s, "milestone", &format!("milestone {i} {}", "word ".repeat(20)), None, "o1");
        s.event(Some(m.id), "note", &"a note that is long enough to be cut ".repeat(8));
    }
    let p = page(&s, "o1");
    assert!(p.ends_with(&format!("\n(the page is cut here, at {PAGE_MAX} characters: kfk task ls --open says the rest)")), "{}", &p[p.len() - 200..]);
    assert_eq!(p.chars().count(), PAGE_MAX + p.lines().last().unwrap().chars().count() + 1);
}

#[test]
fn an_orchestrator_is_reminded_of_what_its_own_checks_set_aside_and_nobody_has_touched_since() {
    let s = Store::temp();
    node(&s, "o1", true);
    let m = ticket(&s, "milestone", "a milestone", None, "o1");
    let work = ticket(&s, "task", "the work", Some(m.id), "o1");
    // a review says what it reads; its check set it aside with 69, which is its verdict: changes asked
    let review = |title: &str| {
        let r = ticket(&s, "task", title, Some(m.id), "o1");
        s.c.execute("update tasks set reviews=?1 where id=?2", (work.id, r.id)).unwrap();
        r
    };
    let (old, older, of_today) = (review("a review of three days ago"), review("one of last week"), review("one of today"));
    // a task whose check said that what it needs is not there, as kfk wrote it before v0.0.24 and writes it now
    let tool = ticket(&s, "task", "needs a licence", Some(m.id), "o1");
    // not theirs: a question to the owner, however old; and another orchestrator's review
    let asks = ticket(&s, "task", "asks the owner", Some(m.id), "o1");
    let others = ticket(&s, "task", "a review of o2's", None, "o2");
    s.c.execute("update tasks set reviews=?1 where id=?2", (work.id, others.id)).unwrap();
    let lies = |t: &Task, result: &str, days: f64| {
        at(&s, t, "blocked", result);
        s.c.execute("update tasks set updated=?1 where id=?2", (kfk_util::now() - days * 86400.0 - 60.0, t.id)).unwrap();
    };
    lies(&of_today, "changes asked (exit 69): a finding", 0.5);
    lies(&asks, "needs owner: which region?", 30.0);
    lies(&others, "changes asked (exit 69): a finding", 30.0);
    // nothing old enough yet: the page has no such line
    assert!(!page(&s, "o1").contains("set aside by their own check"));
    lies(&old, "changes asked (exit 69): two findings", 3.0);
    lies(&older, "changes asked (exit 69): one finding", 9.5);
    lies(&tool, "needs owner: its check says what it needs is not there (exit 69): no licence", 2.0);
    let p = page(&s, "o1");
    let line = |n: usize, longest: &str, named: &str| format!("\nset aside by their own check with 69, and neither changed nor noted for 2 days or more: {n} of your tickets, the one that lies longest ({longest} ago) first: {named}. They are yours to settle, as your role page says of reviews and of checks that say 69. A review among them is settled as a review, also one that an earlier kfk set aside in the words of a check that says 69. One that waits for an answer from above you: say so in a note on it, and it is left out here for 2 days.\n");
    assert!(p.contains(&line(3, "9d", &[older.label.as_str(), old.label.as_str(), tool.label.as_str()].join(", "))), "{p}");
    // A note on a ticket is a touch: the orchestrator that asked above it about one, and said so on it, is not told
    // of it again until the note is two days old. Then the ticket counts from the note, not from when it was set
    // aside: it comes after one that has lain longer untouched.
    s.event(Some(older.id), "note", "asked cos: M-1 ask");
    let p = page(&s, "o1");
    assert!(p.contains(&line(2, "3d", &[old.label.as_str(), tool.label.as_str()].join(", "))), "{p}");
    s.c.execute("update events set ts=?1 where task=?2 and kind='note'", (kfk_util::now() - 2.5 * 86400.0, older.id)).unwrap();
    let p = page(&s, "o1");
    assert!(p.contains(&line(3, "3d", &[old.label.as_str(), older.label.as_str(), tool.label.as_str()].join(", "))), "{p}");
    // the one that lies longest first; a ticket whose state changed again is not among them, nor one that is not
    // blocked. (Asked without its notes, as here, a ticket counts from its last change of state.)
    let mine = |s: &Store| s.tasks(&kfk_store::TaskFilter { owner: Some("o1".into()), open: true, limit: 500, ..Default::default() }).unwrap();
    let labels = |all: &[Task]| left_aside(all, &|_| 0.0, kfk_util::now()).iter().map(|(k, _)| k.label.clone()).collect::<Vec<_>>();
    assert_eq!(labels(&mine(&s)), [older.label.clone(), old.label.clone(), tool.label.clone()]);
    s.c.execute("update tasks set updated=?1 where id=?2", (kfk_util::now(), older.id)).unwrap();
    at(&s, &old, "todo", "");
    assert_eq!(labels(&mine(&s)), [tool.label.as_str()]);
    // (not blocked: a ticket that was opened again by hand, or split, still says what its check said until an
    // agent starts it, and it is nobody's to settle)
    s.c.execute("update tasks set status='todo' where id=?1", [tool.id]).unwrap();
    assert_eq!(labels(&mine(&s)), Vec::<String>::new());
    s.c.execute("update tasks set status='blocked' where id=?1", [tool.id]).unwrap();
    // more than the page names: the first of them by name, the rest as a number, with the command that lists them
    for i in 0..ASIDE_NAMED + 2 {
        lies(&review(&format!("one more old review, {i}")), "changes asked (exit 69): a finding", 20.0 + i as f64);
    }
    let p = page(&s, "o1");
    let named = p.lines().find(|l| l.starts_with("set aside by their own check")).unwrap();
    assert!(named.contains(&format!(": {} of your tickets, the one that lies longest (41d ago) first: ", ASIDE_NAMED + 3)), "{named}");
    assert!(named.contains(" and 3 more (kfk task ls --owner o1 --status blocked -n 500 lists them, among your other blocked tickets). They are yours to settle"), "{named}");
    assert!(!named.contains(&format!("{}, ", tool.label)) && !named.contains(&format!("{}.", tool.label)), "{named}");
    assert_eq!((ASIDE_DAYS, ASIDE_NAMED), (2, 20));
    // An orchestrator with more open tickets than its page lists is told of its oldest all the same: they are what
    // the line is about, and the page's own list holds the newest 500.
    for i in 0..500 {
        ticket(&s, "task", &format!("newer work {i}"), Some(m.id), "o1");
    }
    let p = page(&s, "o1");
    assert!(p.contains(&format!(": {} of your tickets, the one that lies longest (41d ago) first: ", ASIDE_NAMED + 3)), "{}", p.chars().take(3000).collect::<String>());
}
