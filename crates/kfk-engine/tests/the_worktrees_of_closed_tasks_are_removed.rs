mod common;
use common::*;
use std::path::Path;

const DAY: f64 = 86400.0;

/// a task with a worktree in which a file was committed; the task is then closed as `status`
fn closed_with_work(s: &Store, r: &str, title: &str, status: &str) -> (Task, String) {
    let t = task(s, title, "x", "true", r);
    let at = workdir(s, &t).unwrap();
    fs::write(format!("{at}/work.txt"), title).unwrap();
    commit(&at);
    s.set_status(t.id, status, Some("r")).unwrap();
    (s.task(t.id).unwrap(), at)
}

fn stays_of(all: &[Tree], name: &str) -> Option<String> {
    all.iter().find(|x| x.name == name).unwrap_or_else(|| panic!("no {name} among {all:?}")).stays.clone()
}

#[test]
fn a_worktree_is_due_when_its_task_was_closed_long_enough_ago_and_nothing_reads_it() {
    let _g = env_lock();
    let s = Store::temp();
    // (no worktree was ever made here: nothing is there, and nothing is due)
    assert!(trees(&s, now(), 3.0).unwrap().is_empty());
    let r = repo(&s);
    let (done, _) = closed_with_work(&s, &r, "done", "done");
    let (dropped, _) = closed_with_work(&s, &r, "dropped", "cancelled");
    let (blocked, _) = closed_with_work(&s, &r, "blocked", "blocked");
    let (failed, _) = closed_with_work(&s, &r, "failed", "failed");
    // What is there by another name than a task's worktree has, and what is no directory, is nobody's to remove.
    // Nor what has the name of a milestone: kfk makes no worktree for one, so somebody else put it there.
    let stone = s.add_task(&Task { title: "a milestone".into(), kind: "milestone".into(), class: "impl".into(), ..Default::default() }).unwrap();
    s.set_status(stone, "done", Some("r")).unwrap();
    let stone = s.task(stone).unwrap().slug();
    fs::create_dir_all(format!("{}/wt/scratch-of-a-node", s.kh)).unwrap();
    fs::create_dir_all(format!("{}/wt/{stone}", s.kh)).unwrap();
    fs::write(format!("{}/wt/T999", s.kh), "a file").unwrap();
    let (t, name) = (now(), |k: &Task| k.slug());
    // closed a moment ago: each stays, and why is said in the days that were asked for
    let all = trees(&s, t, 3.0).unwrap();
    assert_eq!(all.iter().map(|x| x.name.clone()).collect::<Vec<_>>(), ["M1", "T1", "T2", "T3", "T4", "scratch-of-a-node"]);
    assert_eq!((stone.as_str(), stays_of(&trees(&s, t + 30.0 * DAY, 3.0).unwrap(), &stone).as_deref()), ("M1", Some("it is not the worktree of a task")));
    assert_eq!(stays_of(&all, &name(&done)).as_deref(), Some("its task was closed less than 3 days ago"));
    assert_eq!(stays_of(&trees(&s, t, 1.0).unwrap(), &name(&dropped)).as_deref(), Some("its task was closed less than 1 day ago"));
    assert_eq!(stays_of(&trees(&s, t, 0.5).unwrap(), &name(&dropped)).as_deref(), Some("its task was closed less than 0.5 days ago"));
    // three days on, the closed ones are due; an open one stays however old it is, and so does what is no task's
    let all = trees(&s, t + 3.0 * DAY + 1.0, 3.0).unwrap();
    assert_eq!((stays_of(&all, &name(&done)), stays_of(&all, &name(&dropped))), (None, None));
    assert_eq!(all.iter().find(|x| x.name == name(&done)).unwrap().task, Some(done.id));
    assert_eq!(stays_of(&all, &name(&blocked)).as_deref(), Some("its task is blocked"));
    assert_eq!(stays_of(&all, &name(&failed)).as_deref(), Some("its task is failed"));
    assert_eq!((stays_of(&all, "scratch-of-a-node").as_deref(), all.iter().find(|x| x.name == "scratch-of-a-node").unwrap().task), (Some("it is not the worktree of a task"), None));
    // A piece of work that a review still reads stays, until the review is closed.
    let review = s.add_task(&Task { title: "review".into(), spec: "x".into(), dod: "d".into(), chk: "true".into(), class: "impl".into(), reviews: Some(done.id), ..Default::default() }).unwrap();
    let late = now() + 30.0 * DAY;
    assert_eq!(stays(&s, &s.task(done.id).unwrap(), late, 3.0).unwrap().as_deref(), Some("a review of its task is open"));
    s.set_status(review, "done", Some("approved")).unwrap();
    assert_eq!(stays(&s, &s.task(done.id).unwrap(), late, 3.0).unwrap(), None);
    // And one of whose task an attempt is on record as running (a task that was closed over it).
    let over = task(&s, "closed over its attempt", "x", "true", &r);
    assert!(s.claim(over.id, me()).unwrap());
    let kfk_store::Gate::Started { run, .. } = s.begin_run(over.id, me(), 1, "sonnet", "medium", &[]).unwrap() else { panic!() };
    s.set_status(over.id, "cancelled", Some("dropped while it ran")).unwrap();
    assert_eq!(stays(&s, &s.task(over.id).unwrap(), late, 3.0).unwrap().as_deref(), Some("an attempt of its task is on record as running"));
    s.run_end(run, "fail", Some(1), "x").unwrap();
    assert_eq!(stays(&s, &s.task(over.id).unwrap(), late, 3.0).unwrap(), None);
    // Every worktree that a task has had is the task's: the one it was given when its first could not be worked in.
    let (again, first) = closed_with_work(&s, &r, "another worktree", "todo");
    unfinish(&first);
    new_worktree(&s, &again).unwrap();
    let second = workdir(&s, &s.task(again.id).unwrap()).unwrap();
    assert_eq!(second, format!("{}/wt/{}-2", s.kh, again.slug()));
    s.set_status(again.id, "done", Some("r")).unwrap();
    let all = trees(&s, late, 3.0).unwrap();
    assert_eq!((stays_of(&all, &again.slug()), stays_of(&all, &format!("{}-2", again.slug()))), (None, None));
}

