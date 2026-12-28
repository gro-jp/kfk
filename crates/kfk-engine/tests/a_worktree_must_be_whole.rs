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
    assert_eq!(made.unwrap(), wt(&s, &g));
    whole(&g, &wt(&s, &g), &common_dir(&top(&outer)).unwrap()).expect("made in the repository the task names, and whole");
    let why = common_dir("/nonexistent/kfk-test").unwrap_err().to_string();
    assert!(why.starts_with("git could not say where the repository of /nonexistent/kfk-test is: ") && !why.ends_with(": "), "{why}");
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
    assert_eq!(workdir(&s, &t).unwrap_err().to_string(), format!("{r} is not a git repository now, and the task has a worktree whose repository has gone: {at}. Is its volume there?"));
    // also one that was given another worktree, which is not made yet
    assert!(s.next_tree(&t, 1, &[], "kfk/x").unwrap());
    assert!(workdir(&s, &s.task(t.id).unwrap()).unwrap_err().to_string().contains(&format!("whose repository has gone: {at}. ")));
    // where that repository is still there, the task was corrected to the plain directory
    fs::remove_dir(&r).unwrap();
    fs::rename(format!("{r}-moved"), &r).unwrap();
    let corrected = format!("{}/corrected", s.kh);
    fs::create_dir_all(&corrected).unwrap();
    s.set_field(t.id, "repo", &corrected).unwrap();
    assert_eq!(workdir(&s, &s.task(t.id).unwrap()).unwrap(), corrected);
    // (also where only git's records of the worktree are gone)
    let (records, kept) = (admin(&at), format!("{}/records", s.kh));
    fs::rename(&records, &kept).unwrap();
    assert_eq!(workdir(&s, &s.task(t.id).unwrap()).unwrap(), corrected);
    fs::rename(&kept, &records).unwrap();
    fs::rename(&r, format!("{r}-moved")).unwrap();
    fs::create_dir_all(&r).unwrap();
    // a task without a repository has nothing to do with what is in the place a worktree of it would have
    let free = task(&s, "no repository", "x", "true", "");
    fs::create_dir_all(wt(&s, &free)).unwrap();
    assert_eq!((worktree_unfinished(&s, &free, false), workdir(&s, &free).unwrap()), (None, format!("{}/work/{}", s.kh, free.slug())));
    // nor one that names a plain directory, with something there that was never a worktree
    let plain = Task { repo: r.clone(), ..task(&s, "a plain directory", "x", "true", "") };
    fs::create_dir_all(wt(&s, &plain)).unwrap();
    assert_eq!((worktree_unfinished(&s, &plain, false), workdir(&s, &plain).unwrap()), (None, r));
}

/// why there is no place for the task to work, without what can be done about it
fn why(s: &Store, t: &Task) -> String {
    let said = workdir(s, t).unwrap_err().to_string();
    said.strip_suffix(&format!(". kfk task new-worktree {0} gives the task another one and leaves this as it is; then kfk task reopen {0}", t.label)).unwrap_or_else(|| panic!("{said}")).to_string()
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
    let not = NotWhole(format!("git has not finished making the worktree {at}, or was stopped while it did"));
    assert_eq!((worktree_unfinished(&s, &t, false), why(&s, &t)), (Some(not.clone()), not.0.clone()));
    assert!(workdir(&s, &t).unwrap_err().is::<NotWhole>(), "which a runner waits for");
    unsafe { libc::killpg(git_add.id() as i32, libc::SIGKILL) };
    git_add.wait().unwrap();
    assert_eq!((worktree_unfinished(&s, &t, false), Path::new(&format!("{at}/file.txt")).exists()), (Some(not), false), "the same for good, and half-made");
    let files = admin(&at);
    // (also where its index is there: git is not done before it has taken its lock off)
    fs::write(format!("{files}/index"), "x").unwrap();
    assert_eq!(why(&s, &t), format!("git has not finished making the worktree {at}, or was stopped while it did"));
    fs::remove_file(format!("{files}/index")).unwrap();
    fs::remove_file(format!("{files}/locked")).unwrap();
    assert_eq!(worktree_unfinished(&s, &t, false), Some(NotWhole(format!("{at} is not a whole worktree: of its administrative files in {files} these are missing or empty: index"))));
}

