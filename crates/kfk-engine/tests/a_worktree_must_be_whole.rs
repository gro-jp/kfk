mod common;
use common::*;
use std::path::Path;

/// A repository is never taken for a plain directory, in which the agent would work on the repository's own files;
/// nor for another around it. Where the repository a task names is not there, where git does not accept it or knows
/// it as one without a work tree, and where git cannot be run, the task's place cannot be decided, and nothing is
/// made in its stead.
#[test]
fn a_repository_is_not_taken_for_a_plain_directory() {
    let _g = env_lock();
    let s = Store::temp();
    let named = |dir: &str| Task { repo: dir.to_string(), ..task(&s, "names a directory", "x", "true", "") };
    let refused = |dir: &str| workdir(&s, &named(dir)).unwrap_err().to_string();
    let k = fs::canonicalize(&s.kh).unwrap().to_string_lossy().into_owned();
    // the repository the task names is not there (a volume that is not mounted)
    let gone = format!("{k}/no-such-repo");
    assert_eq!(refused(&gone), format!("the task's repository is not there: {gone}"));
    // a directory that is in a repository by the look of it, which git does not accept: the message says by what
    // (what git says of it is its own, and differs from one git to the next: here only that it is passed on)
    let odd = format!("{k}/odd/inside");
    fs::create_dir_all(&odd).unwrap();
    let by = |why: &str, by: &str| why.strip_prefix(&format!("{odd} is in a git repository by {by}, and git does not accept it: ")).is_some_and(|gits| !gits.trim().is_empty());
    fs::write(format!("{k}/odd/.git"), "gitdir: /nonexistent/kfk-test\n").unwrap();
    assert!(by(&refused(&odd), &format!("{k}/odd/.git")), "{}", refused(&odd));
    // the same where the `.git` is a link to a git directory that is away
    fs::remove_file(format!("{k}/odd/.git")).unwrap();
    std::os::unix::fs::symlink("/nonexistent/kfk-test/repo.git", format!("{k}/odd/.git")).unwrap();
    assert!(by(&refused(&odd), &format!("{k}/odd/.git")), "{}", refused(&odd));
    // through a link to the directory as well
    std::os::unix::fs::symlink(&odd, format!("{k}/link")).unwrap();
    assert!(refused(&format!("{k}/link")).contains(&format!("is in a git repository by {k}/odd/.git, ")));
    // a repository without a work tree: the agent would work among its objects and refs
    let bare = format!("{k}/bare.git");
    assert!(git(&k, &["init", "-q", "--bare", &bare]).0);
    assert!(refused(&bare).starts_with(&format!("{bare} is in a git repository that has no work tree (a bare one, or the inside of a `.git`): ")));
    // and one that git will not open (here: told to open no bare repository it is not pointed at) is one by its
    // looks, also from inside it
    let inside = format!("{bare}/refs/heads");
    {
        let _w = with(&[("GIT_CONFIG_COUNT", "1"), ("GIT_CONFIG_KEY_0", "safe.bareRepository"), ("GIT_CONFIG_VALUE_0", "explicit")]);
        assert!(refused(&bare).starts_with(&format!("{bare} is in a git repository by {bare}, and git does not accept it: ")), "{}", refused(&bare));
        assert!(refused(&inside).starts_with(&format!("{inside} is in a git repository by {bare}, and git does not accept it: ")), "{}", refused(&inside));
    }
    // a repository that is damaged, inside another: git passes over it, and the agent would work in the outer one
    let outer = repo(&s);
    let inner = format!("{}/inner", fs::canonicalize(&outer).unwrap().display());
    fs::create_dir_all(format!("{inner}/.git")).unwrap();
    assert_eq!(refused(&inner), format!("{inner} is in a git repository by {inner}/.git, which git passes over for the one around it: is it whole?"));
    // a directory of a repository that has none of its own is in that repository
    let part = format!("{outer}/part");
    fs::create_dir_all(&part).unwrap();
    let t = named(&part);
    assert_eq!((workdir(&s, &t).unwrap(), toplevel(&part).unwrap()), (wt(&s, &t), Some(top(&outer))));
    // git cannot be run at all
    let g = named(&outer);
    std::env::set_var("PATH", "/nonexistent");
    let without = workdir(&s, &g);
    std::env::set_var("PATH", &_g.1);
    let why = without.unwrap_err().to_string();
    assert!(why.starts_with("git could not be run (") && why.ends_with(&format!("so {outer} cannot be told from a plain directory")), "{why}");
    assert!(!Path::new(&wt(&s, &g)).exists() && !Path::new(&format!("{k}/work")).exists(), "nothing was made in its stead");
    // The repository is the one the task names, whatever the environment says of another (a kfk started from inside
    // a git hook has these); and what git says beside its answer is not taken for part of the answer.
    let made = {
        let _w = with(&[("GIT_DIR", "/nonexistent/kfk-test"), ("GIT_WORK_TREE", "/nonexistent/kfk-test"), ("GIT_INDEX_FILE", "/nonexistent/kfk-test/index"), ("GIT_TRACE", "1")]);
        workdir(&s, &g)
    };
    let common = common_dir(&top(&outer));
    assert!(common.is_some() && common_dir("/nonexistent/kfk-test").is_none());
    assert_eq!((made.unwrap(), state(&wt(&s, &g), common.as_deref())), (wt(&s, &g), State::Whole), "made in the repository the task names, and whole");
}

