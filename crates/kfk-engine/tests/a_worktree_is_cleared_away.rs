mod common;
use common::*;
use kfk_store::Gate;
use std::path::Path;

/// where the worktree of a task was moved to, the nth time
fn aside(s: &Store, t: &Task, n: i64) -> String {
    format!("{}/cleared/{}-{n}", s.kh, t.slug())
}

/// what git has on record of a repository's worktrees
fn on_record(r: &str) -> Vec<String> {
    let mut v: Vec<String> = fs::read_dir(format!("{r}/.git/worktrees")).map(|d| d.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default();
    v.sort();
    v
}

/// What a git that was killed left half-made is cleared away, and the next attempt gets a whole worktree. Not while
/// that git is at work, which is told by the process that writes the files. Nothing is deleted, and nothing else of
/// the repository is touched: not the worktree of another task, nor one that is out of reach.
#[test]
fn what_is_half_made_is_cleared_away_and_nothing_else_is_touched() {
    let _g = env_lock();
    let s = Store::temp();
    let (r, making, go) = slow_to_check_out(&s);
    let _let_go = LetGo(go.clone());
    fs::write(&go, "").unwrap();
    let other = task(&s, "another task", "x", "true", &r);
    let others = workdir(&s, &other).unwrap();
    let away = format!("{}/away", s.kh);
    assert!(git(&r, &["worktree", "add", "-q", "--detach", &away]).0);
    fs::rename(&away, format!("{away}-unmounted")).unwrap();
    fs::remove_file(&making).unwrap();
    fs::remove_file(&go).unwrap();
    let t = task(&s, "half-made", "x", "true", &r);
    let mut git_add = adding(&s, &t, &r);
    until("git is in the middle of making the worktree", || Path::new(&making).exists());
    let why = clear_worktree(&s, &t, true).unwrap_err().to_string();
    let at_work = why.strip_prefix(&format!("someone is at work in {}: process ", wt(&s, &t))).unwrap_or_else(|| panic!("{why}"));
    let below = kfk_util::below(git_add.id() as i64);
    assert!(at_work.split(", ").all(|p| below.iter().any(|b| b.0.to_string() == p)), "{at_work} | {below:?}");
    unsafe { libc::killpg(git_add.id() as i32, libc::SIGKILL) };
    git_add.wait().unwrap();
    until("nobody is at work there", || kfk_util::inside(&wt(&s, &t)).is_empty());
    fs::write(format!("{}/mine.txt", wt(&s, &t)), "kept\n").unwrap();
    fs::write(&go, "").unwrap();
    let said = clear_worktree(&s, &t, false).unwrap();
    let to = aside(&s, &t, 1);
    assert!(said.starts_with(&format!("{}: its worktree was moved to {to} (nothing was deleted;", t.label)), "{said}");
    assert_eq!((fs::read_to_string(format!("{to}/mine.txt")).unwrap().as_str(), Path::new(&format!("{to}/.git")).exists(), Path::new(&format!("{to}/git-was")).exists()), ("kept\n", false, true));
    assert!(Path::new(&format!("{to}/git-admin-was/HEAD")).exists() && Path::new(&format!("{to}/git-admin-was/locked")).exists());
    assert_eq!(on_record(&r), [other.slug(), "away".to_string()], "what git has on record of the others is as it was");
    // the next attempt's is whole, on the same branch; and again
    let at = workdir(&s, &t).unwrap();
    assert_eq!((fs::read_to_string(format!("{at}/file.txt")).unwrap().as_str(), git(&at, &["branch", "--show-current"]).1), ("whole\n", format!("kfk/{}", t.slug())));
    fs::remove_file(format!("{}/index", admin(&at))).unwrap();
    assert!(clear_worktree(&s, &t, false).is_ok() && Path::new(&aside(&s, &t, 2)).is_dir() && workdir(&s, &t).is_ok());
    // the others are as they were: the one that was out of reach is back
    fs::rename(format!("{away}-unmounted"), &away).unwrap();
    assert!(workdir(&s, &other).unwrap() == others && git(&away, &["status", "--porcelain"]).0);
}

/// What git itself cannot clear: a git that was killed in its first moment can leave an empty `commondir`, and then
/// every `git worktree` command in that repository fails, for every task. And a worktree whose directory was
/// deleted is still on record, so that git will not make it again.
#[test]
fn what_git_will_not_clear_is_cleared_away() {
    let _g = env_lock();
    let s = Store::temp();
    let r = repo(&s);
    let (t, next) = (task(&s, "an empty commondir", "x", "true", &r), task(&s, "another", "x", "true", &r));
    let at = workdir(&s, &t).unwrap();
    for file in ["commondir", "index", "HEAD"] {
        fs::write(format!("{}/{file}", admin(&at)), "").unwrap();
    }
    fs::write(format!("{}/locked", admin(&at)), "initializing").unwrap();
    assert!(workdir(&s, &next).unwrap_err().to_string().contains("git worktree add failed: "), "every other task is stopped by it");
    clear_worktree(&s, &t, false).unwrap();
    assert!(workdir(&s, &next).is_ok() && workdir(&s, &t).is_ok());
    // also one that had not got as far as naming its worktree
    let files = admin(&at);
    fs::write(format!("{files}/gitdir"), "").unwrap();
    clear_worktree(&s, &t, false).unwrap();
    assert!(!Path::new(&files).exists() && workdir(&s, &t).is_ok() && admin(&at) == files, "taken from the repository, and made again under the same name");
    // deleted by hand: on record, and locked
    assert!(git(&r, &["worktree", "lock", &at]).0);
    fs::remove_dir_all(&at).unwrap();
    assert!(workdir(&s, &t).unwrap_err().to_string().contains("git worktree add failed: "));
    let said = clear_worktree(&s, &t, false).unwrap();
    assert!(said.contains(&aside(&s, &t, 3)) && Path::new(&format!("{}/git-admin-was/gitdir", aside(&s, &t, 3))).exists() && workdir(&s, &t).is_ok(), "{said}");
}

/// A worktree is not cleared away while anyone is at work on it, nor when it is whole, unless that is asked for:
/// then, too, nothing is deleted, and the next attempt has the branch again.
#[test]
fn what_is_whole_or_in_use_is_not_cleared_away() {
    let _g = env_lock();
    let s = Store::temp();
    let r = repo(&s);
    let t = task(&s, "in use", "x", "true", &r);
    let refused = |anyway: bool| clear_worktree(&s, &s.task(t.id).unwrap(), anyway).unwrap_err().to_string();
    assert_eq!(refused(false), format!("there is no worktree of {} at {}", t.label, wt(&s, &t)));
    let at = workdir(&s, &t).unwrap();
    let whole = format!("the worktree {at} is whole (--anyway clears it away all the same; git worktree unlock takes a lock off)");
    assert_eq!(refused(false), whole);
    assert!(git(&r, &["worktree", "lock", &at]).0);
    assert_eq!(refused(false), whole);
    // its runner has it, or an attempt of it is still at work though the task is not
    let busy = format!("{0} is being worked on (kfk task pause {0} --stop ends that)", t.label);
    assert!(s.claim(t.id, me()).unwrap());
    assert_eq!(refused(true), busy);
    let Gate::Started { run, .. } = s.begin_run(t.id, me(), 1, "sonnet", "medium", &[]).unwrap() else { panic!() };
    s.set_status(t.id, "todo", None).unwrap();
    assert_eq!(refused(true), busy);
    s.run_end(run, "fail", Some(1), "x").unwrap();
    // a shell stands in it, below
    fs::create_dir_all(format!("{at}/below")).unwrap();
    let mut shell = std::process::Command::new("sleep").arg("300").current_dir(format!("{at}/below")).spawn().unwrap();
    until("the shell is there", || kfk_util::inside(&at) == [shell.id() as i64]);
    let said = refused(true);
    shell.kill().unwrap();
    shell.wait().unwrap();
    assert_eq!(said, format!("someone is at work in {at}: process {}", shell.id()));
    fs::write(format!("{at}/not-committed.txt"), "kept\n").unwrap();
    clear_worktree(&s, &t, true).unwrap();
    assert_eq!(fs::read_to_string(format!("{}/not-committed.txt", aside(&s, &t, 1))).unwrap(), "kept\n");
    let at = workdir(&s, &t).unwrap();
    assert_eq!(git(&at, &["branch", "--show-current"]).1, format!("kfk/{}", t.slug()));
}

/// What is not the task's to clear is left: the administrative files of the worktree that a copy was made of, or of
/// the repository that a task was filed against before it was corrected. The directory itself is moved away.
#[test]
fn what_belongs_to_another_worktree_is_left_alone() {
    let _g = env_lock();
    let s = Store::temp();
    let r = repo(&s);
    let (a, b) = (task(&s, "the original", "x", "true", &r), task(&s, "a copy", "x", "true", &r));
    let at = workdir(&s, &a).unwrap();
    let copy = || assert!(std::process::Command::new("cp").args(["-R", &at, &wt(&s, &b)]).status().unwrap().success());
    copy();
    clear_worktree(&s, &b, false).unwrap();
    assert!(!Path::new(&wt(&s, &b)).exists() && !Path::new(&format!("{}/git-admin-was", aside(&s, &b, 1))).exists());
    assert_eq!((state(&at, common_dir(&r).as_deref()), workdir(&s, &b).unwrap()), (State::Whole, wt(&s, &b)));
    // also while the original is out of reach
    clear_worktree(&s, &b, true).unwrap();
    copy();
    fs::rename(&at, format!("{at}-unmounted")).unwrap();
    clear_worktree(&s, &b, true).unwrap();
    fs::rename(format!("{at}-unmounted"), &at).unwrap();
    assert_eq!(state(&at, common_dir(&r).as_deref()), State::Whole);
    // corrected to another repository: the worktree is the first one's, and is cleared away from there
    let other = format!("{}/other", s.kh);
    assert!(git(&s.kh, &["clone", "-q", &r, &other]).0);
    let moved_on = Task { repo: other.clone(), ..a.clone() };
    clear_worktree(&s, &moved_on, false).unwrap();
    assert_eq!((on_record(&r), workdir(&s, &moved_on).unwrap()), (vec![], wt(&s, &a)));
    assert_eq!(state(&wt(&s, &a), common_dir(&other).as_deref()), State::Whole);
    // moved with its data home: git names where it was, where nothing is now
    let files = admin(&wt(&s, &a));
    fs::write(format!("{files}/gitdir"), format!("/nonexistent/kfk-test/wt/{}/.git\n", a.slug())).unwrap();
    assert!(clear_worktree(&s, &moved_on, true).is_ok() && !Path::new(&files).exists() && workdir(&s, &moved_on).is_ok());
    // and with a repository that is not there to be asked
    fs::rename(&other, format!("{other}-away")).unwrap();
    assert!(clear_worktree(&s, &moved_on, true).is_ok() && !Path::new(&wt(&s, &a)).exists());
    // a `.git` that is a repository of its own goes along, renamed
    fs::create_dir_all(wt(&s, &a)).unwrap();
    assert!(git(&wt(&s, &a), &["init", "-q"]).0);
    clear_worktree(&s, &a, false).unwrap();
    assert!(Path::new(&format!("{}/git-was/HEAD", aside(&s, &a, 4))).exists());
    // what cannot be copied is not taken from the repository
    let at = workdir(&s, &b).unwrap();
    let locked_up = format!("{}/ORIG_HEAD", admin(&at));
    fs::write(&locked_up, "x").unwrap();
    fs::set_permissions(&locked_up, fs::Permissions::from_mode(0o000)).unwrap();
    let files = admin(&at);
    assert!(clear_worktree(&s, &b, true).is_err() && Path::new(&files).is_dir());
    fs::set_permissions(&locked_up, fs::Permissions::from_mode(0o644)).unwrap();
    assert!(clear_worktree(&s, &b, true).is_ok() && !Path::new(&files).exists(), "asked again, it goes on from there");
}
