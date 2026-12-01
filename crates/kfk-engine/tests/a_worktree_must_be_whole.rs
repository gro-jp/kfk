mod common;
use common::*;
use std::time::{Duration, Instant};

const DONE: &str = "echo good > out.txt\necho '{\"type\":\"result\",\"is_error\":false,\"result\":\"done\",\"usage\":{}}'";

fn top(repo: &str) -> String {
    git(repo, &["rev-parse", "--show-toplevel"]).1
}

/// A repository with a file in it whose checkout git cannot finish until the file `go` is there: git says by the
/// file `making` that it is in the middle of making a worktree. (A filter that git runs on the file as it puts it
/// in place; it gives up waiting after two minutes, so that nothing of a test that failed stays for ever.)
fn slow_to_check_out(s: &Store) -> (String, String, String) {
    let (r, making, go) = (repo(s), format!("{}/making", s.kh), format!("{}/go", s.kh));
    let hold = format!("sh -c 'touch {making}; i=0; while [ ! -e {go} ] && [ $i -lt 1200 ]; do sleep 0.1; i=$((i+1)); done; cat'");
    assert!(git(&r, &["config", "filter.hold.smudge", &hold]).0);
    fs::write(format!("{r}/.gitattributes"), "*.txt filter=hold\n").unwrap();
    fs::write(format!("{r}/file.txt"), "whole\n").unwrap();
    assert!(git(&r, &["add", "-A"]).0 && git(&r, &["-c", "user.email=t@t", "-c", "user.name=t", "commit", "-q", "-m", "a file"]).0);
    (r, making, go)
}

/// A repository is never taken for a plain directory, in which the agent would work on the repository's own files.
/// Where the repository a task names is not there, where git does not accept it or knows it as one without a work
/// tree, and where git cannot be run, the task's place cannot be decided, and nothing is made in its stead.
#[test]
fn a_repository_is_not_taken_for_a_plain_directory() {
    let _g = env_lock();
    let s = Store::temp();
    // the repository the task names is not there (a volume that is not mounted)
    let gone = Task { repo: format!("{}/no-such-repo", s.kh), ..task(&s, "its repository is gone", "x", "true", "") };
    assert_eq!(workdir(&s, &gone).unwrap_err().to_string(), format!("the task's repository is not there: {}/no-such-repo", s.kh));
    // a directory that is in a repository by the look of it, which git does not accept: the message says by what
    let odd = format!("{}/odd/inside", s.kh);
    fs::create_dir_all(&odd).unwrap();
    fs::write(format!("{}/odd/.git", s.kh), "gitdir: /nonexistent/kfk-test\n").unwrap();
    let why = workdir(&s, &Task { repo: odd.clone(), ..task(&s, "git does not accept it", "x", "true", "") }).unwrap_err().to_string();
    // (what git says of it is its own, and differs from one git to the next: here only that it is passed on)
    let (ours, gits) = why.split_once("/odd/.git, and git does not accept it: ").expect("names the `.git` it went by");
    assert!(ours.starts_with(&format!("{odd} is in a git repository by ")) && !gits.trim().is_empty(), "with git's words: {why}");
    // a repository without a work tree: the agent would work among its objects and refs
    let bare = format!("{}/bare.git", s.kh);
    assert!(git(&s.kh, &["init", "-q", "--bare", &bare]).0);
    let why = workdir(&s, &Task { repo: bare.clone(), ..task(&s, "a bare repository", "x", "true", "") }).unwrap_err().to_string();
    assert!(why.starts_with(&format!("{bare} is in a git repository that has no work tree (a bare one, or the inside of a `.git`): ")), "{why}");
    // and one that git will not open (here: told to open no bare repository it is not pointed at) is one by its
    // looks; a git that does not know that setting says the same as above
    for (name, value) in [("GIT_CONFIG_COUNT", "1"), ("GIT_CONFIG_KEY_0", "safe.bareRepository"), ("GIT_CONFIG_VALUE_0", "explicit")] {
        std::env::set_var(name, value);
    }
    let refused = workdir(&s, &Task { repo: bare.clone(), ..task(&s, "a bare repository that git refuses", "x", "true", "") });
    for name in ["GIT_CONFIG_COUNT", "GIT_CONFIG_KEY_0", "GIT_CONFIG_VALUE_0"] {
        std::env::remove_var(name);
    }
    assert!(refused.unwrap_err().to_string().starts_with(&format!("{bare} is in a git repository ")));
    // git cannot be run at all
    let g = task(&s, "no git", "x", "true", &repo(&s));
    let path = std::env::var("PATH").unwrap();
    std::env::set_var("PATH", "/nonexistent");
    let without = workdir(&s, &g);
    std::env::set_var("PATH", path);
    let why = without.unwrap_err().to_string();
    assert!(why.starts_with("git could not be run (") && why.ends_with(&format!("so {} cannot be told from a plain directory", g.repo)), "{why}");
    assert!(!std::path::Path::new(&format!("{}/wt", s.kh)).exists() && !std::path::Path::new(&format!("{}/work", s.kh)).exists(), "nothing was made in its stead");
    // a directory that is in no repository is a plain directory, as it was
    let plain = format!("{}/plain", s.kh);
    fs::create_dir_all(&plain).unwrap();
    assert_eq!(workdir(&s, &task(&s, "a plain directory", "x", "true", &plain)).unwrap(), plain);
    // The repository is the one the task names, whatever the environment says of another (a kfk started from inside
    // a git hook has these); and what git says beside its answer is not taken for part of the answer.
    for (name, value) in [("GIT_DIR", "/nonexistent/kfk-test"), ("GIT_WORK_TREE", "/nonexistent/kfk-test"), ("GIT_INDEX_FILE", "/nonexistent/kfk-test/index"), ("GIT_TRACE", "1")] {
        std::env::set_var(name, value);
    }
    let made = workdir(&s, &g);
    for name in ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "GIT_TRACE"] {
        std::env::remove_var(name);
    }
    let wt = format!("{}/wt/{}", s.kh, g.slug());
    assert_eq!((made.unwrap(), unfinished(&wt)), (wt.clone(), None), "made in the repository the task names, and whole");
}

