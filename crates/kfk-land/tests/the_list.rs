//! what `kfk land` says of finished work, against repositories with an `origin` of the test's own
use kfk_engine::{branch_of, branch_on_record, git, workdir};
use kfk_land::*;
use kfk_store::{How, Store, Task};
use std::{fs, sync::Once};

/// git without a configuration of the machine's, and one that knows who commits
fn alone() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        for (name, value) in [("GIT_CONFIG_GLOBAL", "/dev/null"), ("GIT_CONFIG_NOSYSTEM", "1"), ("GIT_AUTHOR_NAME", "t"), ("GIT_AUTHOR_EMAIL", "t@t"), ("GIT_COMMITTER_NAME", "t"), ("GIT_COMMITTER_EMAIL", "t@t")] {
            std::env::set_var(name, value);
        }
    });
}
fn ran(at: &str, args: &[&str]) -> String {
    let (ok, said) = git(at, args);
    assert!(ok, "git {args:?} in {at}: {said}");
    said
}
fn commit(at: &str, file: &str, text: &str, subject: &str) {
    fs::write(format!("{at}/{file}"), text).unwrap();
    ran(at, &["add", "-A"]);
    ran(at, &["commit", "-q", "-m", subject]);
}
/// a checkout on `main` with an `origin` that has it
fn checkout(s: &Store, name: &str) -> String {
    alone();
    let (r, o) = (format!("{}/{name}", s.kh), format!("{}/acme/{name}.git", s.kh));
    fs::create_dir_all(&r).unwrap();
    ran(&r, &["init", "-q", "-b", "main"]);
    commit(&r, "README", "x", "first");
    ran(&r, &["clone", "-q", "--bare", &r, &o]);
    ran(&r, &["remote", "add", "origin", &o]);
    ran(&r, &["fetch", "-q", "origin"]);
    fs::canonicalize(&r).unwrap().to_str().unwrap().to_string()
}
fn ticket(s: &Store, kind: &str, title: &str, parent: Option<i64>, repo: &str) -> Task {
    s.task(s.add_task(&Task { title: title.into(), spec: "s".into(), dod: "d".into(), chk: "true".into(), kind: kind.into(), class: "impl".into(), parent, repo: repo.into(), ..Default::default() }).unwrap()).unwrap()
}
/// a task that is done beneath a milestone, with a commit on its own branch
fn done(s: &Store, m: &Task, repo: &str) -> Task {
    let t = ticket(s, "task", "part", Some(m.id), repo);
    let at = workdir(s, &t).unwrap();
    commit(&at, &format!("{}.txt", t.label), "its own", &format!("work of {}", t.label));
    s.set_status(t.id, "done", None).unwrap();
    s.task(t.id).unwrap()
}
/// a milestone that is done, with a task, integrated on a branch that is on record
fn landed_on(s: &Store, title: &str, repo: &str, branch: &str) -> (Task, Task) {
    let m = ticket(s, "milestone", title, None, repo);
    let t = done(s, &m, repo);
    ran(repo, &["branch", branch, &branch_of(&t, 0)]);
    branch_on_record(s, &m, branch, None).unwrap();
    s.set_status(m.id, "done", None).unwrap();
    (s.task(m.id).unwrap(), t)
}
fn all(s: &Store) -> List {
    list(s, None, &|_, _| false).unwrap()
}
/// how the one milestone stands, and what is said of it
fn stands(s: &Store, m: &Task) -> (State, Vec<String>) {
    let row = list(s, Some(m), &|_, _| false).unwrap().repos.remove(0).rows.remove(0);
    (row.state, row.notes)
}
fn said(l: &List) -> String {
    l.lines(kfk_util::now()).join("\n")
}