/// A whole worktree has all of its administrative files, with something in each: without any one of them, or with one
/// that is empty, it is not one to work in. A lock on one that has them all is somebody's, who wants it kept.
#[test]
fn a_whole_worktree_has_all_of_its_administrative_files() {
    let _g = env_lock();
    let s = Store::temp();
    let r = repo(&s);
    let t = task(&s, "whole", "x", "true", &r);
    let at = workdir(&s, &t).unwrap();
    let files = admin(&at);
    assert_eq!((not_whole(&at), worktree_unfinished(&s, &t, false)), (None, None));
    for file in ["HEAD", "commondir", "gitdir", "index"] {
        let (it, was) = (format!("{files}/{file}"), fs::read(format!("{files}/{file}")).unwrap());
        let not = Some(NotWhole(format!("{at} is not a whole worktree: of its administrative files in {files} these are missing or empty: {file}")));
        fs::write(&it, "").unwrap();
        assert_eq!(not_whole(&at), not);
        fs::remove_file(&it).unwrap();
        assert_eq!(not_whole(&at), not);
        fs::write(&it, was).unwrap();
        assert_eq!(not_whole(&at), None);
    }
    let head = fs::read_to_string(format!("{files}/HEAD")).unwrap();
    fs::remove_file(format!("{files}/HEAD")).unwrap();
    std::os::unix::fs::symlink(head.trim().strip_prefix("ref: ").unwrap(), format!("{files}/HEAD")).unwrap();
    assert_eq!((not_whole(&at), git(&at, &["branch", "--show-current"]).1), (None, format!("kfk/{}", t.slug())), "as git writes it when it is told to");
    assert!(git(&r, &["worktree", "lock", "--reason", "mine, keep", &at]).0);
    assert_eq!((worktree_unfinished(&s, &t, false), workdir(&s, &t).unwrap()), (None, at.clone()), "locked, and worked in");
    assert!(git(&r, &["worktree", "unlock", &at]).0 && git(&r, &["worktree", "lock", &at]).0);
    assert_eq!(workdir(&s, &t).unwrap(), at, "with no reason given as well");
    assert!(git(&r, &["worktree", "unlock", &at]).0);
    // a directory that git did not make; and what is no directory at all
    let other = task(&s, "not a worktree", "x", "true", &r);
    fs::create_dir_all(wt(&s, &other)).unwrap();
    assert_eq!(why(&s, &other), format!("{0} is not a worktree that git has made: there is no `.git` in it that names one", wt(&s, &other)));
    let file = task(&s, "not a directory", "x", "true", &r);
    fs::write(wt(&s, &file), "x").unwrap();
    assert!(why(&s, &file).starts_with("git worktree add failed: fatal: "), "{}", why(&s, &file));
    // names that are relative, as git writes them when it is told to
    fs::write(format!("{at}/.git"), format!("gitdir: ../../repo/.git/worktrees/{}\n", t.slug())).unwrap();
    fs::write(format!("{files}/gitdir"), format!("../../../../wt/{}/.git\n", t.slug())).unwrap();
    assert_eq!((not_whole(&at), workdir(&s, &t).unwrap()), (None, at.clone()));
    // a worktree that was moved with its data home: where it was there is nothing now, and it is still the one
    fs::write(format!("{files}/gitdir"), "/nonexistent/kfk-test/wt/T1/.git\n").unwrap();
    assert_eq!(workdir(&s, &t).unwrap(), at);
    // which is not so of another task's that was moved into its place
    fs::write(format!("{files}/gitdir"), "/nonexistent/kfk-test/wt/T10/.git\n").unwrap();
    assert_eq!(why(&s, &t), format!("{at} has the administrative files of another worktree (/nonexistent/kfk-test/wt/T10/.git)"));
}

