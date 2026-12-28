mod common;
use common::*;
use kfk_store::Gate;
use std::path::Path;

/// the branch that a worktree is on
fn branch(at: &str) -> String {
    git(at, &["branch", "--show-current"]).1
}

/// An attempt of the task is placed, has a process, and fails its check. While it is running, the task is not given
/// another worktree, whoever asks.
fn attempt_at(s: &Store, t: &Task) -> String {
    assert!(s.claim(t.id, me()).unwrap());
    let Gate::Started { run, .. } = s.begin_run(t.id, me(), 1, "sonnet", "medium", &[]).unwrap() else { panic!() };
    let wd = place(s, run).unwrap();
    assert!(s.admit(run, me()).unwrap());
    assert_eq!(new_worktree(s, t).unwrap_err().to_string(), format!("an attempt of {0} is running (kfk task pause {0} --stop ends it, and kfk task resume {0} lets the task go on)", t.label));
    s.run_end(run, "fail", Some(1), "x").unwrap();
    s.set_status(t.id, "todo", None).unwrap();
    wd
}

/// makes the task's worktree one that cannot be worked in, and gives the task another; what the command says
fn another_said(s: &Store, t: &Task) -> String {
    let at = worktree_of(s, &s.task(t.id).unwrap());
    if Path::new(&at).is_dir() { unfinish(&at) } else { fs::create_dir_all(&at).unwrap() }
    new_worktree(s, t).unwrap()
}
/// the same: where its branch begins
fn another_begins_at(s: &Store, t: &Task) -> String {
    let said = another_said(s, t);
    let at = [": made now, at ", ": its next attempt makes it, at "].iter().find_map(|m| said.split(m).nth(1)).unwrap_or_else(|| panic!("{said}"));
    at.split(". ").next().unwrap().split("; ").next().unwrap().to_string()
}

