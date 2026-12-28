//! finished milestones without a branch on record are not passed over
mod common;
use common::*;

fn finished(s: &Store, r: &str, result: &str) -> (Task, Task) {
    let m = ticket(s, "milestone", "search", None, r);
    let t = done(s, &m, r);
    s.set_status(m.id, "done", Some(result)).unwrap();
    (m, t)
}
fn listed(s: &Store) -> Vec<(String, String, Vec<String>)> {
    all(s).unrecorded.into_iter().map(|u| (u.milestone, u.command, u.notes)).collect()
}
fn row(m: &Task, branch: &str, r: &str, notes: &[&str]) -> (String, String, Vec<String>) {
    (m.label.clone(), format!("kfk task branch {} {branch} --repo {r}", m.label), notes.iter().map(|n| n.to_string()).collect())
}

#[test]
fn each_comes_with_the_command_that_puts_its_branch_on_record() {
    let s = Store::temp();
    let r = checkout(&s, "app");
    // its result names a branch that is there; or two; or none (a plain word, or the task's own branch, is none)
    let (one, a) = finished(&s, &r, "branch feat/search, reviewed.");
    ran(&r, &["branch", "feat/search", &of(&a)]);
    let (two, b) = finished(&s, &r, "on `feat/a` (and feat/b): see the docs");
    ["feat/a", "feat/b", "docs"].iter().for_each(|n| { ran(&r, &["branch", n, &of(&b)]); });
    let (three, c) = finished(&s, &r, "see the docs and kfk/T3");
    s.set_field(three.id, "owner", "o2").unwrap();
    // one with work left, one that never began, one that was dropped
    let open = milestone(&s, &r);
    done(&s, &open, &r);
    ticket(&s, "", "to do", Some(open.id), &r);
    milestone(&s, &r);
    let (dropped, _) = finished(&s, &r, "");
    s.set_status(dropped.id, "cancelled", None).unwrap();
    let want = [row(&one, "feat/search", &r, &[]), row(&two, "<branch>", &r, &["its result names feat/a, feat/b"]), row(&three, "<branch>", &r, &[])];
    assert_eq!(listed(&s), want);
    assert_eq!(said(&all(&s)), format!("no branch on record, and work that is not in the main branch: 3\n  M-1  search\n             {}\n  M-2  search\n             its result names feat/a, feat/b\n             {}\n  M-3  search (o2)\n             {}\n{YOURS}", want[0].1, want[1].1, want[2].1));
    // what is in main already is not asked for, however it got there; what is only in the checkout's main is said so
    squash(&r, &of(&c), "squashed");
    squash(&r, "feat/search", "squashed too");
    push(&r);
    assert_eq!(listed(&s), want[1..2]);
    merge(&r, "feat/a");
    assert_eq!(listed(&s), [row(&two, "<branch>", &r, &["its result names feat/a, feat/b", "its work is on your main already, which origin does not have yet"])]);
}

#[test]
fn a_branch_that_the_result_names_and_that_landed_does_not_stand_for_the_work() {
    let s = Store::temp();
    let r = checkout(&s, "app");
    ran(&r, &["branch", "feat/earlier", "main"]);
    let (m, t) = finished(&s, &r, "follow-up to feat/earlier");
    assert_eq!(listed(&s), [row(&m, "<branch>", &r, &["its result names feat/earlier, which is in main"])]);
    // it does where it holds the work: what was put right on the way into main is not asked for again
    ran(&r, &["branch", "-f", "feat/earlier", &of(&t)]);
    let at = format!("{}/x", s.kh);
    ran(&r, &["worktree", "add", "-q", &at, "feat/earlier"]);
    commit(&at, "T-1.txt", "put right", "on the way");
    squash(&r, "feat/earlier", "squashed");
    push(&r);
    assert_eq!(listed(&s), []);
}

#[test]
fn a_milestone_counts_when_it_is_closed_and_says_how_it_stands_when_it_is_not() {
    let s = Store::temp();
    let r = checkout(&s, "app");
    // closed by force over a part that is still to do
    let forced = milestone(&s, &r);
    let t = done(&s, &forced, &r);
    let part = ticket(&s, "", "part of it", Some(t.id), &r);
    s.set_status(part.id, "todo", None).unwrap();
    s.set_status(t.id, "done", None).unwrap();
    s.set_status(forced.id, "done", None).unwrap();
    // finished, and waiting for its owner; one with work that waits is not finished
    let (waits, _) = finished(&s, &r, "");
    s.set_status(waits.id, "blocked", Some("needs owner: merge it")).unwrap();
    let (stuck, _) = finished(&s, &r, "");
    let ask = ticket(&s, "", "ask", Some(stuck.id), &r);
    s.set_status(ask.id, "blocked", Some("needs owner: which?")).unwrap();
    s.set_status(stuck.id, "todo", None).unwrap();
    // its tasks' branches were cleaned up, and its result names where the work is
    let (cleaned, c) = finished(&s, &r, "branch feat/kept");
    ran(&r, &["branch", "feat/kept", &of(&c)]);
    ran(&r, &["worktree", "remove", &workdir(&s, &c).unwrap()]);
    ran(&r, &["branch", "-q", "-D", &of(&c)]);
    let names: Vec<(String, Vec<String>)> = listed(&s).into_iter().map(|(m, _, notes)| (m, notes)).collect();
    assert_eq!(names, [(forced.label.clone(), vec![]), (waits.label.clone(), vec!["it is blocked: needs owner: merge it".into()]), (cleaned.label.clone(), vec![])]);
}