#[test]
fn work_that_is_done_and_its_own_is_ready_until_it_is_in_main_however_it_got_there() {
    let s = Store::temp();
    let r = checkout(&s, "app");
    assert_eq!(said(&all(&s)), "no finished work is waiting to land\nkfk sends nothing: the push, the pull request and the merge are yours.");
    let (m, t) = landed_on(&s, "invoices in any currency, with a title that is a good deal longer than sixty", &r, "feat/x");
    let sha = &ran(&r, &["rev-parse", "feat/x"])[..7];
    let objects = || fs::read_dir(format!("{r}/.git/objects")).unwrap().count();
    let before = objects();
    let text = said(&all(&s));
    assert_eq!(text, format!("{r} -> acme/app (main as fetched 0s ago)\n  ready      M-1  feat/x at {sha}, 1 commit | invoices in any currency, with a title that is a good dea...\nkfk sends nothing: the push, the pull request and the merge are yours."));
    // asked for by name it comes with its commits; nothing is written into the repository, or left beside the store
    let one = list(&s, Some(&m), &|_, _| false).unwrap();
    assert_eq!(one.repos[0].rows[0].log, [format!("{sha} t@t work of {}", t.label)]);
    assert!(said(&one).contains(&format!("\n             {sha} t@t work of T-1\n")));
    assert_eq!((objects(), fs::read_dir(&s.kh).unwrap().filter(|e| e.as_ref().unwrap().file_name().to_string_lossy().starts_with("land.")).count()), (before, 0));
    // the branch went on, or went away: what is on record is still there
    ran(&r, &["branch", "-f", "feat/x", "main"]);
    let main = &ran(&r, &["rev-parse", "main"])[..7];
    assert_eq!(stands(&s, &m), (State::Ready, vec![format!("the branch is at {main} now (kfk task branch M-1 feat/x --repo {r} puts that on record)")]));
    ran(&r, &["branch", "-D", "feat/x"]);
    assert_eq!(stands(&s, &m), (State::Ready, vec!["the branch is gone, and its commit is still there".into()]));
    // a hook of the repository's that a push would run, wherever it keeps them
    ran(&r, &["config", "core.hooksPath", ".husky"]);
    fs::create_dir_all(format!("{r}/.husky")).unwrap();
    fs::write(format!("{r}/.husky/pre-push"), "").unwrap();
    assert_eq!(stands(&s, &m).1[1], "a push runs a hook of the repository's (pre-push)");
    // another change of the same lines in main
    let of_task = branch_of(&t, 0);
    commit(&r, "T-1.txt", "something else", "in the way");
    ran(&r, &["push", "-q", "origin", "main"]);
    assert!(stands(&s, &m).1.contains(&"it does not merge as it is: there are conflicts".to_string()));
    ran(&r, &["reset", "-q", "--hard", "HEAD~1"]);
    // a squash merge of it, and then that line is changed again: nothing of it is left to land
    ran(&r, &["merge", "-q", "--squash", &of_task]);
    ran(&r, &["commit", "-q", "-m", "squashed"]);
    ran(&r, &["push", "-q", "--force", "origin", "main"]);
    assert_eq!(stands(&s, &m), (State::InMain, vec![]));
    commit(&r, "T-1.txt", "changed since", "later");
    ran(&r, &["push", "-q", "origin", "main"]);
    assert_eq!(stands(&s, &m), (State::InMain, vec![]));
    assert_eq!(said(&all(&s)), format!("{r} -> acme/app (main as fetched 0s ago)\n  in main    M-1\nkfk sends nothing: the push, the pull request and the merge are yours."));
}

#[test]
fn what_is_not_done_or_not_any_longer_is_not_yet_to_land_and_says_why() {
    let s = Store::temp();
    let r = checkout(&s, "app");
    let g = ticket(&s, "goal", "a goal", None, "");
    let m = ticket(&s, "milestone", "invoices", Some(g.id), &r);
    let t = done(&s, &m, &r);
    ran(&r, &["branch", "feat/x", &branch_of(&t, 0)]);
    branch_on_record(&s, &m, "feat/x", None).unwrap();
    let why = |m: &Task| match stands(&s, m) {
        (State::NotYet, notes) => notes.join(" | "),
        other => format!("{other:?}"),
    };
    let set = |t: &Task, status: &str, result: &str| s.set_status(t.id, status, Some(result)).unwrap();
    assert_eq!(why(&m), "its own check has not passed: kfk task done M-1");
    set(&m, "blocked", "needs owner: merge it\nand more");
    assert_eq!(why(&m), "it is blocked: needs owner: merge it");
    set(&m, "todo", "");
    let more = ticket(&s, "task", "more", Some(m.id), &r);
    assert_eq!(why(&m), "with a task that can start");
    set(&m, "done", "closed all the same");
    assert_eq!(why(&m), "there is open work beneath it");
    set(&more, "done", "");
    assert_eq!(why(&m), "done since: T-2");
    branch_on_record(&s, &m, "feat/x", None).unwrap();
    assert_eq!(why(&m), "(Ready, [])");
    // paused, or dropped, itself or what it is for
    s.pause(g.id, How::Finish).unwrap();
    assert_eq!(why(&m), "G-1 is paused");
    s.resume(g.id).unwrap();
    set(&g, "cancelled", "");
    assert_eq!(why(&m), "G-1 was dropped");
    assert!(all(&s).unrecorded.is_empty());
    // the milestone is reopened: it lands again when it is done again
    set(&g, "todo", "");
    set(&m, "todo", "");
    assert_eq!(why(&m), "its own check has not passed: kfk task done M-1");
}