/// Whose administrative files they are. A copy of a worktree has the original's, and work in it would go to the
/// original's index and branch: another task's, or the same task's of a data home that was copied. And a task that
/// was filed against one repository and corrected to another does not go on in a worktree of the first.
#[test]
fn a_worktree_of_another_is_not_worked_in() {
    let _g = env_lock();
    let s = Store::temp();
    let r = repo(&s);
    let (a, b) = (task(&s, "the original", "x", "true", &r), task(&s, "a copy", "x", "true", &r));
    let at = workdir(&s, &a).unwrap();
    let copied = |to: &str| assert!(std::process::Command::new("cp").args(["-R", &at, to]).status().unwrap().success());
    let real = |p: &str| fs::canonicalize(p).unwrap().display().to_string();
    copied(&wt(&s, &b));
    assert_eq!(why(&s, &b), format!("{} has the administrative files of another worktree ({}/.git)", wt(&s, &b), real(&at)));
    assert!(!workdir(&s, &b).unwrap_err().is::<NotWhole>(), "which no wait would mend");
    let home = Store::temp();
    let same = task(&home, "the same task, in a copy of the data home", "x", "true", &r);
    fs::create_dir_all(format!("{}/wt", home.kh)).unwrap();
    copied(&wt(&home, &same));
    assert_eq!((same.slug(), why(&home, &same)), (a.slug(), format!("{} has the administrative files of another worktree ({}/.git)", wt(&home, &same), real(&at))));
    assert_eq!(workdir(&s, &a).unwrap(), at);
    // the same task, in another repository
    let other = format!("{}/other", s.kh);
    assert!(git(&s.kh, &["clone", "-q", &r, &other]).0);
    let corrected = Task { repo: other.clone(), ..a.clone() };
    let said = why(&s, &corrected);
    assert!(said.starts_with(&format!("{at} is a worktree of another repository than the task names now (")) && said.contains(&a.slug()), "{said}");
    // (which is told by asking git, where the attempt's place is decided; a look between does not ask it)
    assert_eq!(worktree_unfinished(&s, &corrected, false), None);
    // where git cannot say whose it is, it is not worked in either
    git_is(&s, &_g.1, "*--git-common-dir*) exit 1;;");
    let cannot = workdir(&s, &corrected);
    std::env::set_var("PATH", &_g.1);
    assert!(cannot.unwrap_err().to_string().starts_with("git could not say where the repository of "));
    // a worktree of its repository whose administrative files are gone is neither
    fs::remove_dir_all(admin(&at)).unwrap();
    assert!(why(&s, &a).starts_with(&format!("{at} is not a whole worktree: of its administrative files in ")));
}

/// A git that makes a worktree goes on when the runner that started it dies, and finishes: the worktree is whole then,
/// and stays. (Through a pipe it would end over the next word it has to say, and take the worktree apart.) And what a
/// hook of the repository's leaves at work does not keep the runner.
#[test]
fn a_git_whose_runner_dies_finishes_the_worktree() {
    let _g = env_lock();
    let s = Store::temp();
    let (r, making, go) = slow_to_check_out(&s);
    let _let_go = LetGo(go.clone());
    let t = task(&s, "its runner dies", "x", "true", &r);
    let mut runner = placing(&s, &t);
    until("git is in the middle of making the worktree", || Path::new(&making).exists());
    let gits: Vec<_> = kfk_util::below(runner.id() as i64);
    runner.kill().unwrap();
    runner.wait().unwrap();
    assert!(!gits.is_empty() && worktree_unfinished(&s, &t, false).is_some());
    fs::write(&go, "").unwrap();
    until("git is done", || gits.iter().all(|(pid, at)| kfk_util::started(*pid) != Some(*at)));
    assert_eq!((workdir(&s, &t).unwrap(), fs::read_to_string(format!("{}/file.txt", wt(&s, &t))).unwrap().as_str()), (wt(&s, &t), "whole\n"));
    let hook = format!("{r}/.git/hooks/post-checkout");
    fs::write(&hook, "#!/bin/sh\nsleep 20 &\n").unwrap();
    fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
    let t = task(&s, "a hook leaves something at work", "x", "true", &r);
    let began = std::time::Instant::now();
    assert!(workdir(&s, &t).is_ok() && began.elapsed() < std::time::Duration::from_secs(15), "{:?}", began.elapsed());
}

/// A worktree that cannot be made is tried for some seconds, not over and over where each try takes long; and no more
/// once its attempt was stopped.
#[test]
fn a_worktree_is_tried_to_be_made_for_a_time() {
    let _g = env_lock();
    let s = Store::temp();
    let r = repo(&s);
    let tries = format!("{}/tries", s.kh);
    let tried = || fs::read_to_string(&tries).unwrap_or_default().lines().count();
    git_is(&s, &_g.1, &format!("*worktree\\ add*) echo x >> '{tries}'; sleep 6; echo 'fatal: no' >&2; exit 1;;"));
    assert!(workdir(&s, &task(&s, "slow to fail", "x", "true", &r)).is_err());
    assert_eq!(tried(), 2, "the second began within ten seconds of the first, a third would not have");
    git_is(&s, &_g.1, &format!("*worktree\\ add*) echo x >> '{tries}'; echo 'fatal: no' >&2; exit 1;;"));
    assert!(workdir(&s, &task(&s, "quick to fail", "x", "true", &r)).is_err());
    assert_eq!(tried(), 7);
    let wanted = || tried() < 9;
    assert!(workdir_while(&s, &task(&s, "stopped meanwhile", "x", "true", &r), &wanted).is_err());
    assert_eq!(tried(), 9);
    std::env::set_var("PATH", &_g.1);
}

