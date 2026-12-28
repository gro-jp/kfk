mod common;
use common::*;
use kfk_store::{Gate, Landing};

/// a milestone in a repository, or in a plain directory
fn milestone(s: &Store, repo: &str) -> Task {
    s.task(s.add_task(&Task { title: "invoices".into(), kind: "milestone".into(), class: "impl".into(), repo: repo.into(), ..Default::default() }).unwrap()).unwrap()
}
/// a task that is done, beneath a ticket, with a commit on a branch of its own where `commits`
fn done(s: &Store, under: &Task, repo: &str, commits: bool) -> Task {
    let t = s.task(s.add_task(&Task { title: "part".into(), spec: "s".into(), dod: "d".into(), chk: "true".into(), class: "impl".into(), parent: Some(under.id), repo: repo.into(), ..Default::default() }).unwrap()).unwrap();
    if commits {
        let at = workdir(s, &t).unwrap();
        fs::write(format!("{at}/{}.txt", t.label), "its own").unwrap();
        commit(&at);
    }
    s.set_status(t.id, "done", None).unwrap();
    s.task(t.id).unwrap()
}
/// what the task's result says of where its work is
fn says(s: &Store, t: &Task, result: &str) {
    s.set_status(t.id, "done", Some(result)).unwrap();
}
/// another repository of the test's
fn second(s: &Store, name: &str) -> String {
    let r = format!("{}/{name}", s.kh);
    fs::create_dir_all(&r).unwrap();
    assert!(git(&r, &["init", "-q"]).0);
    commit(&r);
    r
}
fn branch(r: &str, args: &[&str]) {
    assert!(git(r, &[&["branch"], args].concat()).0, "{args:?}");
}
fn put(s: &Store, m: &Task, branch: &str, dir: Option<&str>) -> OnRecord {
    branch_on_record(s, m, branch, dir).unwrap()
}
fn refused(s: &Store, m: &Task, branch: &str, dir: Option<&str>) -> String {
    branch_on_record(s, m, branch, dir).unwrap_err().to_string()
}
fn on_record(s: &Store, m: &Task) -> Vec<(String, String)> {
    s.landings_of(m.id).unwrap().into_iter().map(|l| (l.branch, l.sha)).collect()
}
fn lacks(branch: &str, tasks: &[&Task]) -> String {
    let named = tasks.iter().map(|t| t.label.as_str()).collect::<Vec<_>>().join(", ");
    format!("{branch} does not hold every commit of {named}: merge what belongs to the work and put the branch on record again (nothing is missing after a rebase or a squash, or where the work was done another way)")
}