#[test]
fn git_removes_it_and_keeps_what_holds_work_that_was_not_committed() {
    let _g = env_lock();
    let s = Store::temp();
    let r = repo(&s);
    fs::write(format!("{r}/.gitignore"), "build/\n").unwrap();
    commit(&r);
    let made = |title: &str| closed_with_work(&s, &r, title, "done");
    let (clean, clean_at) = made("clean");
    let (built, built_at) = made("built");
    let (untracked, untracked_at) = made("untracked");
    let (changed, changed_at) = made("changed");
    let (detached, detached_at) = made("detached");
    let (looking, looking_at) = made("looking at a commit that is on a branch");
    let (locked, locked_at) = made("locked");
    let (half, half_at) = made("half");
    let (lost, lost_at) = made("lost");
    // what git ignores (what was installed and built) does not keep a worktree, and goes with it
    fs::create_dir_all(format!("{built_at}/build")).unwrap();
    fs::write(format!("{built_at}/build/out.bin"), "x").unwrap();
    fs::write(format!("{untracked_at}/notes.txt"), "not committed").unwrap();
    fs::write(format!("{changed_at}/work.txt"), "changed since").unwrap();
    // a commit on no branch: git would remove the worktree, and the commit would be lost
    assert!(git(&detached_at, &["checkout", "-q", "--detach"]).0);
    fs::write(format!("{detached_at}/more.txt"), "x").unwrap();
    commit(&detached_at);
    // a HEAD on no branch at a commit that is on one (the task looked at another one's work): nothing to lose
    assert!(git(&looking_at, &["checkout", "-q", "--detach", "kfk/T1"]).0);
    assert!(git(&r, &["worktree", "lock", &locked_at]).0);
    unfinish(&half_at);
    // (its HEAD names nothing git knows: git does not take the directory for a worktree of any repository)
    fs::write(format!("{}/HEAD", admin(&lost_at)), "nothing that git knows\n").unwrap();
    assert_eq!(remove(&s, &clean.slug()), None);
    assert_eq!(remove(&s, &built.slug()), None);
    assert!(!Path::new(&clean_at).exists() && !Path::new(&built_at).exists());
    assert_eq!(remove(&s, &untracked.slug()).as_deref(), Some("it holds changes or files that were not committed (0 changed, 1 new)"));
    assert_eq!(remove(&s, &changed.slug()).as_deref(), Some("it holds changes or files that were not committed (1 changed, 0 new)"));
    assert_eq!(remove(&s, &detached.slug()).as_deref(), Some(format!("its HEAD is on no branch, and neither is the commit it is at: what was committed there would be lost (git -C {detached_at} branch <a name> keeps it)").as_str()));
    // (and the command that is named does that: the worktree is then free to go)
    assert!(git(&detached_at, &["branch", "kept"]).0);
    assert_eq!((remove(&s, &detached.slug()), has_branch(&r, "kept").unwrap()), (None, true));
    assert_eq!((remove(&s, &looking.slug()), Path::new(&looking_at).exists()), (None, false));
    assert_eq!(remove(&s, &locked.slug()).as_deref(), Some("git did not remove it: fatal: cannot remove a locked working tree;"));
    assert!(remove(&s, &half.slug()).unwrap().starts_with(&format!("{half_at} is not a whole worktree: of its administrative files")));
    assert_eq!(remove(&s, &lost.slug()).as_deref(), Some("git could not say which repository it is of"));
    assert_eq!(remove(&s, "T404").unwrap(), format!("{}/wt/T404 is not a worktree that git has made: there is no `.git` in it that names one", s.kh));
    for at in [&untracked_at, &changed_at, &locked_at, &half_at, &lost_at] {
        assert!(Path::new(at).is_dir(), "{at}");
    }
    assert_eq!(fs::read_to_string(format!("{untracked_at}/notes.txt")).unwrap(), "not committed");
    // The branches stay, with what was committed on them: a task that is opened again gets its worktree back.
    assert!(has_branch(&r, "kfk/T1").unwrap() && has_branch(&r, "kfk/T2").unwrap());
    s.set_status(clean.id, "todo", None).unwrap();
    assert_eq!(workdir(&s, &s.task(clean.id).unwrap()).unwrap(), clean_at);
    assert_eq!(fs::read_to_string(format!("{clean_at}/work.txt")).unwrap(), "clean");
    // (and git has no record left of the one that went: the task's place is free for the new one)
    assert!(!Path::new(&format!("{r}/.git/worktrees/{}", built.slug())).exists());
}