/// the administrative files of a worktree, as its `.git` names them
fn admin_of(wt: &str) -> String {
    fs::read_to_string(format!("{wt}/.git")).unwrap().trim().strip_prefix("gitdir: ").unwrap().to_string()
}

/// What git itself leaves: while `git worktree add` is at work the worktree is there and is not finished, and it
/// stays so when that git is killed outright with all it had started. Such a worktree is not one to work in. Nor
/// is what that git would have left had it been asked to stop first and been cut short over taking its work apart:
/// its lock is the first thing it takes off, and the worktree's index the last thing it would have written.
#[test]
fn a_worktree_that_git_has_not_finished_is_not_one_to_work_in() {
    let _g = env_lock();
    let s = Store::temp();
    let (r, making, go) = slow_to_check_out(&s);
    let _let_go = LetGo(go.clone());
    let t = task(&s, "half-made", "x", "true", &r);
    let wt = format!("{}/wt/{}", s.kh, t.slug());
    fs::create_dir_all(format!("{}/wt", s.kh)).unwrap();
    let mut adding = std::os::unix::process::CommandExt::process_group(std::process::Command::new("git").args(["-C", &r, "worktree", "add", "-q", "-b", &format!("kfk/{}", t.slug()), &wt]), 0).spawn().unwrap();
    until("git is in the middle of making the worktree", || std::path::Path::new(&making).exists());
    let (why, what_to_do) = worktree_unfinished(&s, &t).expect("not finished");
    assert!(why.starts_with(&format!("git has not finished making the worktree {wt}, or was stopped while it did: ")) && why.ends_with("/locked is there"), "{why}");
    assert_eq!(what_to_do, format!("If no git is at work on it any more, and nothing in it is to be kept: git -C '{}' worktree remove --force --force '{wt}'", top(&r)));
    assert_eq!((unfinished(&wt), workdir(&s, &t).unwrap_err().to_string()), (Some(why.clone()), format!("{why}. {what_to_do}")));
    // that git is killed outright, with what it had started: what it leaves is the same, for good, and half-made
    unsafe { libc::killpg(adding.id() as i32, libc::SIGKILL) };
    adding.wait().unwrap();
    assert_eq!((worktree_unfinished(&s, &t), std::path::Path::new(&format!("{wt}/file.txt")).exists()), (Some((why, what_to_do)), false));
    // Had it been asked to stop a moment before it was killed, its lock would be off and the rest still there:
    // that is not whole either, by the index it never wrote. What to do about that state is another thing.
    let admin = admin_of(&wt);
    fs::remove_file(format!("{admin}/locked")).unwrap();
    let (why, what_to_do) = worktree_unfinished(&s, &t).expect("not whole");
    assert_eq!(why, format!("{wt} is not a whole worktree: of its administrative files in {admin} these are not there: index"));
    assert_eq!(what_to_do, format!("If nothing is at work in it: move '{wt}' away (it may hold work that was not committed) and run git -C '{0}' worktree prune; or, if the repository was moved, git -C '{0}' worktree repair '{wt}'", top(&r)));
    assert_eq!(workdir(&s, &t).unwrap_err().to_string(), format!("{why}. {what_to_do}"));
    // doing that makes room for a whole one
    fs::write(&go, "").unwrap();
    fs::rename(&wt, format!("{wt}.away")).unwrap();
    assert!(git(&r, &["worktree", "prune"]).0);
    assert_eq!((workdir(&s, &t).unwrap(), worktree_unfinished(&s, &t), fs::read_to_string(format!("{wt}/file.txt")).unwrap().as_str()), (wt.clone(), None, "whole\n"));
    // A whole worktree has all of its administrative files: without any one of them it is not one to work in.
    let admin = admin_of(&wt);
    for file in ["HEAD", "commondir", "gitdir", "index"] {
        fs::rename(format!("{admin}/{file}"), format!("{admin}/{file}.away")).unwrap();
        assert_eq!(unfinished(&wt), Some(format!("{wt} is not a whole worktree: of its administrative files in {admin} these are not there: {file}")));
        fs::rename(format!("{admin}/{file}.away"), format!("{admin}/{file}")).unwrap();
        assert_eq!(unfinished(&wt), None);
    }
    // A worktree that someone has locked by hand is not worked in either. What the message says to do about a
    // lock removes the worktree, and the next one is whole.
    assert!(git(&r, &["worktree", "lock", &wt]).0 && workdir(&s, &t).unwrap_err().to_string().contains("/locked is there. If no git is at work on it any more"));
    assert!(git(&top(&r), &["worktree", "remove", "--force", "--force", &wt]).0 && !std::path::Path::new(&wt).exists());
    assert_eq!((workdir(&s, &t).unwrap(), worktree_unfinished(&s, &t)), (wt, None));
}