#[test]
fn a_repository_without_origin_goes_no_further_than_its_own_main_and_one_that_is_away_is_said() {
    let s = Store::temp();
    let r = checkout(&s, "app");
    ran(&r, &["remote", "remove", "origin"]);
    let (m, t) = finished(&s, &r, "");
    assert_eq!(listed(&s), [row(&m, "<branch>", &r, &[])]);
    // (what git says where it has lost a commit)
    let main = format!("{r}/.git/refs/heads/main");
    let was = fs::read(&main).unwrap();
    fs::write(&main, "0123456789012345678901234567890123456789\n").unwrap();
    let unasked = all(&s).unasked;
    assert!(unasked.len() == 1 && unasked[0].starts_with(&format!("M-1: git in {r}/.git: fatal: ")), "{unasked:?}");
    fs::write(&main, was).unwrap();
    merge(&r, &of(&t));
    assert_eq!(listed(&s), []);
    ran(&r, &["branch", "-q", "-m", "main", "trunk"]);
    assert_eq!(listed(&s), []);
    fs::rename(&r, format!("{r}-moved")).unwrap();
    assert_eq!(said(&all(&s)), format!("git could not be asked about the work of:\n  M-1: {r} is not there\n{YOURS}"));
    // a plain directory has nothing to land
    let plain = format!("{}/plain", s.kh);
    fs::create_dir_all(&plain).unwrap();
    s.c.execute("update tasks set repo=?1", [&plain]).unwrap();
    assert_eq!(all(&s), List::default());
}

#[test]
fn a_milestone_that_is_asked_for_by_name_is_answered_for() {
    let s = Store::temp();
    let r = checkout(&s, "app");
    let m = milestone(&s, &r);
    let t = ticket(&s, "", "to do", Some(m.id), &r);
    let nothing = |m: &Task| one(&s, m).nothing.unwrap();
    assert_eq!(nothing(&m), "M-1: no branch on record, and a task beneath it can start");
    s.set_status(t.id, "done", None).unwrap();
    s.set_status(m.id, "done", None).unwrap();
    assert_eq!(nothing(&m), "M-1: no branch on record, and kfk found no commits of its tasks that the main branch does not have");
    let (other, _) = finished(&s, &r, "");
    assert_eq!((one(&s, &other).unrecorded.len(), one(&s, &m).unrecorded.len()), (1, 0));
    assert_eq!(said(&one(&s, &m)), format!("{}\n{YOURS}", nothing(&m)));
}

#[test]
fn an_empty_branch_hides_nothing_and_a_main_branch_that_is_not_known_is_said() {
    let s = Store::temp();
    let r = checkout(&s, "app");
    // one task did the work and its branch is gone; the other only looked
    let m = milestone(&s, &r);
    let (did, looked) = (done(&s, &m, &r), ticket(&s, "", "look", Some(m.id), &r));
    workdir(&s, &looked).unwrap();
    s.set_status(looked.id, "done", None).unwrap();
    ran(&r, &["branch", "feat/kept", &of(&did)]);
    s.set_status(m.id, "done", Some("branch feat/kept")).unwrap();
    ran(&r, &["worktree", "remove", &workdir(&s, &did).unwrap()]);
    ran(&r, &["branch", "-q", "-D", &of(&did)]);
    attempted(&s, &did);
    assert_eq!(listed(&s), [row(&m, "feat/kept", &r, &[])]);
    s.set_status(m.id, "done", Some("done")).unwrap();
    assert_eq!(said(&one(&s, &m)), format!("M-1: no branch on record, and kfk found no commits of its tasks that the main branch does not have (the branch of T-1 is gone)\n{YOURS}"));
    s.set_status(m.id, "done", Some("branch feat/kept")).unwrap();
    // neither origin's main branch nor one here goes by a name that is known
    ran(&r, &["branch", "-q", "-m", "main", "trunk"]);
    ran(&r, &["update-ref", "refs/remotes/origin/trunk", "trunk"]);
    ran(&r, &["update-ref", "-d", "refs/remotes/origin/main"]);
    assert_eq!(all(&s).unasked, [format!("M-1: the main branch of origin is not known here: git -C {r}/.git remote set-head origin --auto")]);
    ran(&r, &["remote", "remove", "origin"]);
    assert_eq!(all(&s).unasked, [format!("M-1: which branch is the main one of {r}/.git is not known: kfk task set M-1 base=<branch>")]);
    s.set_field(m.id, "base", "trunk").unwrap();
    assert_eq!(all(&s).unrecorded.len(), 1);
}