/// What is in no repository is a plain directory, and stays one: whatever is above it that only looks like part of a
/// repository, and as far up as git itself was told to look.
#[test]
fn a_plain_directory_is_not_taken_for_a_repository() {
    let _g = env_lock();
    let s = Store::temp();
    let k = fs::canonicalize(&s.kh).unwrap().to_string_lossy().into_owned();
    let plain = |dir: &str| workdir(&s, &Task { repo: dir.to_string(), ..task(&s, "a plain directory", "x", "true", "") });
    let dir = format!("{k}/a/b/plain");
    fs::create_dir_all(&dir).unwrap();
    assert_eq!(plain(&dir).unwrap(), dir);
    // below a directory with a file HEAD; and with all that a bare repository has, but a HEAD that names nothing
    fs::write(format!("{k}/a/HEAD"), "ref: refs/heads/main\n").unwrap();
    assert_eq!(plain(&dir).unwrap(), dir);
    fs::create_dir_all(format!("{k}/a/objects")).unwrap();
    fs::create_dir_all(format!("{k}/a/refs")).unwrap();
    fs::write(format!("{k}/a/HEAD"), "the head of the department\n").unwrap();
    assert_eq!(plain(&dir).unwrap(), dir);
    fs::write(format!("{k}/a/HEAD"), format!("{}\n", "0a".repeat(20))).unwrap();
    assert!(plain(&dir).unwrap_err().to_string().starts_with(&format!("{dir} is in a git repository that has no work tree")), "which a commit's id does: {:?}", plain(&dir));
    let _w = with(&[("GIT_CONFIG_COUNT", "1"), ("GIT_CONFIG_KEY_0", "safe.bareRepository"), ("GIT_CONFIG_VALUE_0", "explicit")]);
    assert!(plain(&dir).unwrap_err().to_string().contains(&format!(" by {k}/a, ")), "also where git will not open it");
    drop(_w);
    // below a repository that git was told not to look up into
    let (home, below) = (format!("{k}/home"), format!("{k}/home/x/plain"));
    fs::create_dir_all(&below).unwrap();
    assert!(git(&home, &["init", "-q"]).0);
    assert_eq!(toplevel(&below).unwrap(), Some(home.clone()));
    let _w = with(&[("GIT_CEILING_DIRECTORIES", &home)]);
    assert_eq!((toplevel(&below).unwrap(), plain(&below).unwrap()), (None, below));
}

/// A task that has a worktree is not put to work in a plain directory because its repository has gone from where it
/// was: its earlier attempts' work is in the worktree.
#[test]
fn a_task_with_a_worktree_does_not_go_on_in_a_plain_directory() {
    let _g = env_lock();
    let s = Store::temp();
    let r = repo(&s);
    let t = task(&s, "its repository goes away", "x", "true", &r);
    let at = workdir(&s, &t).unwrap();
    fs::rename(&r, format!("{r}-moved")).unwrap();
    fs::create_dir_all(&r).unwrap();
    assert_eq!(workdir(&s, &t).unwrap_err().to_string(), format!("{r} is not a git repository now, and the task has a worktree that was made from one: {at}. If the task is to work in the plain directory: kfk task clear-worktree {} --anyway", t.label));
    // a task without a repository has nothing to do with what is in the place a worktree of it would have
    let free = task(&s, "no repository", "x", "true", "");
    fs::create_dir_all(wt(&s, &free)).unwrap();
    assert_eq!((worktree_unfinished(&s, &free, false), workdir(&s, &free).unwrap()), (None, format!("{}/work/{}", s.kh, free.slug())));
    // nor one that names a plain directory, with something there that was never a worktree
    let plain = Task { repo: r.clone(), ..task(&s, "a plain directory", "x", "true", "") };
    fs::create_dir_all(wt(&s, &plain)).unwrap();
    assert_eq!((worktree_unfinished(&s, &plain, false), workdir(&s, &plain).unwrap()), (None, r));
}