/// What git took apart, what was never a worktree, and a worktree whose repository was moved are not worked in:
/// each says what is wrong with it and what to do, which is not the command that removes a worktree (git refuses
/// that for these).
#[test]
fn what_is_not_a_whole_worktree_is_not_taken_for_one() {
    let _g = env_lock();
    let s = Store::temp();
    let r = repo(&s);
    // all of its administrative files are gone: what a git leaves that was asked to stop while its checkout went on
    let t = task(&s, "taken apart", "x", "true", &r);
    let wt = workdir(&s, &t).unwrap();
    let admin = admin_of(&wt);
    fs::remove_dir_all(&admin).unwrap();
    let (why, what_to_do) = worktree_unfinished(&s, &t).expect("not a whole worktree");
    assert_eq!(why, format!("{wt} is not a whole worktree: of its administrative files in {admin} these are not there: HEAD, commondir, gitdir, index"));
    assert!(what_to_do.starts_with(&format!("If nothing is at work in it: move '{wt}' away (it may hold work that was not committed) and run git -C '{}' worktree prune", top(&r))), "{what_to_do}");
    assert!(workdir(&s, &t).unwrap_err().to_string() == format!("{why}. {what_to_do}") && !git(&top(&r), &["worktree", "remove", "--force", "--force", &wt]).0, "and git would not remove it as a worktree");
    // a directory in the worktree's place that git did not make
    let other = task(&s, "not a worktree", "x", "true", &r);
    let dir = format!("{}/wt/{}", s.kh, other.slug());
    fs::create_dir_all(&dir).unwrap();
    assert!(workdir(&s, &other).unwrap_err().to_string().starts_with(&format!("{dir} is not a worktree that git has made: there is no `.git` in it that names one. If nothing is at work in it: move '{dir}' away")));
    // a worktree whose repository was moved: git's own mending, which the message names, makes it whole again
    let m = task(&s, "its repository is moved", "x", "true", &r);
    let wt = workdir(&s, &m).unwrap();
    fs::write(format!("{wt}/not-committed.txt"), "kept\n").unwrap();
    let moved = format!("{}/moved", s.kh);
    fs::rename(&r, &moved).unwrap();
    let m = Task { repo: moved.clone(), ..m };
    let (why, what_to_do) = worktree_unfinished(&s, &m).expect("its administrative files are not where its `.git` says");
    assert!(why.starts_with(&format!("{wt} is not a whole worktree: ")) && what_to_do.ends_with(&format!("or, if the repository was moved, git -C '{0}' worktree repair '{wt}'", top(&moved))), "{why} | {what_to_do}");
    assert!(git(&top(&moved), &["worktree", "repair", &wt]).0);
    assert_eq!((worktree_unfinished(&s, &m), workdir(&s, &m).unwrap(), fs::read_to_string(format!("{wt}/not-committed.txt")).unwrap().as_str()), (None, wt.clone(), "kept\n"));
    // none of this concerns a task without a repository, whatever is in the place a worktree of it would have
    let free = task(&s, "no repository", "x", "true", "");
    fs::create_dir_all(format!("{}/wt/{}", s.kh, free.slug())).unwrap();
    assert_eq!((worktree_unfinished(&s, &free), workdir(&s, &free).unwrap()), (None, format!("{}/work/{}", s.kh, free.slug())));
}