#[test]
fn work_that_was_there_before_or_is_anothers_holds_a_branch() {
    let s = Store::temp();
    let r = checkout(&s, "app");
    // the owner is on a branch of their own with commits they have not sent, and the tasks begin there
    ran(&r, &["checkout", "-q", "-b", "wip"]);
    (1..=4).for_each(|n| commit(&r, "wip.txt", &format!("{n}"), &format!("try {n}")));
    let hash = |rev: &str| ran(&r, &["rev-parse", "--short", rev]);
    let tried = format!("{} try 4, {} try 3, {} try 2, and 1 more", hash("wip"), hash("wip~1"), hash("wip~2"));
    let (m, t) = landed_on(&s, "invoices", &r, "feat/x");
    let held = (State::Held, vec![format!("it holds 4 commits from before its tasks began: {tried}")]);
    assert_eq!(stands(&s, &m), held);
    // they take them back: the commits are on no branch of theirs any more, and still on this one
    ran(&r, &["reset", "-q", "--hard", "main"]);
    assert_eq!(stands(&s, &m), held);
    // once origin has them there is nothing to hold it for
    ran(&r, &["push", "-q", "origin", "feat/x~1:refs/heads/shared"]);
    assert_eq!(stands(&s, &m), (State::Ready, vec![]));
    // another milestone's branch begins there, with its work: held while that one is not to land
    ran(&r, &["checkout", "-q", "main"]);
    let (two, own) = landed_on(&s, "more", &r, "feat/y");
    let int = format!("{}/int", s.kh);
    ran(&r, &["worktree", "add", "-q", &int, "feat/y"]);
    ran(&int, &["merge", "-q", "--no-edit", &branch_of(&t, 0)]);
    branch_on_record(&s, &two, "feat/y", None).unwrap();
    assert_eq!(stands(&s, &two), (State::Ready, vec![]));
    let states = |s: &Store| all(s).repos[0].rows.iter().map(|r| (r.milestone.clone(), r.state)).collect::<Vec<_>>();
    assert_eq!(states(&s), [("M-1".to_string(), State::Ready), ("M-2".into(), State::Ready)]);
    s.pause(m.id, How::Finish).unwrap();
    assert_eq!(states(&s), [("M-2".to_string(), State::Held), ("M-1".into(), State::NotYet)]);
    let why = |what: &str| format!("work of M-1 is on it, which is not to land yet: {what}");
    assert_eq!(stands(&s, &two), (State::Held, vec![why("what it has on record"), why("the work on kfk/T1")]));
    s.resume(m.id).unwrap();
    // (a branch of a task that is not on record here any more; one that nothing was committed on is nobody's work)
    ran(&int, &["branch", "kfk/T77-2", "main"]);
    ran(&int, &["checkout", "-q", "kfk/T77-2"]);
    commit(&int, "77.txt", "x", "of an earlier store");
    ran(&int, &["checkout", "-q", "feat/y"]);
    ran(&int, &["merge", "-q", "--no-edit", "kfk/T77-2"]);
    ran(&int, &["branch", "kfk/T78", "feat/y"]);
    branch_on_record(&s, &two, "feat/y", None).unwrap();
    assert_eq!(all(&s).repos[0].rows.iter().find(|r| r.state == State::Held).unwrap().notes, ["the work on kfk/T77-2 is on it, and kfk does not know whose that is"]);
    // where git has forgotten where a branch began it cannot be told
    ran(&r, &["reflog", "expire", "--expire=now", &format!("refs/heads/{}", branch_of(&own, 0))]);
    let (state, notes) = stands(&s, &two);
    assert_eq!((state, notes[0].as_str()), (State::Held, "git does not say any more where the branches of T-2 began, so it may hold work from before them"));
}