/// What git itself leaves: while `git worktree add` is at work the worktree is there and is not finished, and it
/// stays so when that git is killed outright with all it had started. Nor is it whole when that git was asked to
/// stop first and was cut short over taking its work apart: its lock is the first thing it takes off, and the
/// worktree's index the last thing it would have written.
#[test]
fn a_worktree_that_git_has_not_finished_is_not_one_to_work_in() {
    let _g = env_lock();
    let s = Store::temp();
    let (r, making, go) = slow_to_check_out(&s);
    let _let_go = LetGo(go.clone());
    let t = task(&s, "half-made", "x", "true", &r);
    let at = wt(&s, &t);
    let mut git_add = adding(&s, &t, &r);
    until("git is in the middle of making the worktree", || Path::new(&making).exists());
    let u = worktree_unfinished(&s, &t, false).expect("not finished");
    assert_eq!(u.why, format!("git has not finished making the worktree {at}, or was stopped while it did: {}/locked is there", admin(&at)));
    assert_eq!((u.what_to_do.as_str(), u.at_most), (format!("If no git is at work on it any more: kfk task clear-worktree {0} moves it away (nothing is deleted). Then: kfk task reopen {0}", t.label).as_str(), None));
    assert_eq!(workdir(&s, &t).unwrap_err().to_string(), format!("{}. {}", u.why, u.what_to_do));
    unsafe { libc::killpg(git_add.id() as i32, libc::SIGKILL) };
    git_add.wait().unwrap();
    assert_eq!((worktree_unfinished(&s, &t, false), Path::new(&format!("{at}/file.txt")).exists()), (Some(u), false), "the same for good, and half-made");
    let files = admin(&at);
    fs::remove_file(format!("{files}/locked")).unwrap();
    let u = worktree_unfinished(&s, &t, false).expect("not whole");
    assert_eq!(u.why, format!("{at} is not a whole worktree: of its administrative files in {files} these are missing or empty: index"));
    assert_eq!((u.what_to_do, u.at_most), (format!("kfk task clear-worktree {0} moves it away (nothing is deleted); or, if its repository was moved: git -C '{1}' worktree repair '{at}'. Then: kfk task reopen {0}", t.label, top(&r)), Some(10.0)));
}

/// A whole worktree has all of its administrative files, with something in each, and no lock: without any one of
/// them, or with one that is empty, it is not one to work in.
#[test]
fn a_whole_worktree_has_all_of_its_administrative_files_and_no_lock() {
    let _g = env_lock();
    let s = Store::temp();
    let r = repo(&s);
    let t = task(&s, "whole", "x", "true", &r);
    let at = workdir(&s, &t).unwrap();
    let files = admin(&at);
    assert_eq!((state(&at, None), worktree_unfinished(&s, &t, false)), (State::Whole, None));
    for file in ["HEAD", "commondir", "gitdir", "index"] {
        let (it, was) = (format!("{files}/{file}"), fs::read(format!("{files}/{file}")).unwrap());
        let not = State::Other(format!("{at} is not a whole worktree: of its administrative files in {files} these are missing or empty: {file}"));
        fs::write(&it, "").unwrap();
        assert_eq!(state(&at, None), not);
        fs::remove_file(&it).unwrap();
        assert_eq!(state(&at, None), not);
        fs::write(&it, was).unwrap();
        assert_eq!(state(&at, None), State::Whole);
    }
    // locked by hand: it says so, and how to unlock it; with a quote in a path, as a shell reads it
    assert!(git(&r, &["worktree", "lock", "--reason", "mine, keep", &at]).0);
    let u = worktree_unfinished(&s, &t, false).expect("locked");
    assert_eq!((u.why, u.what_to_do, u.at_most), (format!("the worktree {at} is whole, and locked ({files}/locked is there)"), format!("To unlock it: git -C '{}' worktree unlock '{at}'. Then: kfk task reopen {}", top(&r), t.label), Some(10.0)));
    assert_eq!(State::Locked("x".into()).unfinished(&t, "/it's/here", "/wt").unwrap().what_to_do, format!("To unlock it: git -C '/it'\\''s/here' worktree unlock '/wt'. Then: kfk task reopen {}", t.label));
    assert!(git(&r, &["worktree", "unlock", &at]).0 && workdir(&s, &t).unwrap() == at);
    // a directory that git did not make
    let other = task(&s, "not a worktree", "x", "true", &r);
    fs::create_dir_all(wt(&s, &other)).unwrap();
    assert!(workdir(&s, &other).unwrap_err().to_string().starts_with(&format!("{0} is not a worktree that git has made: there is no `.git` in it that names one. kfk task clear-worktree ", wt(&s, &other))));
    // names that are relative, as git writes them when it is told to
    fs::write(format!("{at}/.git"), format!("gitdir: ../../repo/.git/worktrees/{}\n", t.slug())).unwrap();
    fs::write(format!("{files}/gitdir"), format!("../../../../wt/{}/.git\n", t.slug())).unwrap();
    assert_eq!((state(&at, common_dir(&r).as_deref()), workdir(&s, &t).unwrap()), (State::Whole, at.clone()));
    // a worktree that was moved with its data home: where it was there is nothing now, and it is still the one
    fs::write(format!("{files}/gitdir"), "/nonexistent/kfk-test/wt/T1/.git\n").unwrap();
    assert_eq!(state(&at, common_dir(&r).as_deref()), State::Whole);
}

