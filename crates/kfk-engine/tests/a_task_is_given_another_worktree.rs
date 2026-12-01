mod common;
use common::*;
use kfk_store::Gate;
use std::path::Path;

/// the branch that a worktree is on
fn branch(at: &str) -> String {
    git(at, &["branch", "--show-current"]).1
}

/// The task is given another worktree, with a branch that begins where its attempts' work is. What there was stays as
/// it is, with what was not committed, what was locked, and what git has on record of it.
#[test]
fn what_there_was_stays_as_it_is() {
    let _g = env_lock();
    let s = Store::temp();
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, GOOD));
    let r = repo(&s);
    let t = task(&s, "has worked", "x", "grep -q good out.txt", &r);
    assert!(s.claim(t.id, me()).unwrap());
    run_task(&s, t.id).unwrap();
    let first = wt(&s, &t);
    assert!(s.task(t.id).unwrap().result.starts_with(&format!("branch kfk/{}, check passed", t.slug())));
    fs::write(format!("{first}/not-committed.txt"), "kept\n").unwrap();
    unfinish(&first);
    let before = git(&r, &["worktree", "list", "--porcelain"]).1;
    let said = new_worktree(&s, &t).unwrap();
    let second = format!("{first}-2");
    assert_eq!(said, format!("{0}: its next attempt works in {second}, on a branch of its own, kfk/{1}-2, which begins at kfk/{1}. What is in {first} stays as it is.", t.label, t.slug()));
    assert_eq!(s.events(Some(t.id), &["new-worktree"], 9).unwrap().into_iter().map(|e| e.3).collect::<Vec<_>>(), [format!("{}-2", t.slug())]);
    s.set_status(t.id, "todo", None).unwrap();
    assert!(s.claim(t.id, me()).unwrap());
    run_task(&s, t.id).unwrap();
    let x = s.task(t.id).unwrap();
    assert!(x.status == "done" && x.result.starts_with(&format!("branch kfk/{}-2, check passed", t.slug())), "{}", x.result);
    assert_eq!((x.tree, worktree_of(&s, &x), branch(&second)), (1, second.clone(), format!("kfk/{}-2", t.slug())));
    assert!(git(&r, &["merge-base", "--is-ancestor", &format!("kfk/{}", t.slug()), &format!("kfk/{}-2", t.slug())]).0, "it began where the work was");
    assert_eq!(fs::read_to_string(format!("{first}/not-committed.txt")).unwrap(), "kept\n");
    assert!(Path::new(&format!("{}/index-away", admin(&first))).exists() && git(&r, &["worktree", "list", "--porcelain"]).1.contains(before.trim()));
}

/// Where the branch begins is told by what is on record of the task's own attempts: not by a branch of that name,
/// which can be another data home's. Nor is a place or a branch taken that is there already.
#[test]
fn what_is_another_s_is_not_taken() {
    let _g = env_lock();
    let (s, theirs) = (Store::temp(), Store::temp());
    let r = repo(&s);
    let (t, same) = (task(&s, "ours", "x", "true", &r), task(&theirs, "theirs", "x", "true", &r));
    let at = workdir(&theirs, &same).unwrap();
    fs::write(format!("{at}/theirs.txt"), "x").unwrap();
    commit(&at);
    let why = workdir(&s, &t).unwrap_err().to_string();
    assert!(t.slug() == same.slug() && why.starts_with("git worktree add failed: fatal: ") && why.contains(&format!("kfk/{}", t.slug())), "{why}");
    fs::create_dir_all(format!("{}-2", wt(&s, &t))).unwrap();
    std::os::unix::fs::symlink("/nonexistent/kfk-test", format!("{}-3", wt(&s, &t))).unwrap();
    assert!(git(&r, &["branch", &format!("kfk/{}-4", t.slug())]).0);
    let said = new_worktree(&s, &t).unwrap();
    assert!(said.contains(&format!("kfk/{}-5, which begins at HEAD. ", t.slug())), "{said}");
    let t = s.task(t.id).unwrap();
    let mine = workdir(&s, &t).unwrap();
    assert_eq!((mine.as_str(), Path::new(&format!("{mine}/theirs.txt")).exists()), (format!("{}-5", wt(&s, &t)).as_str(), false));
    // and once more, after no attempt worked there either: at the base the task has
    s.c.execute("update tasks set base=?2 where id=?1", (t.id, git(&r, &["rev-parse", "HEAD"]).1)).unwrap();
    let said = new_worktree(&s, &t).unwrap();
    assert!(said.contains(&format!("kfk/{}-6, which begins at {}. ", t.slug(), git(&r, &["rev-parse", "HEAD"]).1)), "{said}");
}