/// The task is given another worktree, with a branch that begins where its attempts' work is. What there was stays as
/// it is, with what was not committed and what git has on record of it; the agent that goes on is told where it is.
#[test]
fn what_there_was_stays_as_it_is() {
    let _g = env_lock();
    let s = Store::temp();
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, &GOOD.replace("echo good > out.txt", "echo good > \"good-$(basename $PWD).txt\"")));
    s.set_cfg("worktree_wait_s", "0").unwrap();
    let r = repo(&s);
    let t = task(&s, "has worked", "x", "ls good-*-2.txt", &r);
    s.set_field(t.id, "max_attempts", "1").unwrap();
    assert!(s.claim(t.id, me()).unwrap());
    run_task(&s, t.id).unwrap();
    let first = wt(&s, &t);
    assert_eq!(s.task(t.id).unwrap().status, "failed");
    fs::write(format!("{first}/not-committed.txt"), "kept\n").unwrap();
    unfinish(&first);
    let before = git(&r, &["worktree", "list", "--porcelain"]).1;
    s.set_status(t.id, "todo", None).unwrap();
    let said = new_worktree(&s, &t).unwrap();
    assert_eq!(git(&r, &["worktree", "list", "--porcelain"]).1, before, "the command changes nothing that git has on record");
    let second = format!("{first}-2");
    // (where each of the two branches began is on record: the second at the work on the first)
    let begun: Vec<(String, String)> = s.starts_of(t.id).unwrap().into_iter().map(|b| (b.branch, b.sha)).collect();
    let sha = |rev: String| git(&r, &["rev-parse", &rev]).1;
    assert_eq!(begun, [(format!("kfk/{}", t.slug()), sha("HEAD".into())), (format!("kfk/{}-2", t.slug()), sha(format!("kfk/{}", t.slug())))]);
    // (committed by hand in the old worktree afterwards, once its index is back; what was not committed stays so)
    finish(&first);
    fs::write(format!("{first}/after.txt"), "x").unwrap();
    assert!(git(&first, &["add", "after.txt"]).0 && git(&first, &["-c", "user.email=t@t", "-c", "user.name=t", "commit", "-q", "-m", "by hand"]).0);
    unfinish(&first);
    let before = git(&r, &["worktree", "list", "--porcelain"]).1; // (its HEAD has moved on)
    assert_eq!(said, format!("{0}: its next attempt works in {second}, on a branch of its own, kfk/{1}-2: made now, at kfk/{1}; what is committed there from now on is not in it. What is in {first} stays as it is; what was not committed there is not in the new one.", t.label, t.slug()));
    assert_eq!(s.events(Some(t.id), &["new-worktree"], 9).unwrap().into_iter().map(|e| e.3).collect::<Vec<_>>(), [format!("{second} (kfk/{}-2)", t.slug())]);
    assert!(s.claim(t.id, me()).unwrap());
    run_task(&s, t.id).unwrap();
    let x = s.task(t.id).unwrap();
    assert!(x.status == "done" && x.result.starts_with(&format!("branch kfk/{}-2, check passed", t.slug())), "{}", x.result);
    assert_eq!((x.tree, worktree_of(&s, &x), branch(&second)), (1, second.clone(), format!("kfk/{}-2", t.slug())));
    assert!(Path::new(&format!("{second}/good-{}.txt", t.slug())).exists(), "it began where the work was");
    assert!(!Path::new(&format!("{second}/after.txt")).exists(), "what was committed there after the command is not in it");
    assert_eq!(fs::read_to_string(format!("{first}/not-committed.txt")).unwrap(), "kept\n");
    assert!(Path::new(&format!("{}/index-away", admin(&first))).exists() && git(&r, &["worktree", "list", "--porcelain"]).1.contains(before.trim()));
    let runs = s.runs_of(t.id).unwrap();
    let told = fs::read_to_string(format!("{}/prompt.md", runs[1].dir)).unwrap();
    assert!(told.contains(&format!("## An earlier attempt worked in another place\nIt worked in {first}. What it did not commit on the task's branch is only there: look, but do not work there.\n")) && told.contains("## A previous attempt failed the check. Its output"), "{told}");
    // also one that was stopped, which has no check to show
    s.c.execute("update runs set check_rc=null", []).unwrap();
    let told = prompt(&s, &t, runs[1].id, &second);
    assert!(told.contains("## An earlier attempt worked in another place") && !told.contains("previous attempt"), "{told}");
    // in the same worktree, also when the data home was moved meanwhile, it is told of that one
    let told = |wd: &str| { s.c.execute("update runs set check_rc=1, wd=?1", [wd]).unwrap(); prompt(&s, &t, runs[1].id, &second) };
    let here = told(&format!("/nonexistent/kfk-test/wt/{}-2", t.slug()));
    assert!(here.contains("## A previous attempt left this work tree and failed the check. Its output") && !here.contains("another place"), "{here}");
    // (which a directory of that name elsewhere is not)
    assert!(told(&format!("/nonexistent/kfk-test/work/{}-2", t.slug())).contains("another place"));
    // and one that never had a process worked nowhere
    s.c.execute("update runs set pid=null", []).unwrap();
    assert!(!prompt(&s, &t, runs[1].id, &second).contains("another place"));
}

