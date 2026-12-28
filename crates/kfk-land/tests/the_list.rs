//! what `kfk land` says of finished work, against repositories with an `origin` of the test's own
mod common;
use common::*;

#[test]
fn work_that_is_done_and_its_own_is_ready() {
    let s = Store::temp();
    let r = checkout(&s, "app");
    assert_eq!(said(&all(&s)), format!("no finished work is waiting to land\n{YOURS}"));
    let m = ticket(&s, "milestone", "invoices in any currency, with a title that is a good deal longer than sixty", None, &r);
    let t = done(&s, &m, &r);
    ran(&r, &["branch", "feat/x", &of(&t)]);
    close(&s, &m, "feat/x");
    let sha = short(&r, "feat/x");
    let objects = || fs::read_dir(format!("{r}/.git/objects")).unwrap().count();
    let before = objects();
    assert_eq!(said(&all(&s)), format!("{r} -> acme/app (main as fetched 0s ago)\n  ready      M-1  feat/x at {sha}, 1 commit | invoices in any currency, with a title that is a good dea...\n{YOURS}"));
    // asked for by name it comes with its commits
    let l = one(&s, &m);
    assert_eq!((&l.repos[0].rows[0].log, &l.repos[0].rows[0].commit), (&vec![format!("{sha} t@t work of T-1")], &ran(&r, &["rev-parse", "feat/x"])));
    assert!(said(&l).contains(&format!("\n             {sha} t@t work of T-1\n")));
    // nothing is written into the repository, or left beside the store: also not what a kfk left that was stopped
    let left = || fs::read_dir(&s.kh).unwrap().filter(|e| e.as_ref().unwrap().file_name().to_string_lossy().starts_with("land.")).count();
    fs::create_dir_all(format!("{}/land.999999999/ab", s.kh)).unwrap();
    all(&s);
    assert_eq!((objects(), left()), (before, 0));
    // the branch went on, or went away: what is on record is still there
    ran(&r, &["branch", "-f", "feat/x", "main"]);
    assert_eq!(stands(&s, &m), (State::Ready, vec![format!("the branch is at {} now: what is on record is what is meant here", short(&r, "main"))]));
    ran(&r, &["branch", "-D", "feat/x"]);
    assert_eq!(stands(&s, &m), (State::Ready, vec!["the branch is gone, and its commit is still there".into()]));
    // a hook of the repository's that a push would run, wherever it keeps them; and a main that was not pushed
    ran(&r, &["config", "core.hooksPath", ".husky"]);
    fs::create_dir_all(format!("{r}/.husky")).unwrap();
    let hook = format!("{r}/.husky/pre-push");
    fs::write(&hook, "").unwrap();
    ran(&r, &["merge", "-q", "--ff-only", &of(&t)]);
    // (git runs none that is not a program)
    assert_eq!(stands(&s, &m).1[1..], ["it is on your main already, which origin does not have yet"]);
    fs::set_permissions(&hook, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    assert_eq!(stands(&s, &m).1[1..], ["it is on your main already, which origin does not have yet", "a push runs a hook of the repository's (pre-push)"]);
    // put on record again long after it was closed
    ran(&r, &["branch", "feat/x", &of(&t)]);
    branch_on_record(&s, &m, "feat/x", None).unwrap();
    s.c.execute("update landings set at=at+60", []).unwrap();
    assert_eq!(stands(&s, &m).1[0], "put on record after it was closed: its check has not run since (kfk task done M-1 runs it)");
}

#[test]
fn what_is_not_done_or_not_any_longer_is_not_yet_to_land_and_says_why() {
    let s = Store::temp();
    let r = checkout(&s, "app");
    let g = ticket(&s, "goal", "a goal", None, "");
    let m = ticket(&s, "milestone", "invoices", Some(g.id), &r);
    let t = done(&s, &m, &r);
    ran(&r, &["branch", "feat/x", &of(&t)]);
    branch_on_record(&s, &m, "feat/x", None).unwrap();
    assert!(said(&all(&s)).contains(&format!("\n  not yet    M-1  feat/x at {}, 1 commit | invoices\n", short(&r, "feat/x"))));
    let not_yet = |why: &str| assert_eq!(stands(&s, &m), (State::NotYet, vec![why.to_string()]));
    let set = |t: &Task, status: &str, result: &str| s.set_status(t.id, status, Some(result)).unwrap();
    not_yet("its own check has not passed: kfk task done M-1");
    set(&m, "blocked", "needs owner: merge it\nand more");
    not_yet("it is blocked: needs owner: merge it");
    set(&m, "todo", "");
    let more = ticket(&s, "", "more", Some(m.id), &r);
    not_yet("a task beneath it can start");
    s.claim(more.id, i64::from(std::process::id())).unwrap();
    not_yet("it is at work");
    let cancel = "T-2 failed or is blocked beneath it: kfk task cancel <ticket> for each whose work is not needed";
    set(&more, "failed", "");
    not_yet(cancel);
    // closed over what failed it is for a person to look at; over what is open it is not done
    set(&m, "done", "");
    assert_eq!(stands(&s, &m), held(cancel));
    set(&more, "todo", "");
    not_yet("there is open work beneath it");
    set(&more, "cancelled", "");
    assert_eq!(stands(&s, &m), ready());
    // a task that is done after it was closed: its check has not seen that
    s.c.execute("update events set ts=ts-60", []).unwrap();
    s.c.execute("update tasks set updated=updated-60", []).unwrap();
    set(&more, "done", "");
    not_yet("T-2 was done after it was closed: kfk task done M-1 runs its check again");
    set(&m, "done", "");
    assert_eq!(stands(&s, &m), ready());
    // (one whose attempt passed before that, and which was only written to since, is not done after it)
    s.c.execute("insert into runs(task,attempt,slot,model,effort,status,started,ended) values(?1,1,0,'m','e','pass',0,1)", [t.id]).unwrap();
    set(&t, "done", "said better");
    assert_eq!(stands(&s, &m), ready());
    // its check is run again, and refuses it: it is done no longer, though that is what its ticket says
    s.event(Some(m.id), "done-refused", "check exit 1");
    not_yet("its check was run again and refused it (check exit 1): kfk task done M-1");
    set(&m, "done", "");
    assert_eq!(stands(&s, &m), ready());
    // paused, or dropped, itself or what it is for; and opened again
    s.pause(g.id, How::Finish).unwrap();
    not_yet("G-1 is paused");
    s.resume(g.id).unwrap();
    set(&g, "cancelled", "");
    not_yet("G-1 was dropped");
    set(&g, "todo", "");
    set(&m, "todo", "");
    not_yet("its own check has not passed: kfk task done M-1");
    set(&m, "failed", "");
    not_yet("it is failed");
}

#[test]
fn what_git_cannot_answer_is_said_in_the_row_it_is_about() {
    let s = Store::temp();
    let r = checkout(&s, "app");
    let m = milestone(&s, &r);
    let t = done(&s, &m, &r);
    ran(&r, &["branch", "feat/x", &of(&t)]);
    close(&s, &m, "feat/x");
    let sha = short(&r, "feat/x");
    // origin has a main branch by another name; or was never fetched
    ran(&r, &["update-ref", "refs/remotes/origin/trunk", "main"]);
    ran(&r, &["update-ref", "-d", "refs/remotes/origin/main"]);
    assert_eq!(stands(&s, &m), held(&format!("the main branch of origin is not known here: git -C {r}/.git remote set-head origin --auto")));
    assert!(said(&all(&s)).starts_with(&format!("{r} -> acme/app\n  held       M-1  feat/x at {sha} | invoices\n")));
    ran(&r, &["update-ref", "-d", "refs/remotes/origin/trunk"]);
    assert_eq!(stands(&s, &m), held(&format!("origin was never fetched here: git -C {r}/.git fetch origin")));
    // it was fetched in a worktree, and once more in the checkout, where that failed
    ran(&workdir(&s, &t).unwrap(), &["fetch", "-q", "origin"]);
    fs::write(format!("{r}/.git/FETCH_HEAD"), "").unwrap();
    assert!(all(&s).repos[0].fetched.is_some());
    // (one of another remote's branch of that name says nothing of origin's)
    let note = format!("{r}/.git/worktrees/T1/FETCH_HEAD");
    fs::write(&note, "0123456789012345678901234567890123456789\t\tbranch 'main' of https://example.com/upstream/app\n").unwrap();
    assert_eq!(all(&s).repos[0].fetched, None);
    assert!(said(&all(&s)).starts_with(&format!("{r} -> acme/app (main and when it was fetched is not known)\n")));
    // its commit is not there any more; there is no remote; the repository is gone
    s.c.execute("update landings set sha='0123456789012345678901234567890123456789'", []).unwrap();
    assert_eq!(stands(&s, &m), held(&format!("commit 0123456 is not in the repository any more, so whether it landed cannot be told: kfk task branch M-1 '' --repo {r} takes it off the record")));
    ran(&r, &["branch", "-f", "feat/x", &of(&t)]);
    close(&s, &m, "feat/x");
    ran(&r, &["remote", "remove", "origin"]);
    let none = "the repository has no remote called origin, so there is nowhere to send it".to_string();
    assert_eq!(stands(&s, &m), (State::NoRemote, vec![none.clone()]));
    assert!(said(&all(&s)).starts_with(&format!("{r}\n  no remote  M-1  feat/x at {sha} | invoices\n")));
    s.set_status(m.id, "todo", None).unwrap();
    assert_eq!(stands(&s, &m), (State::NotYet, vec!["its own check has not passed: kfk task done M-1".into(), none]));
    fs::rename(&r, format!("{r}-moved")).unwrap();
    assert_eq!(stands(&s, &m).1[1], format!("the repository is not there: {r}/.git (where that is for good, kfk task branch M-1 '' --repo {r} takes it off the record)"));
}

#[test]
fn a_repository_whose_path_git_would_read_as_two_is_asked_all_the_same() {
    let s = Store::temp();
    let r = checkout(&s, "a:\"b\"");
    let m = milestone(&s, &r);
    let t = done(&s, &m, &r);
    ran(&r, &["branch", "feat/x", &of(&t)]);
    close(&s, &m, "feat/x");
    assert_eq!(stands(&s, &m), ready());
}

#[test]
fn a_repository_without_a_checkout_of_its_own_is_one_whatever_worktree_the_work_was_put_on_record_in() {
    let s = Store::temp();
    let r = checkout(&s, "app");
    let bare = format!("{}/beside/.git", s.kh);
    ran(&r, &["clone", "-q", "--bare", &r, &bare]);
    ran(&bare, &["config", "core.logAllRefUpdates", "true"]);
    let trees: Vec<String> = ["a", "b"].iter().map(|n| { let at = format!("{}/beside/{n}", s.kh); ran(&bare, &["worktree", "add", "-q", &at]); at }).collect();
    for (at, branch) in trees.iter().zip(["feat/a", "feat/b"]) {
        let m = milestone(&s, at);
        let t = done(&s, &m, at);
        ran(&bare, &["branch", branch, &of(&t)]);
        close(&s, &m, branch);
    }
    // (such a clone keeps nothing of what origin has, until it is told to)
    let keep = format!("git -C {bare} config --replace-all remote.origin.fetch '+refs/heads/*:refs/remotes/origin/*' && git -C {bare} fetch origin");
    let bare = fs::canonicalize(&bare).unwrap().to_str().unwrap().to_string();
    let keep = keep.replace(&format!("{}/beside/.git", s.kh), &bare);
    let first = all(&s).repos[0].rows[0].notes.clone();
    assert_eq!(first, [format!("not all of what origin has is kept here: {keep}")]);
    assert!(std::process::Command::new("sh").args(["-c", &keep]).status().unwrap().success());
    assert_eq!(all(&s).repos.iter().map(|r| r.rows.iter().map(|r| r.state).collect::<Vec<_>>()).collect::<Vec<_>>(), [[State::Ready; 2]]);
    fs::rename(&trees[0], format!("{}-away", trees[0])).unwrap();
    assert!(all(&s).repos[0].top.ends_with("/beside/b"));
}

#[test]
fn words_and_versions_and_addresses() {
    for (url, name) in [("https://github.com/acme/app.git", "acme/app"), ("git@github.com:acme/app.git", "acme/app"), ("https://me:secret@example.com/app/", "example.com/app"), ("ssh://git@host:22/acme/app", "acme/app"), ("app", "app")] {
        assert_eq!(slug(url), name);
    }
    let heads = ["main", "feat/a", "v2", "docs", "kfk/T1"];
    assert_eq!(named_in("Merged v2 and \"feat/a\" with docs into main; v2. kfk/T1", &heads), ["v2", "feat/a"]);
    assert!(git_is_enough("git version 2.39.5 (Apple Git-154)").is_ok() && git_is_enough("git version 3.0").is_ok());
    assert_eq!(git_is_enough("git version 2.38.1").unwrap_err().to_string(), "kfk land needs git 2.39 or later, and this is 2.38.1");
}

#[test]
fn in_a_bare_repository_a_worktree_that_is_there_is_named() {
    let s = Store::temp();
    let r = checkout(&s, "app");
    let bare = format!("{}/bare.git", s.kh);
    ran(&r, &["clone", "-q", "--bare", &format!("{}/acme/app.git", s.kh), &bare]);
    for args in [vec!["config", "remote.origin.fetch", "+refs/heads/*:refs/remotes/origin/*"], vec!["config", "core.logAllRefUpdates", "true"], vec!["fetch", "-q", "origin"]] {
        ran(&bare, &args);
    }
    let (kept, on) = (format!("{}/kept", s.kh), format!("{}/on", s.kh));
    ran(&bare, &["worktree", "add", "-q", "-b", "kept", &kept, "main"]);
    ran(&bare, &["worktree", "add", "-q", "-b", "feat/x", &on, "main"]);
    let m = milestone(&s, &on);
    let t = done(&s, &m, &on);
    merge(&on, &of(&t));
    close(&s, &m, "feat/x");
    let hook = format!("{bare}/hooks/pre-push");
    fs::create_dir_all(format!("{bare}/hooks")).unwrap();
    fs::write(&hook, "").unwrap();
    fs::set_permissions(&hook, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    // the worktree it was integrated in is removed, and then the other one
    let hooked = (State::Ready, vec!["a push runs a hook of the repository's (pre-push)".to_string()]);
    let top = || all(&s).repos[0].top.clone();
    let real = |at: &str| fs::canonicalize(at).unwrap().to_str().unwrap().to_string();
    assert_eq!((stands(&s, &m), top()), (hooked.clone(), real(&on)));
    let (gone, kept_at, task_at) = (real(&on), real(&kept), real(&workdir(&s, &t).unwrap()));
    ran(&bare, &["worktree", "remove", &on]);
    assert_eq!(stands(&s, &m), hooked);
    assert!([&kept_at, &task_at].contains(&&top()), "{}", top());
    ran(&bare, &["worktree", "remove", &kept]);
    ran(&bare, &["worktree", "remove", &task_at]);
    assert_eq!((stands(&s, &m), top()), (hooked, gone));
}

#[test]
fn what_failed_beneath_a_ticket_that_was_closed_holds_nothing() {
    let s = Store::temp();
    let r = checkout(&s, "app");
    let m = milestone(&s, &r);
    let t = done(&s, &m, &r);
    let part = ticket(&s, "", "a part", Some(t.id), &r);
    ran(&r, &["branch", "feat/x", &of(&t)]);
    close(&s, &m, "feat/x");
    s.set_status(part.id, "failed", None).unwrap();
    assert_eq!(stands(&s, &m), ready());
    s.set_status(t.id, "failed", None).unwrap();
    let (state, notes) = stands(&s, &m);
    assert_eq!((state, notes[0].as_str()), (State::Held, "T-1, T-1.1 failed or is blocked beneath it: kfk task cancel <ticket> for each whose work is not needed"));
}