/// A task is stopped while its runner's git is making its worktree, resumed, and run again at once. The new runner
/// waits for the worktree to be finished, before it asks for a place among the agents, and says what it waits for;
/// then its agent works in a whole worktree.
#[test]
fn a_task_run_again_while_its_worktree_is_being_made_waits_for_it_to_be_whole() {
    let _g = env_lock();
    let s = Store::temp();
    let on = format!("{}/agent-go", s.kh);
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, &format!("cat file.txt > saw.txt\ni=0; while [ ! -e {on} ] && [ $i -lt 1200 ]; do sleep 0.1; i=$((i+1)); done\n{DONE}")));
    let (r, making, go) = slow_to_check_out(&s);
    let (_let_go, _let_on) = (LetGo(go.clone()), LetGo(on.clone()));
    let t = task(&s, "stopped while its worktree is made", "x", "grep -q good out.txt", &r);
    let runner = |s: &Store| {
        let home = s.kh.clone();
        assert!(s.claim(t.id, me()).unwrap());
        std::thread::spawn(move || run_task(&Store::open(&home).unwrap(), t.id).unwrap())
    };
    let first = runner(&s);
    until("git is in the middle of making the worktree", || std::path::Path::new(&making).exists());
    assert!(pause(&s, t.id, kfk_store::How::Stop).unwrap().paused);
    resume(&s, t.id).unwrap();
    let second = runner(&s);
    until("the second runner says what it waits for", || s.task(t.id).unwrap().result.starts_with("waiting: git has not finished making the worktree "));
    let (waits, runs) = (s.task(t.id).unwrap().result, s.runs_of(t.id).unwrap());
    assert!(waits.ends_with("/locked is there") && !waits.contains("worktree remove"), "what it waits for, and no command that removes a worktree git is busy with: {waits}");
    assert_eq!((runs.len(), runs[0].status.as_str()), (1, "paused"), "the stopped attempt, and no new one: no place among the agents is held meanwhile");
    fs::write(&go, "").unwrap();
    first.join().unwrap();
    // the wait is over and the agent is at work: what the task was waiting for is not left on it
    let wt = format!("{}/wt/{}", s.kh, t.slug());
    until("the second runner's agent is at work", || std::path::Path::new(&format!("{wt}/saw.txt")).exists());
    assert_eq!(s.task(t.id).unwrap().result, "");
    fs::write(&on, "").unwrap();
    second.join().unwrap();
    let (x, runs) = (s.task(t.id).unwrap(), s.runs_of(t.id).unwrap());
    assert_eq!((x.status.as_str(), runs.iter().map(|r| r.status.as_str()).collect::<Vec<_>>(), runs[1].wd.as_str()), ("done", vec!["paused", "pass"], wt.as_str()));
    assert_eq!(fs::read_to_string(format!("{wt}/saw.txt")).unwrap(), "whole\n", "the agent found the worktree whole");
    assert!(x.result.starts_with(&format!("branch kfk/{}, check passed", t.slug())), "{}", x.result);
    std::env::remove_var("KFK_CLAUDE");
}