/// Another worktree is given only to a task that can have one, and not where the one it has is whole: no work is left
/// behind for nothing.
#[test]
fn it_is_given_only_where_it_helps() {
    let _g = env_lock();
    let s = Store::temp();
    let r = repo(&s);
    let refused = |t: &Task| new_worktree(&s, t).unwrap_err().to_string();
    let t = task(&s, "not made yet", "x", "true", &r);
    let at = workdir(&s, &t).unwrap();
    assert_eq!(refused(&t), format!("the worktree of {}, {at}, is whole: its next attempt works there", t.label));
    let free = task(&s, "no repository", "x", "true", "");
    assert_eq!(refused(&free), format!("{} works in no git repository, and so in no worktree", free.label));
    let plain = format!("{}/plain", s.kh);
    fs::create_dir_all(&plain).unwrap();
    let plain = task(&s, "a plain directory", "x", "true", &plain);
    assert!(refused(&plain).contains(" works in no git repository"));
    let m = s.task(s.add_task(&Task { title: "a milestone".into(), class: "impl".into(), kind: "milestone".into(), owner: "o1".into(), repo: r.clone(), ..Default::default() }).unwrap()).unwrap();
    assert_eq!(refused(&m), format!("{} is a milestone that is todo: no attempt of it needs a worktree", m.label));
    unfinish(&at);
    s.set_status(t.id, "cancelled", None).unwrap();
    assert_eq!(refused(&t), format!("{} is a task that is cancelled: no attempt of it needs a worktree", t.label));
    s.set_status(t.id, "todo", None).unwrap();
    // its repository is away, or git cannot list its worktrees: nothing is made up
    fs::rename(&r, format!("{r}-away")).unwrap();
    assert_eq!(refused(&t), format!("the task's repository is not there: {r}"));
    fs::rename(format!("{r}-away"), &r).unwrap();
    git_is(&s, &_g.1, "*worktree\\ list*) echo 'fatal: not now' >&2; exit 128;;");
    let cannot = refused(&t);
    std::env::set_var("PATH", &_g.1);
    assert!(cannot.starts_with("git cannot list the worktrees of ") && cannot.ends_with(": fatal: not now (docs/troubleshooting.md, `git worktree` commands fail)"), "{cannot}");
    assert_eq!((s.task(t.id).unwrap().tree, s.task(m.id).unwrap().tree), (0, 0));
    // its base is not there: its next attempt says so, as it did before, and goes on when it is corrected
    let bad = s.task(s.add_task(&Task { base: "no-such-base".into(), ..task(&s, "bad base", "x", "true", &r) }).unwrap()).unwrap();
    fs::create_dir_all(wt(&s, &bad)).unwrap();
    assert!(new_worktree(&s, &bad).unwrap().contains(": its next attempt makes it, at its base, no-such-base. "));
    let made = || workdir(&s, &s.task(bad.id).unwrap());
    let said = made().unwrap_err().to_string();
    assert!(said.ends_with(&format!(". Its base, no-such-base, is not there: kfk task set {0} base=<a branch or a commit>; then kfk task reopen {0}", bad.label)), "{said}");
    s.set_field(bad.id, "base", "HEAD").unwrap();
    assert_eq!(made().unwrap(), format!("{}-2", wt(&s, &bad)));
    // of several that ask at once, one is answered
    let ask: Vec<_> = (0..6).map(|_| { let (home, t) = (s.kh.clone(), t.clone()); std::thread::spawn(move || new_worktree(&Store::open(&home).unwrap(), &t).is_ok()) }).collect();
    assert_eq!((ask.into_iter().map(|it| it.join().unwrap()).filter(|ok| *ok).count(), s.task(t.id).unwrap().tree >= 1), (1, true));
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
    assert!(t.slug() == same.slug() && why.starts_with("git worktree add failed: fatal: ") && why.ends_with(&another(&t)), "{why}");
    fs::create_dir_all(format!("{}-2", wt(&s, &t))).unwrap();
    std::os::unix::fs::symlink("/nonexistent/kfk-test", format!("{}-3", wt(&s, &t))).unwrap();
    assert!(git(&r, &["branch", &format!("kfk/{}-4", t.slug())]).0);
    let said = new_worktree(&s, &t).unwrap();
    assert!(said.contains(&format!("kfk/{}-5: its next attempt makes it, at its base, HEAD. ", t.slug())), "{said}");
    let t = s.task(t.id).unwrap();
    let mine = workdir(&s, &t).unwrap();
    assert_eq!((mine.as_str(), Path::new(&format!("{mine}/theirs.txt")).exists()), (format!("{}-5", wt(&s, &t)).as_str(), false));
    // a task whose attempts worked in one repository, corrected to another that has a branch of that name
    let other = format!("{}/other", s.kh);
    assert!(git(&s.kh, &["clone", "-q", &r, &other]).0);
    let t = task(&s, "corrected", "x", "true", &r);
    let first = attempt_at(&s, &t);
    assert!(git(&other, &["branch", &format!("kfk/{}", t.slug())]).0);
    s.set_field(t.id, "repo", &other).unwrap();
    let said = new_worktree(&s, &t).unwrap();
    assert!(said.contains(": its next attempt makes it, at its base, HEAD. "), "{said}");
    assert_eq!(branch(&first), format!("kfk/{}", t.slug()));
}