#[test]
fn a_new_file_keeps_a_worktree_whatever_git_is_set_to_show() {
    let _g = env_lock();
    let s = Store::temp();
    let r = repo(&s);
    let (hidden, at) = closed_with_work(&s, &r, "hidden", "done");
    // In a repository that is set so, git does not look for new files, not even before it removes a worktree.
    assert!(git(&r, &["config", "status.showUntrackedFiles", "no"]).0);
    fs::write(format!("{at}/notes.txt"), "not committed").unwrap();
    assert_eq!(remove(&s, &hidden.slug()).as_deref(), Some("it holds changes or files that were not committed (0 changed, 1 new)"));
    assert_eq!(fs::read_to_string(format!("{at}/notes.txt")).unwrap(), "not committed");
    fs::remove_file(format!("{at}/notes.txt")).unwrap();
    // Nor one that comes after kfk has looked, a moment before git removes the worktree: git looks for it too.
    git_is(&s, &_g.1, &format!("*worktree\\ remove*) echo late > {at}/late.txt;;"));
    let refused = remove(&s, &hidden.slug());
    std::env::set_var("PATH", &_g.1);
    assert_eq!((refused.as_deref(), fs::read_to_string(format!("{at}/late.txt")).unwrap().as_str()), (Some(HOLDS), "late\n"));
    fs::remove_file(format!("{at}/late.txt")).unwrap();
    assert_eq!((remove(&s, &hidden.slug()), Path::new(&at).exists()), (None, false));
}