/// A worktree that stays unfinished was left half-made by a git that is gone. After `worktree_wait_s` the task is
/// set aside, with what to do; no attempt was begun.
#[test]
fn a_worktree_that_stays_unfinished_sets_its_task_aside() {
    let _g = env_lock();
    let s = Store::temp();
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, DONE));
    s.set_cfg("worktree_wait_s", "2").unwrap();
    let r = repo(&s);
    let t = task(&s, "left half-made", "x", "true", &r);
    let wt = format!("{}/wt/{}", s.kh, t.slug());
    assert!(git(&r, &["worktree", "add", "-q", "--lock", "-b", &format!("kfk/{}", t.slug()), &wt]).0);
    assert!(s.claim(t.id, me()).unwrap());
    let began = Instant::now();
    run_task(&s, t.id).unwrap();
    let x = s.task(t.id).unwrap();
    let (why, what_to_do) = worktree_unfinished(&s, &t).unwrap();
    assert_eq!((x.status.as_str(), x.result.as_str(), s.runs_of(t.id).unwrap().len()), ("blocked", format!("kfk could not run it: {why}. {what_to_do}").as_str(), 0));
    assert!(what_to_do == format!("If no git is at work on it any more, and nothing in it is to be kept: git -C '{}' worktree remove --force --force '{wt}'", top(&r)) && began.elapsed() >= Duration::from_secs(2) && began.elapsed() < Duration::from_secs(60), "after the time it is given, and not long after: {:?} | {}", began.elapsed(), x.result);
    std::env::remove_var("KFK_CLAUDE");
}

/// The word on a passed task names the task's branch where the attempt worked in the task's worktree, and only
/// there: not because a directory happens to be in the place such a worktree would have.
#[test]
fn the_branch_is_named_only_where_the_attempt_worked_in_the_worktree() {
    let _g = env_lock();
    let s = Store::temp();
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, DONE));
    let t = task(&s, "no repository", "x", "grep -q good out.txt", "");
    fs::create_dir_all(format!("{}/wt/{}", s.kh, t.slug())).unwrap();
    assert!(s.claim(t.id, me()).unwrap());
    run_task(&s, t.id).unwrap();
    let x = s.task(t.id).unwrap();
    assert!(x.status == "done" && x.result.starts_with("check passed on attempt 1 ("), "{}", x.result);
    std::env::remove_var("KFK_CLAUDE");
}

/// While a task is paused, the time its unfinished worktree is given does not run: nothing is decided on a task
/// that someone is holding, also where no time at all is given (`worktree_wait_s` 0, which sets a task aside at
/// once). Resumed, with the worktree finished meanwhile, it is run.
#[test]
fn the_time_given_to_an_unfinished_worktree_does_not_run_while_the_task_is_paused() {
    let _g = env_lock();
    let s = Store::temp();
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, DONE));
    s.set_cfg("worktree_wait_s", "0").unwrap();
    let r = repo(&s);
    let t = task(&s, "paused over its worktree", "x", "true", &r);
    let wt = format!("{}/wt/{}", s.kh, t.slug());
    assert!(git(&r, &["worktree", "add", "-q", "--lock", "-b", &format!("kfk/{}", t.slug()), &wt]).0);
    assert!(s.claim(t.id, me()).unwrap() && pause(&s, t.id, kfk_store::How::Finish).unwrap().paused);
    let home = s.kh.clone();
    let runner = std::thread::spawn(move || run_task(&Store::open(&home).unwrap(), t.id).unwrap());
    until("the runner says what it waits for", || s.task(t.id).unwrap().result.starts_with("waiting: git has not finished making the worktree "));
    std::thread::sleep(Duration::from_secs(4));
    assert_eq!(s.task(t.id).unwrap().status, "running", "past the time it is given, and not set aside");
    assert!(git(&r, &["worktree", "unlock", &wt]).0);
    resume(&s, t.id).unwrap();
    runner.join().unwrap();
    assert_eq!(s.task(t.id).unwrap().status, "done");
    std::env::remove_var("KFK_CLAUDE");
}

/// A runner that waits for a worktree leaves when its task is taken away meanwhile, and has no word on it.
#[test]
fn a_runner_that_waits_for_a_worktree_leaves_a_task_that_was_taken_away() {
    let _g = env_lock();
    let s = Store::temp();
    s.set_cfg("worktree_wait_s", "90").unwrap();
    let r = repo(&s);
    let t = task(&s, "dropped while its runner waited", "x", "true", &r);
    assert!(git(&r, &["worktree", "add", "-q", "--lock", "-b", &format!("kfk/{}", t.slug()), &format!("{}/wt/{}", s.kh, t.slug())]).0);
    assert!(s.claim(t.id, me()).unwrap());
    let home = s.kh.clone();
    let runner = std::thread::spawn(move || run_task(&Store::open(&home).unwrap(), t.id).unwrap());
    until("the runner says what it waits for", || s.task(t.id).unwrap().result.starts_with("waiting: "));
    s.set_status(t.id, "cancelled", None).unwrap();
    let began = Instant::now();
    runner.join().unwrap();
    assert!(began.elapsed() < Duration::from_secs(60), "it left, well before the time given to the worktree was over");
    assert_eq!((s.task(t.id).unwrap().status.as_str(), s.events(Some(t.id), &["late-verdict", "blocked"], 9).unwrap().len(), s.runs_of(t.id).unwrap().len()), ("cancelled", 0, 0));
}