/// The branch is made by the attempt that makes the worktree: a base that was corrected meanwhile is heeded, and so is a
/// branch that is gone again (it was integrated and removed, or the repository was corrected). It follows nothing, and
/// is not a remote's of that name.
#[test]
fn its_branch_is_made_with_it() {
    let _g = env_lock();
    let s = Store::temp();
    let r = repo(&s);
    let clone = format!("{}/clone", s.kh);
    assert!(git(&s.kh, &["clone", "-q", &r, &clone]).0);
    let made = |t: &Task| workdir(&s, &s.task(t.id).unwrap()).unwrap();
    let t = task(&s, "its base is corrected", "x", "true", &clone);
    fs::create_dir_all(wt(&s, &t)).unwrap();
    new_worktree(&s, &t).unwrap();
    assert!(!git(&clone, &["rev-parse", "--verify", "--quiet", &format!("kfk/{}-2", t.slug())]).0);
    let right = format!("{}/right", s.kh);
    assert!(git(&clone, &["worktree", "add", "-q", "-b", "right", &right]).0);
    fs::write(format!("{right}/right.txt"), "x").unwrap();
    commit(&right);
    s.set_field(t.id, "base", "right").unwrap();
    assert!(Path::new(&format!("{}/right.txt", made(&t))).exists());
    // done there, integrated and cleared away by hand, with a branch of that name at the remote: begun anew
    let there = attempt_at(&s, &t);
    assert!(git(&clone, &["push", "-q", "origin", &format!("kfk/{}-2", t.slug())]).0);
    assert!(git(&clone, &["worktree", "remove", "--force", &there]).0 && git(&clone, &["branch", "-D", &format!("kfk/{}-2", t.slug())]).0);
    s.set_field(t.id, "base", "HEAD").unwrap();
    let again = made(&t);
    assert_eq!((again.as_str(), branch(&again), Path::new(&format!("{again}/right.txt")).exists()), (there.as_str(), format!("kfk/{}-2", t.slug()), false));
    assert!(!git(&clone, &["config", "--get-regexp", "branch\\.kfk/.*"]).0);
    // (nor does it begin where an earlier one was left, which the last attempt did not work on)
    assert!(git(&clone, &["branch", &format!("kfk/{}", t.slug()), "right"]).0 && git(&clone, &["worktree", "remove", "--force", &again]).0 && git(&clone, &["branch", "-D", &format!("kfk/{}-2", t.slug())]).0);
    assert!(!Path::new(&format!("{}/right.txt", made(&t))).exists());
    // a git that cannot be asked for a moment does not make it begin elsewhere
    let t = task(&s, "git fails once", "x", "true", &clone);
    let at = attempt_at(&s, &t);
    fs::write(format!("{at}/work.txt"), "x").unwrap();
    commit(&at);
    fs::remove_file(format!("{at}/.git")).unwrap(); // (so that only its branch says where the work is)
    new_worktree(&s, &t).unwrap();
    assert!(git(&clone, &["branch", "-D", &format!("kfk/{}-2", t.slug())]).0, "(made by the command: here the attempt is to make it)");
    fs::remove_dir_all(&at).unwrap();
    let once = format!("{}/once", s.kh);
    git_is(&s, &_g.1, &format!("*refs/heads/kfk/{}*) [ -e '{once}' ] || {{ case \"$*\" in *-2) ;; *) touch '{once}'; exit 128;; esac; }};;", t.slug()));
    let at = workdir(&s, &s.task(t.id).unwrap());
    std::env::set_var("PATH", &_g.1);
    assert!(Path::new(&once).exists() && Path::new(&format!("{}/work.txt", at.unwrap())).exists());
}