/// The last attempt that worked in one of the task's worktrees says where the next one begins, whichever it was; a
/// branch that is not in the repository the task names now does not.
#[test]
fn it_begins_where_the_last_attempt_worked() {
    let _g = env_lock();
    let s = Store::temp();
    let r = repo(&s);
    let t = task(&s, "given several", "x", "true", &r);
    let attempt = || {
        assert!(s.claim(t.id, me()).unwrap());
        let Gate::Started { run, .. } = s.begin_run(t.id, me(), 1, "sonnet", "medium", &[]).unwrap() else { panic!() };
        place(&s, run).unwrap();
        // not while it is running, whoever asks
        assert_eq!(new_worktree(&s, &t).unwrap_err().to_string(), format!("an attempt of {0} is running (kfk task pause {0} --stop ends it)", t.label));
        s.run_end(run, "fail", Some(1), "x").unwrap();
        s.set_status(t.id, "todo", None).unwrap();
    };
    let begins = || { let said = new_worktree(&s, &t).unwrap(); said.split("which begins at ").nth(1).unwrap().split(". ").next().unwrap().to_string() };
    assert_eq!(begins(), "HEAD", "no attempt has worked anywhere");
    attempt(); // in the second
    assert_eq!(begins(), format!("kfk/{}-2", t.slug()));
    assert_eq!(begins(), format!("kfk/{}-2", t.slug()), "nor in the third");
    attempt(); // in the fourth
    assert_eq!(begins(), format!("kfk/{}-4", t.slug()));
    let other = format!("{}/other", s.kh);
    assert!(git(&s.kh, &["clone", "-q", &r, &other]).0);
    s.set_field(t.id, "repo", &other).unwrap();
    assert_eq!(begins(), "HEAD", "that branch is the other repository's");
    assert_eq!(s.task(t.id).unwrap().tree, 5);
}

/// What git will not make again, and kfk cannot mend without touching git's records of other worktrees: the task goes
/// on in another one all the same.
#[test]
fn what_git_will_not_make_again_is_left() {
    let _g = env_lock();
    let s = Store::temp();
    let r = repo(&s);
    let make = |t: &Task| workdir(&s, &s.task(t.id).unwrap());
    // deleted by hand: on record, and locked
    let t = task(&s, "deleted by hand", "x", "true", &r);
    let at = make(&t).unwrap();
    assert!(git(&r, &["worktree", "lock", &at]).0);
    fs::remove_dir_all(&at).unwrap();
    assert!(make(&t).is_err());
    new_worktree(&s, &t).unwrap();
    assert_eq!(make(&t).unwrap(), format!("{at}-2"));
    // its branch is checked out elsewhere (a worktree that was moved by hand)
    let t = task(&s, "moved by hand", "x", "true", &r);
    let at = make(&t).unwrap();
    assert!(git(&r, &["worktree", "move", &at, &format!("{}/elsewhere", s.kh)]).0);
    assert!(make(&t).unwrap_err().to_string().contains(&another(&t)));
    new_worktree(&s, &t).unwrap();
    assert_eq!((make(&t).unwrap(), branch(&format!("{}/elsewhere", s.kh))), (format!("{at}-2"), format!("kfk/{}", t.slug())));
    // a copy of another worktree
    let (a, b) = (task(&s, "the original", "x", "true", &r), task(&s, "a copy", "x", "true", &r));
    let at = make(&a).unwrap();
    assert!(std::process::Command::new("cp").args(["-R", &at, &wt(&s, &b)]).status().unwrap().success() && make(&b).is_err());
    new_worktree(&s, &b).unwrap();
    assert_eq!((make(&b).unwrap(), make(&a).unwrap(), branch(&at)), (format!("{}-2", wt(&s, &b)), at, format!("kfk/{}", a.slug())));
}

/// A runner that waits for the task's worktree goes on in the one the task is given meanwhile. An attempt whose runner
/// died does not keep a task from being given one; a task that has no repository has no worktree.
#[test]
fn a_runner_that_waits_goes_on_in_the_other_worktree() {
    let _g = env_lock();
    let s = Store::temp();
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, DONE));
    let r = repo(&s);
    let t = task(&s, "waits", "x", "grep -q good out.txt", &r);
    fs::create_dir_all(wt(&s, &t)).unwrap();
    assert!(s.claim(t.id, me()).unwrap());
    let (home, id) = (s.kh.clone(), t.id);
    let runner = std::thread::spawn(move || run_task(&Store::open(&home).unwrap(), id).unwrap());
    until("the runner waits", || s.task(t.id).unwrap().result.starts_with("waiting: "));
    new_worktree(&s, &t).unwrap();
    until("the runner is done", || runner.is_finished());
    runner.join().unwrap();
    let x = s.task(t.id).unwrap();
    assert!(x.status == "done" && x.result.starts_with(&format!("branch kfk/{}-2, ", t.slug())), "{}", x.result);
    assert_eq!(fs::read_dir(wt(&s, &t)).unwrap().count(), 0);
    let t = task(&s, "its runner died", "x", "true", &r);
    assert!(s.claim(t.id, me()).unwrap());
    let Gate::Started { run, .. } = s.begin_run(t.id, me(), 1, "sonnet", "medium", &[]).unwrap() else { panic!() };
    s.c.execute("update runs set runner=99999999 where id=?1", [run]).unwrap();
    s.c.execute("update tasks set runner=99999999 where id=?1", [t.id]).unwrap();
    new_worktree(&s, &t).unwrap();
    assert_eq!((s.run(run).unwrap().status.as_str(), s.task(t.id).unwrap().tree), ("lost", 1));
    let t = task(&s, "no repository", "x", "true", "");
    assert_eq!(new_worktree(&s, &t).unwrap_err().to_string(), format!("{} has no repository, and so no worktree", t.label));
}