/// What an attempt's work is on is told by the worktree it worked in, not by the name it was given.
#[test]
fn what_an_attempts_work_is_on_is_told_by_its_worktree() {
    let _g = env_lock();
    let s = Store::temp();
    let r = repo(&s);
    let t = task(&s, "x", "x", "true", &r);
    let at = workdir(&s, &t).unwrap();
    let on = || work_is_on(&s, &s.task(t.id).unwrap(), &at);
    assert_eq!(on(), format!("branch kfk/{}, ", t.slug()));
    assert!(git(&at, &["branch", "-m", "a-better-name"]).0);
    let _w = with(&[("GIT_TRACE", "1")]);
    assert_eq!(on(), "branch a-better-name, ", "and not what git says beside it");
    drop(_w);
    assert!(git(&at, &["checkout", "-q", "--detach"]).0);
    assert_eq!(on(), format!("commit {}, ", git(&at, &["rev-parse", "--short", "HEAD"]).1));
    // an attempt of a runner from before worked in the first one, though the task is on another
    assert!(s.next_tree(&t, 1, &[], "kfk/x").unwrap() && !on().is_empty());
    assert_eq!((work_is_on(&s, &t, &r), work_is_on(&s, &t, "/nonexistent/kfk-test")), (String::new(), String::new()));
    fs::remove_dir_all(admin(&at)).unwrap();
    assert_eq!(on(), "");
}