/// The branch and its commit are on record, one in each repository however it is named, and what became of the branch
/// since is said.
#[test]
fn the_branch_is_on_record_at_the_commit_it_is_at() {
    let _g = env_lock();
    let s = Store::temp();
    let r = repo(&s);
    let m = milestone(&s, &r);
    let (one, two) = (done(&s, &m, &r, true), done(&s, &m, &r, true));
    let sha = |b: &str| git(&r, &["rev-parse", b]).1;
    let said = |b: &str| format!("{}: {b} at {} in {} is on record", m.label, &sha(b)[..7], top(&r));
    branch(&r, &["feat/x", &branch_of(&one, 0)]);
    let was = sha("feat/x");
    assert_eq!(put(&s, &m, " feat/x ", None), OnRecord { said: said("feat/x"), notes: vec![lacks("feat/x", &[&two])] });
    assert_eq!(on_record(&s, &m), [("feat/x".to_string(), was)]);
    // the same repository by one of its worktrees and by a directory in it: one record, of what the branch is at then
    let int = format!("{}/int", s.kh);
    assert!(git(&r, &["worktree", "add", "-q", &int, "feat/x"]).0);
    assert!(git(&int, &["-c", "user.email=t@t", "-c", "user.name=t", "merge", "-q", "--no-edit", &branch_of(&two, 0)]).0);
    fs::create_dir_all(format!("{int}/src")).unwrap();
    let now = |s: &Store| since(&s.landings_of(m.id).unwrap()[0]).unwrap();
    assert_eq!(now(&s), Since::Moved(sha("feat/x")[..7].to_string()));
    assert_eq!(put(&s, &m, "feat/x", Some(&format!("{int}/src"))), OnRecord { said: said("feat/x"), notes: vec![] });
    assert_eq!(on_record(&s, &m), [("feat/x".to_string(), sha("feat/x"))]);
    // (the worktree it was integrated in is removed, and the branch is still found)
    assert!(git(&r, &["worktree", "remove", &int]).0);
    assert_eq!(now(&s), Since::There);
    // a milestone that is done takes one as well; one with nothing on it is asked about; one that is deleted is gone
    s.set_status(m.id, "done", None).unwrap();
    branch(&r, &["-M", "master", "main"]);
    branch(&r, &["empty", "main"]);
    assert_eq!(put(&s, &s.task(m.id).unwrap(), "empty", None).notes, ["empty holds no commit that is not in main already: was the work integrated on it?".to_string(), lacks("empty", &[&one, &two])]);
    branch(&r, &["-D", "empty"]);
    assert_eq!(now(&s), Since::Gone);
    let away = Landing { repo: format!("{}/nowhere", s.kh), ..s.landings_of(m.id).unwrap()[0].clone() };
    assert!(since(&away).unwrap_err().to_string().starts_with(&format!("git could not say which branches {} has: ", away.repo)));
    // A repository that has no checkout of its own is found where the worktree is, whatever its git directory is
    // called. It has branches of the same names as the tasks', whose work was in the other one.
    for name in ["bare.git", "beside/.git"] {
        let (bare, at) = (format!("{}/{name}", s.kh), format!("{}/of-{}", s.kh, name.len()));
        assert!(git(&r, &["clone", "-q", "--bare", &r, &bare]).0 && git(&bare, &["worktree", "add", "-q", "-b", "feat/y", &at, "feat/x"]).0);
        assert_eq!(put(&s, &m, "feat/y", Some(&at)).notes, Vec::<String>::new());
        assert!(s.landings_of(m.id).unwrap().iter().any(|l| l.top == top(&at) && l.branch == "feat/y"));
    }
}