#[test]
fn a_look_at_a_worktree_sees_what_a_repositorys_own_watcher_leaves_out() {
    let _g = env_lock();
    let s = Store::temp();
    let r = repo(&s);
    let (watched, at) = closed_with_work(&s, &r, "watched", "done");
    // a watcher that says, of every worktree it is asked about, that nothing has changed there
    let hook = format!("{}/watcher", s.kh);
    fs::write(&hook, format!("#!/bin/sh\necho asked >> {}/asked\nprintf 'token\\0'\n", s.kh)).unwrap();
    fs::set_permissions(&hook, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    assert!(git(&r, &["config", "core.fsmonitor", &hook]).0);
    fs::write(format!("{at}/work.txt"), "changed since").unwrap();
    assert_eq!(remove(&s, &watched.slug()).as_deref(), Some("it holds changes or files that were not committed (1 changed, 0 new)"));
    assert!(!Path::new(&format!("{}/asked", s.kh)).exists(), "the watcher is not started for a look");
}

#[test]
fn what_stays_although_it_is_due_is_known_before_git_is_asked_to_remove_anything() {
    let _g = env_lock();
    let s = Store::temp();
    let r = repo(&s);
    let made = |title: &str, status: &str| closed_with_work(&s, &r, title, status);
    let (_, clean_at) = made("clean", "done");
    let (both, both_at) = made("both", "cancelled");
    let (half, half_at) = made("half", "done");
    let (_, open_at) = made("open", "blocked");
    let (damaged, damaged_at) = made("damaged", "done");
    // (more of them than are looked at at once)
    let many: Vec<(Task, String)> = (0..4).map(|n| made(&format!("one of many {n}"), "done")).collect();
    fs::write(format!("{both_at}/work.txt"), "changed since").unwrap();
    for at in many.iter().map(|m| &m.1).chain([&both_at, &open_at]) {
        fs::write(format!("{at}/notes.txt"), "not committed").unwrap();
    }
    unfinish(&half_at);
    fs::write(format!("{}/index", admin(&damaged_at)), "no index").unwrap();
    let late = |days: f64| trees(&s, now() + 4.0 * DAY, days).unwrap();
    // by name, each with why; not the one that is clean, and not the one of a task that is open
    let held = held_back(&s.kh, &late(3.0));
    assert_eq!(held.len(), 7);
    assert_eq!(held[0], (both.slug(), "it holds changes or files that were not committed (1 changed, 1 new)".to_string()));
    assert!(held[1].0 == half.slug() && held[1].1.starts_with(&format!("{half_at} is not a whole worktree")));
    assert_eq!(held[2], (damaged.slug(), format!("git could not say what it holds (git -C {damaged_at} status says why)")));
    for ((task, _), (name, why)) in many.iter().zip(&held[3..]) {
        assert_eq!((&task.slug(), why.as_str()), (name, "it holds changes or files that were not committed (0 changed, 1 new)"));
    }
    // and nothing was removed for it; what is not due yet is not looked at
    assert!([&clean_at, &both_at, &half_at, &open_at].iter().all(|at| Path::new(at).is_dir()));
    assert_eq!(held_back(&s.kh, &late(5.0)), []);
    // Nor is one said to stay that went after all of them were read: a tidy may be at work.
    let before = late(3.0);
    fs::remove_dir_all(&half_at).unwrap();
    assert_eq!(held_back(&s.kh, &before).iter().map(|h| h.0.clone()).collect::<Vec<_>>(), held.iter().map(|h| h.0.clone()).filter(|name| *name != half.slug()).collect::<Vec<_>>());
}

#[test]
fn a_tidy_removes_what_is_due_says_what_it_did_and_is_alone_on_its_data_home() {
    let _g = env_lock();
    let s = Store::temp();
    let r = repo(&s);
    let (clean, clean_at) = closed_with_work(&s, &r, "clean", "done");
    let (dirty, dirty_at) = closed_with_work(&s, &r, "dirty", "done");
    let (open, open_at) = closed_with_work(&s, &r, "open", "blocked");
    let (other, other_at) = closed_with_work(&s, &r, "open too", "blocked");
    let (reopened, reopened_at) = closed_with_work(&s, &r, "opened again while the tidy was at work", "done");
    fs::write(format!("{dirty_at}/notes.txt"), "not committed").unwrap();
    let (t, mut lines) = (now() + 4.0 * DAY, vec![]);
    // One tidy at a time: the mark of one that is at work (this very process) sends a second one away; the mark
    // of one that is gone (a process id that is no process, or another start) does not.
    let (mark, me) = (format!("{}/tidy.pid", s.kh), std::process::id() as i64);
    assert_eq!(tidy_at_work(&s.kh), None);
    fs::write(&mark, format!("{me} {}", kfk_util::started(me).unwrap())).unwrap();
    assert_eq!(tidy_at_work(&s.kh), Some(me));
    assert_eq!(tidy(&s, t, 3.0, &mut |_| panic!("nothing is done")).unwrap_err().to_string(), format!("a tidy is at work on this data home already (pid {me}; its log is {}/log/tidy.log)", s.kh));
    assert!(Path::new(&clean_at).is_dir());
    for gone in [format!("{me} 1"), "2147483646".to_string(), "not a number".to_string(), String::new()] {
        fs::write(&mark, gone).unwrap();
        assert_eq!(tidy_at_work(&s.kh), None);
    }
    // A task that is opened again between the look at all of them and its own turn keeps its worktree: the tidy
    // looks at each task again a moment before its worktree goes. (The line that says how many are due comes
    // after that look: there the test opens the task again.)
    let done = tidy(&s, t, 3.0, &mut |line| {
        if line.contains(" are due: ") {
            s.set_status(reopened.id, "todo", None).unwrap();
        }
        lines.push(line);
    })
    .unwrap();
    assert_eq!(lines, [format!("3 of 5 worktrees under {}/wt are due: their tasks were closed 3 days ago or longer", s.kh), format!("{} removed", clean.slug()), format!("{} stays: it holds changes or files that were not committed (0 changed, 1 new)", dirty.slug())]);
    assert_eq!(done.removed, [clean.slug()]);
    assert_eq!(done.refused, [(dirty.slug(), "it holds changes or files that were not committed (0 changed, 1 new)".to_string())]);
    assert_eq!(done.kept, [("its task is blocked".to_string(), 2), ("its task is todo".to_string(), 1)]);
    assert_eq!(done.summary(), "removed 1 worktree(s) of closed tasks; 4 stay, 1 of them due and not removed: they hold what was not committed, or git would not");
    assert!(!Path::new(&clean_at).exists() && [&dirty_at, &open_at, &other_at, &reopened_at].iter().all(|at| Path::new(at).is_dir()));
    assert!(!Path::new(&mark).exists(), "the mark of a tidy that has ended is gone");
    let _ = (open, other);
    // what it did is on record: when it began, and what came of it
    let on_record: Vec<String> = s.events(None, &["tidy"], 5).unwrap().into_iter().map(|e| e.3).collect();
    assert_eq!(on_record, ["began: 3 of 5 worktrees are due".to_string(), done.summary()]);
    // (a tidy that finds nothing to refuse says it in fewer words)
    let again = tidy(&s, t, 3.0, &mut |_| ()).unwrap();
    assert_eq!((again.removed.len(), again.refused.len()), (0, 1));
    fs::remove_file(format!("{dirty_at}/notes.txt")).unwrap();
    assert_eq!(tidy(&s, t, 3.0, &mut |_| ()).unwrap().summary(), "removed 1 worktree(s) of closed tasks; 3 stay");
}

#[test]
fn the_days_tidy_is_due_once_a_day_where_it_is_turned_on() {
    let _g = env_lock();
    let s = Store::temp();
    let t = now();
    // off until it is turned on
    assert!(!tidy_due(&s, t).unwrap());
    s.set_cfg("tidy", "on").unwrap();
    assert!(tidy_due(&s, t).unwrap());
    // not while one is at work
    let (mark, me) = (format!("{}/tidy.pid", s.kh), std::process::id() as i64);
    fs::write(&mark, format!("{me} {}", kfk_util::started(me).unwrap())).unwrap();
    assert!(!tidy_due(&s, t).unwrap());
    fs::remove_file(&mark).unwrap();
    // and not within a day of the last one that began, whoever began it
    s.event(None, "tidy", "started by diwan");
    assert!(!tidy_due(&s, now() + 86399.0).unwrap() && tidy_due(&s, now() + 86401.0).unwrap());
    assert_eq!((s.cfg("tidy_after_days"), s.cfg("tidy")), ("3".to_string(), "on".to_string()));
}