/// Several worktrees can be made at once in one repository, from a branch of a remote's as well. A git that is at it
/// keeps the others out for a moment; that is not the end of their tasks.
#[test]
fn several_worktrees_are_made_at_once_in_one_repository() {
    let _g = env_lock();
    let s = Store::temp();
    let r = repo(&s);
    let clone = format!("{}/clone", s.kh);
    assert!(git(&s.kh, &["clone", "-q", &r, &clone]).0);
    let base = git(&clone, &["rev-parse", "--abbrev-ref", "origin/HEAD"]).1;
    let tasks: Vec<Task> = (0..10).map(|n| Task { base: base.clone(), ..task(&s, &format!("at once {n}"), "x", "true", &clone) }).collect();
    let at_once: Vec<_> = tasks.iter().cloned().map(|t| (s.kh.clone(), t)).map(|(home, t)| std::thread::spawn(move || workdir(&Store::open(&home).unwrap(), &t).map_err(|e| e.to_string()))).collect();
    let made: Vec<_> = at_once.into_iter().map(|it| it.join().unwrap()).collect();
    assert_eq!(made, tasks.iter().map(|t| Ok(wt(&s, t))).collect::<Vec<_>>());
    // their branches follow nothing: git's configuration was not written to
    assert!(!git(&clone, &["config", "--get-regexp", "branch\\.kfk/.*"]).0);
    // one that git keeps from being made for a moment (here: by what a git that has only just begun leaves there)
    let begun = format!("{clone}/.git/worktrees/just-begun");
    fs::create_dir_all(&begun).unwrap();
    fs::write(format!("{begun}/gitdir"), format!("{}/just-begun/.git\n", s.kh)).unwrap();
    fs::write(format!("{begun}/commondir"), "").unwrap();
    let t = task(&s, "kept out for a moment", "x", "true", &clone);
    assert!(!git(&clone, &["worktree", "list"]).0, "git is stopped by it");
    let gone = std::thread::spawn(move || { std::thread::sleep(std::time::Duration::from_millis(900)); fs::remove_dir_all(begun).unwrap(); });
    assert_eq!(workdir(&s, &t).unwrap(), wt(&s, &t));
    gone.join().unwrap();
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
    assert_eq!(why, format!("git worktree add failed: fatal: invalid reference: refs/heads/no-such-base. Its base, no-such-base, is not there: kfk task set {0} base=<a branch or a commit>; then kfk task reopen {0}", bad.label));
    // What git advises is about its own records, and can cost other worktrees: it is left out.
    let gone = task(&s, "its worktree was deleted by hand", "x", "true", &r);
    let at = workdir(&s, &gone).unwrap();
    fs::remove_dir_all(&at).unwrap();
    let why = workdir(&s, &gone).unwrap_err().to_string();
    assert!(git(&r, &["worktree", "add", &at, &format!("kfk/{}", gone.slug())]).1.contains("prune"), "git advises it");
    assert!(why.starts_with("git worktree add failed: fatal: ") && why.contains("missing but already registered worktree") && !why.contains("prune") && !why.contains("add -f") && why.ends_with(&another(&gone)), "{why}");
    // its branch is in use elsewhere
    let used = task(&s, "its branch is in use", "x", "true", &r);
    assert!(git(&r, &["worktree", "add", "-q", "-b", &format!("kfk/{}", used.slug()), &format!("{}/elsewhere", s.kh)]).0);
    assert!(workdir(&s, &used).unwrap_err().to_string().ends_with(&another(&used)));
    // what git is stopped by in the whole repository, no other worktree helps against; nor is a branch taken not to be
    // there when git cannot be asked for it
    let stuck = format!("{r}/.git/worktrees/stuck");
    fs::create_dir_all(&stuck).unwrap();
    fs::write(format!("{stuck}/gitdir"), "/nonexistent/kfk-test/.git\n").unwrap();
    fs::write(format!("{stuck}/commondir"), "").unwrap();
    let stopped = task(&s, "git is stopped", "x", "true", &r);
    let why = workdir(&s, &stopped).unwrap_err().to_string();
    assert!(why.contains("worktrees/stuck/commondir") && !why.contains("kfk task"), "{why}");
    fs::remove_dir_all(&stuck).unwrap();
    let cannot = has_branch("/nonexistent/kfk-test", "x").unwrap_err().to_string();
    assert!(cannot.starts_with("git could not say whether /nonexistent/kfk-test has a branch x: fatal: "), "{cannot}");
    // a repository that git refuses is passed on without git's advice to change its configuration
    let refused = format!("{}/refused", s.kh);
    fs::create_dir_all(format!("{refused}/.git")).unwrap();
    git_is(&s, &_g.1, "*rev-parse*) printf 'fatal: detected dubious ownership\\nTo add an exception, call:\\n\\tgit config --global x\\n' >&2; exit 128;;");
    let cannot = toplevel(&refused);
    std::env::set_var("PATH", &_g.1);
    let cannot = cannot.unwrap_err().to_string();
    assert!(cannot.ends_with("git does not accept it: fatal: detected dubious ownership"), "{cannot}");
    // what is none of git's own words is passed on whole
    let t = s.task(s.add_task(&Task { base: "no-such-base".into(), ..task(&s, "a git that is not git", "x", "true", &r) }).unwrap()).unwrap();
    assert!(git(&r, &["branch", &format!("kfk/{}", t.slug())]).0, "(its branch is there: its base does not matter)");
    git_is(&s, &_g.1, "*worktree\\ add*) echo \"not today ($LANGUAGE)\" >&2; exit 1;;");
    let cannot = workdir(&s, &t);
    std::env::set_var("PATH", &_g.1);
    assert_eq!(cannot.unwrap_err().to_string(), "git worktree add failed: not today (en)", "for which nothing is advised that would not help");
    // a repository without a commit has no base to give
    let empty = format!("{}/empty", s.kh);
    assert!(git(&s.kh, &["init", "-q", &empty]).0);
    let none = workdir(&s, &task(&s, "no commit", "x", "true", &empty)).unwrap_err().to_string();
    assert!(none.ends_with(&format!(". There is no commit in {} yet", top(&empty))), "{none}");
    // its progress is not part of a reason, nor is what is not UTF-8 in its way
    assert_eq!(kfk_engine::why("Updating files:  60%\rUpdating files: 100%\rerror: no space\nhint: free some"), "error: no space");
    git_is(&s, &_g.1, "*worktree\\ add*) printf 'fatal: f\\374r alle' >&2; exit 1;;");
    let cannot = workdir(&s, &t);
    std::env::set_var("PATH", &_g.1);
    assert_eq!(cannot.unwrap_err().to_string(), "git worktree add failed: fatal: f\u{fffd}r alle");
    let hook = format!("{r}/.git/hooks/post-checkout");
    fs::write(&hook, "#!/bin/sh\nprintf 'f\\374r alle' >&2\n").unwrap();
    fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(workdir(&s, &t).unwrap(), wt(&s, &t), "made, and whole");
    let hook = format!("{r}/.git/hooks/post-checkout");
    fs::write(&hook, "#!/bin/sh\necho no such tool here >&2\nexit 2\n").unwrap();
    fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
    let t = task(&s, "a hook fails", "x", "true", &r);
    assert_eq!(workdir(&s, &t).unwrap(), wt(&s, &t), "made, and whole");
    // its branch is there already: attached again
    fs::remove_file(&hook).unwrap();
    let again = task(&s, "its branch is there", "x", "true", &r);
    assert!(git(&r, &["branch", &format!("kfk/{}", again.slug())]).0);
    let at = workdir(&s, &again).unwrap();
    assert_eq!(git(&at, &["branch", "--show-current"]).1, format!("kfk/{}", again.slug()));
}