/// What the branch is said not to hold is work that belongs on it, and nothing else.
#[test]
fn only_what_belongs_to_the_work_is_missed_on_the_branch() {
    let _g = env_lock();
    let s = Store::temp();
    let r = repo(&s);
    let m = milestone(&s, &r);
    // one that never had a branch, one that is not done, and a review that committed what it found
    done(&s, &m, &r, false);
    let (open, review) = (done(&s, &m, &r, true), done(&s, &m, &r, true));
    s.set_status(open.id, "todo", None).unwrap();
    s.set_field(review.id, "reviews", &open.label).unwrap();
    // one that failed, was split, and is done by its parts: what its own attempts left is not the work, theirs is
    let split = done(&s, &m, &r, true);
    let part = done(&s, &split, &r, true);
    s.set_status(split.id, "done", None).unwrap();
    // one that passed, and was given another part afterwards: both are
    let passed = done(&s, &m, &r, true);
    s.set_status(passed.id, "todo", None).unwrap();
    assert!(s.claim(passed.id, me()).unwrap());
    let Gate::Started { run, .. } = s.begin_run(passed.id, me(), 1, "sonnet", "medium", &[]).unwrap() else { panic!() };
    s.run_end(run, "pass", Some(0), "x").unwrap();
    s.set_status(passed.id, "done", None).unwrap();
    let after = done(&s, &passed, &r, true);
    s.set_status(passed.id, "done", None).unwrap();
    // one whose only part was dropped: what it did itself is the work
    let whole = done(&s, &m, &r, true);
    s.set_status(done(&s, &whole, &r, true).id, "cancelled", None).unwrap();
    s.set_status(whole.id, "done", None).unwrap();
    // one under a task that was dropped
    let dropped = done(&s, &m, &r, false);
    done(&s, &dropped, &r, true);
    s.set_status(dropped.id, "cancelled", None).unwrap();
    // its branch was renamed, it went to another one, or to none: its result says so
    let (renamed, switched, detached) = (done(&s, &m, &r, true), done(&s, &m, &r, false), done(&s, &m, &r, false));
    branch(&r, &["-m", &branch_of(&renamed, 0), "feat/parser"]);
    says(&s, &renamed, "branch feat/parser, check passed on attempt 1 (sonnet/medium, slot 1)");
    branch(&r, &["feat/other", "feat/parser"]);
    branch(&r, &[&branch_of(&switched, 0), "HEAD"]);
    says(&s, &switched, "branch feat/other, check passed on attempt 1 (sonnet/medium, slot 1)");
    let commit_of = git(&r, &["rev-parse", "--short", "feat/parser"]).1;
    says(&s, &detached, &format!("commit {commit_of}, check passed on attempt 1 (sonnet/medium, slot 1)"));
    // one that only read an old version, and was left there
    let read = done(&s, &m, &r, false);
    says(&s, &read, &format!("commit {}, check passed on attempt 1 (sonnet/medium, slot 1)", git(&r, &["rev-parse", "--short", "HEAD"]).1));
    // (what a person writes is not taken for a name)
    let by_hand = done(&s, &m, &r, true);
    says(&s, &by_hand, "branch and tests are fine, see the notes");
    branch(&r, &["feat/x"]);
    let notes = put(&s, &m, "feat/x", None).notes;
    assert_eq!(notes, ["feat/x holds no commit that is not in master already: was the work integrated on it?".to_string(), lacks("feat/x", &[&part, &passed, &after, &whole, &renamed, &switched, &detached, &by_hand])]);
    // on a branch that holds the renamed one's commit the three are not missed any longer
    branch(&r, &["-f", "feat/x", "feat/parser"]);
    assert_eq!(put(&s, &m, "feat/x", None).notes, [lacks("feat/x", &[&part, &passed, &after, &whole, &by_hand])]);
}

/// The branch of a task may begin at commits that are not in the main one: they are not what the task left.
#[test]
fn a_task_that_committed_nothing_left_nothing_wherever_its_branch_began() {
    let _g = env_lock();
    let s = Store::temp();
    let r = repo(&s);
    assert!(git(&r, &["checkout", "-q", "-b", "develop"]).0);
    commit(&r);
    let m = milestone(&s, &r);
    let read = done(&s, &m, &r, false);
    s.set_status(read.id, "todo", None).unwrap();
    workdir(&s, &read).unwrap();
    s.set_status(read.id, "done", None).unwrap();
    assert_eq!(branches_to_record(&s, &m).unwrap(), (vec![], vec![]));
    // the same where kfk knows no branch that the work lands on; and what one did commit there is said
    branch(&r, &["-m", "master", "trunk"]);
    assert_eq!(branches_to_record(&s, &m).unwrap(), (vec![], vec![]));
    let wrote = done(&s, &m, &r, true);
    assert_eq!(branches_to_record(&s, &m).unwrap().0, [format!("kfk task branch {} <branch> --repo {}", m.label, top(&r))]);
    branch(&r, &["feat/x"]);
    assert_eq!(put(&s, &m, "feat/x", None).notes, [lacks("feat/x", &[&wrote])]);
    // a branch that is no further than the one the milestone starts from, which is further than main
    branch(&r, &["main", "trunk"]);
    s.set_field(m.id, "base", "develop").unwrap();
    assert_eq!(put(&s, &s.task(m.id).unwrap(), "feat/x", None).notes[0], "feat/x holds no commit that is not in develop or main already: was the work integrated on it?");
}