/// The last attempt that worked in one of the task's worktrees says where the next one begins, whichever it was: not
/// one that was stopped before it had a process. Where its branch is gone, what its worktree is on.
#[test]
fn it_begins_where_the_last_attempt_worked() {
    let _g = env_lock();
    let s = Store::temp();
    let r = repo(&s);
    let t = task(&s, "given several", "x", "true", &r);
    let begins = || another_begins_at(&s, &t);
    assert_eq!(begins(), "its base, HEAD", "no attempt has worked anywhere");
    attempt_at(&s, &t); // in the second
    assert_eq!(begins(), format!("kfk/{}-2", t.slug()));
    assert_eq!(begins(), format!("kfk/{}-2", t.slug()), "nor in the third");
    let at = attempt_at(&s, &t); // in the fourth
    fs::write(format!("{at}/work.txt"), "x").unwrap();
    commit(&at);
    // (a tag of that name is not its branch)
    assert!(git(&r, &["tag", &format!("kfk/{}-4", t.slug())]).0);
    assert_eq!(begins(), format!("kfk/{}-4", t.slug()));
    assert!(Path::new(&format!("{}/work.txt", workdir(&s, &s.task(t.id).unwrap()).unwrap())).exists());
    // its branch was given another name by the agent
    let t = task(&s, "a better name", "x", "true", &r);
    let at = attempt_at(&s, &t);
    assert!(git(&at, &["branch", "-m", "a-better-name"]).0);
    commit(&at);
    let head = git(&at, &["rev-parse", "HEAD"]).1;
    // (what git says beside its answer is not part of it)
    let _w = with(&[("GIT_TRACE", "1")]);
    let said = another_said(&s, &t);
    drop(_w);
    assert!(said.contains(&format!(": made now, at {head}, where {at} is; ")) && !said.contains(" It is on "), "{said}");
    // it is on a branch that the agent made, beside the task's: that is said
    let t = task(&s, "on a topic branch", "x", "true", &r);
    let at = attempt_at(&s, &t);
    assert!(git(&at, &["checkout", "-q", "-b", "topic"]).0);
    unfinish(&at);
    let said = new_worktree(&s, &t).unwrap();
    assert!(said.contains(&format!(": made now, at kfk/{}; ", t.slug())) && said.ends_with(" It is on branch topic: that is not in the new one either."), "{said}");
    // (not by the original's files in a copy)
    let (a, b) = (task(&s, "the original", "x", "true", &r), task(&s, "a copy", "x", "true", &r));
    let (at, copy) = (attempt_at(&s, &a), attempt_at(&s, &b));
    assert!(git(&r, &["worktree", "remove", "--force", &copy]).0 && git(&r, &["branch", "-D", &format!("kfk/{}", b.slug())]).0);
    assert!(std::process::Command::new("cp").args(["-R", &at, &copy]).status().unwrap().success());
    let said = new_worktree(&s, &b).unwrap();
    assert!(said.contains(": its next attempt makes it, at its base, HEAD. ") && !said.contains(" It is on "), "nor by what the copy is on: {said}");
    // one that was stopped before it had a process worked nowhere
    let t = task(&s, "stopped over its place", "x", "true", &r);
    assert!(s.claim(t.id, me()).unwrap());
    let Gate::Started { run, .. } = s.begin_run(t.id, me(), 1, "sonnet", "medium", &[]).unwrap() else { panic!() };
    place(&s, run).unwrap();
    s.run_end(run, "paused", None, "").unwrap();
    s.set_status(t.id, "todo", None).unwrap();
    assert_eq!(another_begins_at(&s, &t), "its base, HEAD");
    // (a worktree that was corrected back: the attempts in between were elsewhere)
    let t = task(&s, "corrected and back", "x", "true", &r);
    attempt_at(&s, &t);
    let other = format!("{}/other", s.kh);
    assert!(git(&s.kh, &["clone", "-q", &r, &other]).0);
    s.set_field(t.id, "repo", &other).unwrap();
    assert_eq!(another_begins_at(&s, &t), "its base, HEAD");
    attempt_at(&s, &t);
    s.set_field(t.id, "repo", &r).unwrap();
    assert_eq!(another_begins_at(&s, &t), format!("kfk/{}", t.slug()));
    // (a worktree whose `commondir` is empty says nothing of its repository: it is not another's)
    let t = task(&s, "an empty commondir", "x", "true", &r);
    let at = attempt_at(&s, &t);
    fs::write(format!("{}/commondir", admin(&at)), "").unwrap();
    assert_eq!(begins_at(&s, &s.task(t.id).unwrap(), &top(&r)).unwrap().1, format!("kfk/{}", t.slug()));
    fs::write(format!("{}/commondir", admin(&at)), "../..\n").unwrap();
}