#[test]
fn what_a_named_branch_has_of_nobodys_is_not_hidden_by_tasks_that_landed() {
    let s = Store::temp();
    let r = checkout(&s, "app");
    let m = milestone(&s, &r);
    let t = done(&s, &m, &r);
    let at = integrate(&s, &r, "feat/kept", &of(&t));
    merge(&r, &of(&t));
    push(&r);
    s.set_status(m.id, "done", Some("branch feat/kept")).unwrap();
    assert_eq!(listed(&s), []);
    commit(&at, "after.txt", "x", "put right while it was integrated");
    assert_eq!(listed(&s), [row(&m, "feat/kept", &r, &[])]);
}

/// kfk notes where tasks begin from now on, and what there is was finished before
fn upgraded_now(s: &Store) {
    s.c.execute("delete from starts", []).unwrap();
    s.c.execute("update config set v=?1 where k='_starts_noted_since'", [kfk_util::now()]).unwrap();
    a_second_later();
}

#[test]
fn milestones_from_before_kfk_noted_where_tasks_begin_are_counted_and_listed_where_that_is_asked_for() {
    let s = Store::temp();
    let r = checkout(&s, "app");
    let (old, _) = finished(&s, &r, "");
    // (one that is not closed, but has nothing left to do)
    let open = milestone(&s, &r);
    done(&s, &open, &r);
    upgraded_now(&s);
    let l = all(&s);
    assert_eq!((l.unrecorded.len(), l.older), (0, 2));
    assert_eq!(said(&l), format!("no finished work is waiting to land\nnot looked at: 2 milestones without a branch on record, finished before kfk noted where tasks begin (kfk land --all)\n{YOURS}"));
    let older = list(&s, None, true, None, &|_, _| false).unwrap();
    assert_eq!((older.unrecorded.len(), older.older, said(&older).contains("not looked at")), (2, 0, false));
    assert_eq!(one(&s, &old).unrecorded.len(), 1);
    s.set_status(open.id, "cancelled", None).unwrap();
    assert!(said(&all(&s)).contains("\nnot looked at: 1 milestone without a branch"));
    // one that has nothing to do with a repository is not counted
    let plain = format!("{}/plain", s.kh);
    fs::create_dir_all(&plain).unwrap();
    s.c.execute("update tasks set repo=?1 where kind='milestone'", [&plain]).unwrap();
    s.c.execute("update tasks set repo='' where kind='task'", []).unwrap();
    assert_eq!(all(&s), List::default());
}

#[test]
fn what_is_finished_since_is_listed_with_or_without_a_start_on_record() {
    let s = Store::temp();
    let (r, other) = (checkout(&s, "app"), checkout(&s, "api"));
    // a branch on record in one of its two repositories: the other one is asked for
    let m = milestone(&s, &r);
    let t = done(&s, &m, &r);
    done(&s, &m, &other);
    ran(&r, &["branch", "feat/x", &of(&t)]);
    close(&s, &m, "feat/x");
    // under way when kfk was upgraded: its worktree was there already
    let late = milestone(&s, &r);
    done(&s, &late, &r);
    let open = milestone(&s, &r);
    done(&s, &open, &r);
    upgraded_now(&s);
    s.set_status(late.id, "done", None).unwrap();
    s.c.execute("update tasks set updated=?1 where parent=?2", (kfk_util::now(), open.id)).unwrap();
    let want = |s: &Store| all(s).unrecorded.into_iter().map(|u| u.command).collect::<Vec<_>>();
    assert_eq!(want(&s), [format!("kfk task branch {} <branch> --repo {other}", m.label), format!("kfk task branch {} <branch> --repo {r}", late.label), format!("kfk task branch {} <branch> --repo {r}", open.label)]);
    assert_eq!(all(&s).older, 0);
    // finished before, and a task of it has its start on record all the same
    upgraded_now(&s);
    s.c.execute("delete from landings", []).unwrap();
    assert_eq!((all(&s).unrecorded.len(), all(&s).older), (0, 3));
    s.start_put(&kfk_store::Start { task: t.id, repo: "x".into(), branch: "x".into(), sha: "x".into(), at: 1.0 }).unwrap();
    assert_eq!((want(&s).len(), all(&s).older), (2, 2));
}