/// One repository is one place, however many of its worktrees the tasks name; and a command that is shown can be run
/// as it stands.
#[test]
fn a_repository_is_asked_for_once_and_its_place_is_quoted_where_that_is_needed() {
    let _g = env_lock();
    let s = Store::temp();
    let r = repo(&s);
    branch(&r, &["-M", "main"]);
    let (bare, a, b) = (format!("{}/my code/.git", s.kh), format!("{}/my code/a", s.kh), format!("{}/my code/b", s.kh));
    assert!(git(&r, &["clone", "-q", "--bare", &r, &bare]).0);
    [&a, &b].iter().for_each(|at| assert!(git(&bare, &["worktree", "add", "-q", at]).0));
    let m = milestone(&s, &a);
    [&a, &b].iter().for_each(|at| { done(&s, &m, at, true); });
    assert_eq!(branches_to_record(&s, &m).unwrap(), (vec![format!("kfk task branch {} <branch> --repo '{}'", m.label, top(&a))], vec![]));
}

/// A task that left commits in another repository than the milestone's needs a branch there; one that only read there,
/// one in a plain directory, or in a directory that is gone, does not.
#[test]
fn a_second_repository_is_asked_for_where_there_are_commits() {
    let _g = env_lock();
    let s = Store::temp();
    let (r, api, plain) = (repo(&s), second(&s, "api"), format!("{}/plain", s.kh));
    fs::create_dir_all(&plain).unwrap();
    let m = milestone(&s, &r);
    let l = &m.label;
    let there: Vec<Task> = (0..12).map(|_| done(&s, &m, &api, true)).collect();
    done(&s, &m, &api, false);
    done(&s, &m, &plain, false);
    let gone = done(&s, &m, &r, false);
    s.set_field(gone.id, "repo", &format!("{}/was-here", s.kh)).unwrap();
    let mine = done(&s, &m, &r, true);
    branch(&r, &["feat/x", &branch_of(&mine, 0)]);
    let ten = there[..10].iter().map(|t| t.label.as_str()).collect::<Vec<_>>().join(", ");
    let command = |l: &str, at: &str| format!("kfk task branch {l} <branch> --repo {at}");
    let away = format!("{}/was-here is not there", s.kh);
    assert_eq!(put(&s, &m, "feat/x", None).notes, [format!("{ten} and 2 more left commits in {}, where no branch is on record: {}", top(&api), command(l, &top(&api))), format!("whether tasks left commits in another repository could not be told: {away}")]);
    // what is to be put on record, as the summary of the work says it; also of a milestone that is in no repository
    assert_eq!(branches_to_record(&s, &m).unwrap(), (vec![command(l, &top(&api)), command(l, &top(&r))], vec![away.clone()]));
    s.set_field(gone.id, "repo", &r).unwrap();
    let p = milestone(&s, &plain);
    assert_eq!(refused(&s, &p, "feat/x", None), format!("{0} works in no git repository, so it has no branch to put on record: go on with kfk task done {0} (work in another repository: --repo <dir>)", p.label));
    assert_eq!(branches_to_record(&s, &p).unwrap(), (vec![], vec![]));
    let lost = done(&s, &p, &plain, false);
    s.set_field(lost.id, "repo", &format!("{}/was-here", s.kh)).unwrap();
    assert_eq!(refused(&s, &p, "feat/x", None), format!("{} itself is in no git repository, and whether its tasks left commits in others could not be told: {away}", p.label));
    done(&s, &p, &api, true);
    assert_eq!(refused(&s, &p, "feat/x", None), format!("{} itself is in no git repository, and its tasks left commits in others: {}", p.label, command(&p.label, &top(&api))));
    // (all of its tasks' branches merged there)
    branch(&api, &["feat/api", &branch_of(&there[0], 0)]);
    let int = format!("{}/int-api", s.kh);
    assert!(git(&api, &["worktree", "add", "-q", &int, "feat/api"]).0);
    there.iter().for_each(|t| assert!(git(&int, &["-c", "user.email=t@t", "-c", "user.name=t", "merge", "-q", "--no-edit", &branch_of(t, 0)]).0));
    assert_eq!(put(&s, &m, "feat/api", Some(&api)).notes, Vec::<String>::new());
    assert_eq!((put(&s, &m, "feat/x", None).notes, s.landings_of(m.id).unwrap().len()), (vec![], 2));
    // taken off: which one is said where there are two; one whose repository is gone goes by where it was
    assert_eq!(refused(&s, &m, "", None), format!("{l} has a branch on record in 2 repositories: say which one (--repo <dir>): {}, {}", top(&api), top(&r)));
    assert_eq!(put(&s, &m, "", Some(&format!("{r}/."))).said, format!("{l}: feat/x in {} is on record no longer", top(&r)));
    assert_eq!(refused(&s, &m, "", Some(&r)), format!("{l} has no branch on record in {r}"));
    let was = top(&api);
    fs::rename(&api, format!("{api}-moved")).unwrap();
    s.set_status(m.id, "cancelled", None).unwrap();
    let m = s.task(m.id).unwrap();
    assert_eq!(put(&s, &m, "", Some(&was)).said, format!("{l}: feat/api in {was} is on record no longer"));
    assert_eq!(refused(&s, &m, "", None), format!("{l} has no branch on record"));
}