#[test]
fn a_repository_that_cannot_be_sent_to_or_asked_says_so_in_its_own_row() {
    let s = Store::temp();
    let r = checkout(&s, "app");
    let (m, _) = landed_on(&s, "invoices", &r, "feat/x");
    let refs = |args: &[&str]| ran(&r, args);
    // the milestone starts from another branch that origin has: it lands there
    refs(&["push", "-q", "origin", "main:release/2"]);
    s.set_field(m.id, "base", "origin/release/2").unwrap();
    refs(&["update-ref", "-d", "refs/remotes/origin/main"]);
    assert_eq!(stands(&s, &s.task(m.id).unwrap()).0, State::Ready);
    refs(&["update-ref", "-d", "refs/remotes/origin/release/2"]);
    assert_eq!(stands(&s, &s.task(m.id).unwrap()), (State::Held, vec![format!("the main branch of origin is not known here: git -C {r} remote set-head origin --auto")]));
    assert!(said(&all(&s)).starts_with(&format!("{r} -> acme/app\n  held       M-1  feat/x at ")));
    // a commit that is not there any more, and no remote at all
    refs(&["fetch", "-q", "origin"]);
    s.c.execute("update landings set sha='0123456789012345678901234567890123456789'", []).unwrap();
    let (state, notes) = stands(&s, &m);
    assert!(state == State::Held && notes.len() == 1 && notes[0].starts_with("git in ") && notes[0].contains("0123456789"), "{notes:?}");
    refs(&["remote", "remove", "origin"]);
    assert_eq!(stands(&s, &m), (State::NoRemote, vec!["the repository has no remote called origin, so there is nowhere to send it".into()]));
    assert!(said(&all(&s)).starts_with(&format!("{r}\n  no remote  M-1  feat/x at 0123456 | invoices\n")));
}

#[test]
fn finished_milestones_without_a_branch_on_record_come_with_the_command_that_puts_it_there() {
    let s = Store::temp();
    let r = checkout(&s, "app");
    let finished = |result: &str| {
        let m = ticket(&s, "milestone", "search", None, &r);
        let t = done(&s, &m, &r);
        s.set_status(m.id, "done", Some(result)).unwrap();
        (m, t)
    };
    // its result names a branch that is there; or two; or none (a plain word, or the task's own branch, is none)
    let (one, a) = finished("branch feat/search, reviewed.");
    ran(&r, &["branch", "feat/search", &branch_of(&a, 0)]);
    let (two, b) = finished("on `feat/a` (and feat/b): see the docs");
    ["feat/a", "feat/b", "docs"].iter().for_each(|n| { ran(&r, &["branch", n, &branch_of(&b, 0)]); });
    let (three, c) = finished("see the docs and kfk/T3");
    s.set_field(three.id, "owner", "o2").unwrap();
    // one with work left, and one that never began
    let open = ticket(&s, "milestone", "open", None, &r);
    done(&s, &open, &r);
    ticket(&s, "task", "to do", Some(open.id), &r);
    ticket(&s, "milestone", "empty", None, &r);
    let row = |m: &Task, who: &str, branch: &str, more: &str| format!("  {}  search{who}\n      kfk task branch {} {branch} --repo {r}{more}\n", m.label, m.label);
    let want = [row(&one, "", "feat/search", ""), row(&two, "", "<branch>", "    # its result names feat/a, feat/b"), row(&three, " (o2)", "<branch>", "")].concat();
    assert_eq!(said(&all(&s)), format!("no branch on record, and work that is not in the main branch: 3\n{want}kfk sends nothing: the push, the pull request and the merge are yours."));
    // what is in main already is not asked for, however it got there
    ran(&r, &["merge", "-q", "--squash", &branch_of(&c, 0)]);
    ran(&r, &["commit", "-q", "-m", "squashed"]);
    ran(&r, &["merge", "-q", "--squash", "feat/search"]);
    ran(&r, &["commit", "-q", "-m", "squashed too"]);
    ran(&r, &["push", "-q", "origin", "main"]);
    assert_eq!(all(&s).unrecorded.iter().map(|u| u.milestone.as_str()).collect::<Vec<_>>(), ["M-2"]);
}

#[test]
fn an_address_is_shown_without_who_signs_in_with_it() {
    for (url, name) in [("https://github.com/acme/app.git", "acme/app"), ("git@github.com:acme/app.git", "acme/app"), ("https://me:secret@example.com/app/", "example.com/app"), ("ssh://git@host:22/acme/app", "acme/app"), ("app", "app")] {
        assert_eq!(slug(url), name);
    }
    let heads: Vec<String> = ["main", "feat/a", "v2", "docs", "kfk/T1"].iter().map(|h| h.to_string()).collect();
    assert_eq!(named_in("Merged \"feat/a\" and docs into main; v2. kfk/T1", &heads), ["feat/a", "v2"]);
}