/// Where the worktree itself says nothing any more, the work is still found by its branch: its directory was deleted,
/// its `.git` or its administrative files are gone, or the repository was moved.
#[test]
fn the_work_is_found_when_the_worktree_is_not() {
    let _g = env_lock();
    let s = Store::temp();
    let r = repo(&s);
    type Lose = fn(&str);
    let lost: [(&str, Lose); 4] = [
        ("deleted by hand", |at| fs::remove_dir_all(at).unwrap()),
        ("its .git is gone", |at| fs::remove_file(format!("{at}/.git")).unwrap()),
        ("an empty HEAD", |at| { unfinish(at); fs::write(format!("{}/HEAD", admin(at)), "").unwrap() }),
        ("its records are gone", |at| fs::remove_dir_all(admin(at)).unwrap()),
    ];
    for (title, lose) in lost {
        let t = task(&s, title, "x", "true", &r);
        let at = attempt_at(&s, &t);
        lose(&at);
        let said = new_worktree(&s, &t).unwrap();
        assert!(said.contains(&format!(": made now, at kfk/{}; ", t.slug())), "{title}: {said}");
        assert_eq!(workdir(&s, &s.task(t.id).unwrap()).unwrap(), format!("{at}-2"), "{title}");
    }
    let t = task(&s, "its repository was moved", "x", "true", &r);
    let at = attempt_at(&s, &t);
    fs::rename(&r, format!("{r}-moved")).unwrap();
    s.set_field(t.id, "repo", &format!("{r}-moved")).unwrap();
    let said = new_worktree(&s, &t).unwrap();
    assert!(said.contains(&format!(": made now, at kfk/{}; ", t.slug())) && workdir(&s, &s.task(t.id).unwrap()).unwrap() == format!("{at}-2"), "{said}");
}

/// What git will not make again, and kfk cannot mend without touching git's records of other worktrees: the task goes
/// on in another one all the same, and its message says so.
#[test]
fn what_git_will_not_make_again_is_left() {
    let _g = env_lock();
    let s = Store::temp();
    let r = repo(&s);
    let make = |t: &Task| workdir(&s, &s.task(t.id).unwrap());
    let advised = |t: &Task| assert!(make(t).unwrap_err().to_string().ends_with(&another(t)), "{:?}", make(t));
    // deleted by hand: on record, and locked
    let t = task(&s, "deleted by hand", "x", "true", &r);
    let at = make(&t).unwrap();
    assert!(git(&r, &["worktree", "lock", &at]).0);
    fs::remove_dir_all(&at).unwrap();
    advised(&t);
    new_worktree(&s, &t).unwrap();
    assert_eq!(make(&t).unwrap(), format!("{at}-2"));
    // the same, and on a branch that the agent made
    let t = task(&s, "deleted on a topic branch", "x", "true", &r);
    let at = make(&t).unwrap();
    assert!(git(&at, &["checkout", "-q", "-b", "topic"]).0);
    fs::remove_dir_all(&at).unwrap();
    advised(&t);
    // its branch is checked out elsewhere (a worktree that was moved by hand)
    let t = task(&s, "moved by hand", "x", "true", &r);
    let at = make(&t).unwrap();
    assert!(git(&r, &["worktree", "move", &at, &format!("{}/elsewhere", s.kh)]).0);
    advised(&t);
    new_worktree(&s, &t).unwrap();
    assert_eq!((make(&t).unwrap(), branch(&format!("{}/elsewhere", s.kh))), (format!("{at}-2"), format!("kfk/{}", t.slug())));
    // a copy of another worktree
    let (a, b) = (task(&s, "the original", "x", "true", &r), task(&s, "a copy", "x", "true", &r));
    let at = make(&a).unwrap();
    assert!(std::process::Command::new("cp").args(["-R", &at, &wt(&s, &b)]).status().unwrap().success());
    advised(&b);
    new_worktree(&s, &b).unwrap();
    assert_eq!((make(&b).unwrap(), make(&a).unwrap(), branch(&at)), (format!("{}-2", wt(&s, &b)), at, format!("kfk/{}", a.slug())));
}