#[test]
fn what_cannot_be_a_milestones_branch_is_refused_with_what_to_do() {
    let _g = env_lock();
    let s = Store::temp();
    let r = repo(&s);
    let t = top(&r);
    branch(&r, &["-M", "trunk"]);
    ["main", "release/2", "feat/x"].iter().for_each(|b| branch(&r, &[b]));
    let m = milestone(&s, &r);
    let l = &m.label;
    // a name that is no branch's: also one that only begins others, or that git would take for a commit
    for name in ["feat", "feat/*", "feat/x~0", "refs/heads/feat/x", "nope"] {
        assert_eq!(refused(&s, &m, name, None), format!("{t} has no branch {name} (git -C {t} branch lists them)"));
    }
    // what the work lands on: main, the default branch of origin, and the branch the milestone starts from
    let lands = |b: &str| format!("{b} is what the work lands on, so there is nothing to put on record: go on with kfk task done {l}, or integrate on a branch of its own and record that");
    assert_eq!(refused(&s, &m, "main", None), lands("main"));
    put(&s, &m, "trunk", None);
    assert!(git(&r, &["update-ref", "refs/remotes/origin/trunk", "trunk"]).0 && git(&r, &["symbolic-ref", "refs/remotes/origin/HEAD", "refs/remotes/origin/trunk"]).0);
    assert_eq!(refused(&s, &m, "trunk", None), lands("trunk"));
    s.set_field(m.id, "base", "origin/release/2").unwrap();
    let m = s.task(m.id).unwrap();
    assert_eq!(refused(&s, &m, "release/2", None), lands("release/2"));
    // (a branch of that name in another repository is another branch; and there nothing says yet what is landed on)
    let api = second(&s, "api");
    branch(&api, &["-M", "release/2"]);
    assert_eq!(put(&s, &m, "release/2", Some(&api)).notes, Vec::<String>::new());
    // where there is no repository, and a ticket that is none of these
    let plain = format!("{}/plain", s.kh);
    fs::create_dir_all(&plain).unwrap();
    assert_eq!(refused(&s, &m, "feat/x", Some(&plain)), format!("{plain} is in no git repository"));
    assert_eq!(refused(&s, &m, "feat/x", Some("/no/such/place")), "there is no directory /no/such/place");
    let task = done(&s, &m, &r, false);
    assert_eq!(refused(&s, &task, "feat/x", None), format!("{} is a task: a branch is put on record for a milestone", task.label));
    s.set_status(m.id, "cancelled", None).unwrap();
    assert_eq!(refused(&s, &s.task(m.id).unwrap(), "feat/x", None), format!("{l} was cancelled: kfk task reopen {l} first"));
}