/// Whose administrative files they are. A copy of a worktree has the original's, and work in it would go to the
/// original's index and branch. And a task that was filed against one repository and corrected to another does not
/// go on in a worktree of the first.
#[test]
fn a_worktree_of_another_is_not_worked_in() {
    let _g = env_lock();
    let s = Store::temp();
    let r = repo(&s);
    let (a, b) = (task(&s, "the original", "x", "true", &r), task(&s, "a copy", "x", "true", &r));
    let at = workdir(&s, &a).unwrap();
    assert!(std::process::Command::new("cp").args(["-R", &at, &wt(&s, &b)]).status().unwrap().success());
    let real = |p: &str| fs::canonicalize(p).unwrap().display().to_string();
    assert_eq!(workdir(&s, &b).unwrap_err().to_string().split(". ").next().unwrap(), format!("{} has the administrative files of another worktree: {} names {}/.git", wt(&s, &b), admin(&at), real(&at)));
    assert_eq!(workdir(&s, &a).unwrap(), at);
    // the same task, in another repository
    let other = format!("{}/other", s.kh);
    assert!(git(&s.kh, &["clone", "-q", &r, &other]).0);
    let moved_on = Task { repo: other.clone(), ..a.clone() };
    assert_eq!(workdir(&s, &moved_on).unwrap_err().to_string().split(". ").next().unwrap(), format!("{at} is a worktree of another repository: {}/.git", real(&r)));
    // (which is told by asking git, where the attempt's place is decided; a look between does not ask it)
    assert_eq!(worktree_unfinished(&s, &moved_on, false), None);
    // a worktree of its repository whose administrative files are gone is neither
    fs::remove_dir_all(admin(&at)).unwrap();
    assert!(workdir(&s, &a).unwrap_err().to_string().starts_with(&format!("{at} is not a whole worktree: of its administrative files in ")));
    // the repository was moved: the mending that the message names makes it whole again, with what was in it
    let m = task(&s, "its repository is moved", "x", "true", &r);
    let at = workdir(&s, &m).unwrap();
    fs::write(format!("{at}/not-committed.txt"), "kept\n").unwrap();
    let moved = format!("{}/moved", s.kh);
    fs::rename(&r, &moved).unwrap();
    let m = Task { repo: moved.clone(), ..m };
    let u = worktree_unfinished(&s, &m, false).expect("its administrative files are not where its `.git` says");
    assert!(u.what_to_do.contains(&format!("; or, if its repository was moved: git -C '{}' worktree repair '{at}'. Then: ", top(&moved))), "{}", u.what_to_do);
    assert!(git(&top(&moved), &["worktree", "repair", &at]).0);
    assert_eq!((workdir(&s, &m).unwrap(), fs::read_to_string(format!("{at}/not-committed.txt")).unwrap().as_str()), (at.clone(), "kept\n"));
}

/// A `git worktree add` says why it failed, of the one thing that was asked of it: the base that is not there, not
/// the branch that for want of a base was never made. One that failed over a hook of the repository's, after
/// everything was in place, has made the worktree.
#[test]
fn a_worktree_that_cannot_be_made_says_why() {
    let _g = env_lock();
    let s = Store::temp();
    let r = repo(&s);
    let bad = Task { base: "no-such-base".into(), ..task(&s, "bad base", "x", "true", &r) };
    let why = workdir(&s, &bad).unwrap_err().to_string();
    assert!(why.starts_with("git worktree add failed: ") && why.contains("no-such-base"), "{why}");
    let hook = format!("{r}/.git/hooks/post-checkout");
    fs::write(&hook, "#!/bin/sh\necho no such tool here >&2\nexit 2\n").unwrap();
    fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
    let t = task(&s, "a hook fails", "x", "true", &r);
    assert_eq!(workdir(&s, &t).unwrap(), wt(&s, &t), "made, and whole");
    // its branch is there already (its worktree was cleared away): attached again
    fs::remove_file(&hook).unwrap();
    let again = task(&s, "its branch is there", "x", "true", &r);
    assert!(git(&r, &["branch", &format!("kfk/{}", again.slug())]).0);
    let at = workdir(&s, &again).unwrap();
    assert_eq!(git(&at, &["branch", "--show-current"]).1, format!("kfk/{}", again.slug()));
}