/// What is to begin where the task's branch was begins at the new one: a task that needs its work would otherwise start
/// without it, and pass. In the same repository, however its directory is written; and those that have begun already
/// are named.
#[test]
fn what_is_based_on_it_is_based_on_the_new_branch() {
    let _g = env_lock();
    let s = Store::temp();
    let r = repo(&s);
    fs::create_dir_all(format!("{r}/app")).unwrap();
    let t = task(&s, "needed by others", "x", "true", &r);
    let needs = |repo: &str, base: &str| s.task(s.add_task(&Task { title: "needs it".into(), spec: "x".into(), dod: "x".into(), chk: "true".into(), class: "impl".into(), repo: repo.into(), base: base.into(), ..Default::default() }).unwrap()).unwrap();
    let on = format!("kfk/{}", t.slug());
    let (a, b, done, dropped) = (needs(&r, &on), needs(&format!("{r}/app"), &format!("refs/heads/{on}")), needs(&r, &on), needs(&r, &on));
    let (running, begun, elsewhere, gone, not) = (needs(&r, &on), needs(&r, &on), needs(&format!("{}/elsewhere", s.kh), &on), needs("/nonexistent/kfk-test", &on), needs(&r, "main"));
    let left = needs(&r, &on);
    assert!(git(&s.kh, &["clone", "-q", &r, &format!("{}/elsewhere", s.kh)]).0 && git(&r, &["branch", &format!("kfk/{}", left.slug())]).0);
    s.set_status(b.id, "blocked", Some("x")).unwrap();
    s.set_status(done.id, "done", None).unwrap();
    s.set_status(dropped.id, "cancelled", None).unwrap();
    assert!(s.claim(running.id, me()).unwrap());
    assert!(git(&r, &["branch", &on]).0);
    attempt_at(&s, &begun); // (its own work is on its branch)
    fs::create_dir_all(wt(&s, &t)).unwrap();
    let said = new_worktree(&s, &t).unwrap();
    assert!(said.ends_with(&format!(" Based on it now, as on the branch before it: {}, {}, {}. Based on it now, but with a branch of its own already, which is worked on as it is: {}. Based on the branch before it, and begun already: {}, {}.", a.label, b.label, running.label, left.label, begun.label, gone.label)), "{said}");
    fs::create_dir_all(format!("{}-2", wt(&s, &t))).unwrap();
    // (one that is based on the first of them still is moved as well)
    s.set_field(a.id, "base", &on).unwrap();
    new_worktree(&s, &t).unwrap();
    let base = |x: &Task| s.task(x.id).unwrap().base;
    let now = format!("{on}-3");
    assert_eq!([&a, &b, &running, &left].map(base), [(); 4].map(|_| now.clone()));
    assert_eq!([&done, &dropped, &begun, &elsewhere, &gone].map(base), [(); 5].map(|_| on.clone()));
    assert_eq!((base(&t).as_str(), base(&not).as_str()), ("", "main"));
    assert_eq!(s.events(Some(b.id), &["note"], 9).unwrap().iter().map(|e| e.3.clone()).collect::<Vec<_>>().concat().matches("its base is kfk/").count(), 2);
    // one whose own work is gone (cleared away, as the docs say) begins at the new branch
    let cleared = needs(&r, &now);
    assert!(git(&r, &["branch", &now]).0); // (as T-1's next attempt would make it)
    let its = attempt_at(&s, &cleared);
    assert!(git(&r, &["worktree", "remove", "--force", &its]).0 && git(&r, &["branch", "-D", &format!("kfk/{}", cleared.slug())]).0);
    fs::create_dir_all(format!("{}-3", wt(&s, &t))).unwrap();
    let said = new_worktree(&s, &t).unwrap();
    let moved = said.split("as on the branch before it: ").nth(1).unwrap_or_default().split('.').next().unwrap_or_default().to_string();
    assert!(moved.split(", ").any(|l| l == cleared.label), "{said}");
    assert_eq!(base(&cleared), format!("{on}-4"));
    // and the next attempt of one that needs it begins there, also where that one was given another worktree meanwhile
    fs::create_dir_all(wt(&s, &a)).unwrap();
    new_worktree(&s, &a).unwrap();
    let first = workdir(&s, &s.task(t.id).unwrap()).unwrap();
    fs::write(format!("{first}/work.txt"), "x").unwrap();
    commit(&first);
    assert!(Path::new(&format!("{}/work.txt", workdir(&s, &s.task(a.id).unwrap()).unwrap())).exists());
}