/// The time an unfinished worktree is given starts again when the task is resumed: what passed while it was paused
/// is not counted against it.
#[test]
fn the_time_given_to_an_unfinished_worktree_starts_again_when_the_task_is_resumed() {
    let _g = env_lock();
    let s = Store::temp();
    s.set_cfg("worktree_wait_s", "8").unwrap();
    let r = repo(&s);
    let t = task(&s, "paused for longer than the time", "x", "true", &r);
    assert!(git(&r, &["worktree", "add", "-q", "--lock", "-b", &format!("kfk/{}", t.slug()), &format!("{}/wt/{}", s.kh, t.slug())]).0);
    assert!(s.claim(t.id, me()).unwrap() && pause(&s, t.id, kfk_store::How::Finish).unwrap().paused);
    let home = s.kh.clone();
    let runner = std::thread::spawn(move || run_task(&Store::open(&home).unwrap(), t.id).unwrap());
    until("the runner says what it waits for", || s.task(t.id).unwrap().result.starts_with("waiting: "));
    std::thread::sleep(Duration::from_secs(10));
    resume(&s, t.id).unwrap();
    let resumed = Instant::now();
    std::thread::sleep(Duration::from_secs(3));
    assert_eq!(s.task(t.id).unwrap().status, "running", "longer paused than the time it is given, and resumed: its time has only begun");
    runner.join().unwrap();
    assert!(s.task(t.id).unwrap().status == "blocked" && resumed.elapsed() >= Duration::from_secs(6) && resumed.elapsed() < Duration::from_secs(60), "{:?}", resumed.elapsed());
}

/// What a task said had kept it from running is taken off it when an attempt of it begins: here why kfk could not
/// run it, with what to do about a worktree that is no more, on a task that was reopened after that was done.
#[test]
fn what_kept_a_task_from_running_is_not_left_on_it_when_it_runs() {
    let _g = env_lock();
    let s = Store::temp();
    let on = format!("{}/agent-go", s.kh);
    let _let_on = LetGo(on.clone());
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, &format!("echo at work > at-work.txt\ni=0; while [ ! -e {on} ] && [ $i -lt 1200 ]; do sleep 0.1; i=$((i+1)); done\n{DONE}")));
    s.set_cfg("worktree_wait_s", "0").unwrap();
    let r = repo(&s);
    let t = task(&s, "set aside over its worktree, then reopened", "x", "true", &r);
    let wt = format!("{}/wt/{}", s.kh, t.slug());
    assert!(git(&r, &["worktree", "add", "-q", "--lock", "-b", &format!("kfk/{}", t.slug()), &wt]).0);
    assert!(s.claim(t.id, me()).unwrap());
    run_task(&s, t.id).unwrap();
    assert!(s.task(t.id).unwrap().result.contains("worktree remove --force --force"), "set aside, with what to do");
    // someone does it, and reopens the task
    assert!(git(&top(&r), &["worktree", "remove", "--force", "--force", &wt]).0);
    s.set_status(t.id, "todo", None).unwrap();
    assert!(s.task(t.id).unwrap().result.contains("worktree remove --force --force") && s.claim(t.id, me()).unwrap());
    let home = s.kh.clone();
    let runner = std::thread::spawn(move || run_task(&Store::open(&home).unwrap(), t.id).unwrap());
    until("the agent is at work", || std::path::Path::new(&format!("{wt}/at-work.txt")).exists());
    assert_eq!(s.task(t.id).unwrap().result, "", "the command is not left standing on a task whose agent is at work in the worktree");
    fs::write(&on, "").unwrap();
    runner.join().unwrap();
    assert_eq!(s.task(t.id).unwrap().status, "done");
    std::env::remove_var("KFK_CLAUDE");
}