/// Where the task's earlier work is, its new branch is made at once: what is based on it can begin there, also where
/// the task itself never runs again (it was done by hand, or dropped).
#[test]
fn a_branch_that_others_are_based_on_is_there() {
    let _g = env_lock();
    let s = Store::temp();
    let r = repo(&s);
    let t = task(&s, "done by hand afterwards", "x", "true", &r);
    let at = attempt_at(&s, &t);
    fs::write(format!("{at}/work.txt"), "x").unwrap();
    commit(&at);
    let needs = s.task(s.add_task(&Task { title: "needs it".into(), spec: "x".into(), dod: "x".into(), chk: "true".into(), class: "impl".into(), repo: r.clone(), base: format!("kfk/{}", t.slug()), ..Default::default() }).unwrap()).unwrap();
    unfinish(&at);
    assert!(new_worktree(&s, &t).unwrap().contains(&format!("as on the branch before it: {}.", needs.label)));
    s.set_status(t.id, "done", None).unwrap();
    assert!(Path::new(&format!("{}/work.txt", workdir(&s, &s.task(needs.id).unwrap()).unwrap())).exists());
    // where git cannot make it, nothing is changed, and git's reason is said
    let t = task(&s, "git cannot make the branch", "x", "true", &r);
    let at = attempt_at(&s, &t);
    unfinish(&at);
    git_is(&s, &_g.1, "*branch\\ --no-track*) echo 'fatal: no room' >&2; exit 128;;");
    let said = new_worktree(&s, &t);
    std::env::set_var("PATH", &_g.1);
    assert_eq!((said.unwrap_err().to_string(), s.task(t.id).unwrap().tree), (format!("git could not make the branch kfk/{0}-2 at kfk/{0}: fatal: no room", t.slug()), 0));
}

/// A runner that waits for the task's worktree goes on in the one the task is given meanwhile. An attempt whose runner
/// died does not keep a task from being given one.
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
    fs::create_dir_all(wt(&s, &t)).unwrap();
    assert!(s.claim(t.id, me()).unwrap());
    let Gate::Started { run, .. } = s.begin_run(t.id, me(), 1, "sonnet", "medium", &[]).unwrap() else { panic!() };
    s.c.execute("update runs set runner=99999999 where id=?1", [run]).unwrap();
    s.c.execute("update tasks set runner=99999999 where id=?1", [t.id]).unwrap();
    new_worktree(&s, &t).unwrap();
    assert_eq!((s.run(run).unwrap().status.as_str(), s.task(t.id).unwrap().tree), ("lost", 1));
}
