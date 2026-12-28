mod common;
use common::*;
use kfk_store::Landing;

/// a milestone in a repository, or in a plain directory
fn milestone(s: &Store, repo: &str) -> Task {
    s.task(s.add_task(&Task { title: "invoices".into(), kind: "milestone".into(), class: "impl".into(), repo: repo.into(), ..Default::default() }).unwrap()).unwrap()
}
/// a task beneath it that is done, with a commit on a branch of its own where `commits`
fn done(s: &Store, m: &Task, repo: &str, commits: bool) -> Task {
    let t = s.task(s.add_task(&Task { title: "part".into(), spec: "s".into(), dod: "d".into(), chk: "true".into(), class: "impl".into(), parent: Some(m.id), repo: repo.into(), ..Default::default() }).unwrap()).unwrap();
    if commits {
        let at = workdir(s, &t).unwrap();
        fs::write(format!("{at}/{}.txt", t.label), "its own").unwrap();
        commit(&at);
    }
    s.set_status(t.id, "done", None).unwrap();
    s.task(t.id).unwrap()
}
/// another repository of the test's
fn second(s: &Store, name: &str) -> String {
    let r = format!("{}/{name}", s.kh);
    fs::create_dir_all(&r).unwrap();
    assert!(git(&r, &["init", "-q"]).0);
    commit(&r);
    r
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

/// The branch and its commit are on record, one in each repository however it is named, and what the milestone's tasks
/// did that is not in it is said.
#[test]
fn the_branch_is_on_record_at_the_commit_it_is_at_with_what_it_does_not_hold() {
    let _g = env_lock();
    let s = Store::temp();
    let r = repo(&s);
    let m = milestone(&s, &r);
    let (one, two) = (done(&s, &m, &r, true), done(&s, &m, &r, true));
    // (one that never had a branch, and one that is not done, are not asked for)
    done(&s, &m, &r, false);
    let open = done(&s, &m, &r, true);
    s.set_status(open.id, "todo", None).unwrap();
    assert!(git(&r, &["branch", "feat/x", &branch_of(&one, 0)]).0 && git(&r, &["branch", "feat/x-2"]).0);
    let sha = |b: &str| git(&r, &["rev-parse", b]).1;
    let at = sha("feat/x");
    let first = put(&s, &m, " feat/x ", None);
    assert_eq!(first.said, format!("{}: feat/x at {} in {} is on record", m.label, &at[..7], top(&r)));
    assert_eq!(first.notes, [format!("feat/x does not hold every commit of {}: merge what is missing and put the branch on record again (after a rebase or a squash it is as it should be)", two.label)]);
    assert_eq!(on_record(&s, &m), [("feat/x".to_string(), at.clone())]);
    // the same repository by one of its worktrees and by a directory in it: one record, of what the branch is at then
    assert!(git(&r, &["-c", "user.email=t@t", "-c", "user.name=t", "worktree", "add", "-q", &format!("{}/int", s.kh), "feat/x"]).0);
    let int = format!("{}/int", s.kh);
    assert!(git(&int, &["-c", "user.email=t@t", "-c", "user.name=t", "merge", "-q", "--no-edit", &branch_of(&two, 0)]).0);
    fs::create_dir_all(format!("{int}/src")).unwrap();
    assert_eq!(since(&s.landings_of(m.id).unwrap()[0]).unwrap(), Since::Moved(sha("feat/x")[..7].to_string()));
    let again = put(&s, &m, "feat/x", Some(&format!("{int}/src")));
    assert_eq!((again.said, again.notes), (format!("{}: feat/x at {} in {} is on record", m.label, &sha("feat/x")[..7], top(&r)), vec![]));
    assert_eq!(on_record(&s, &m), [("feat/x".to_string(), sha("feat/x"))]);
    // (the worktree it was integrated in is removed, and the branch is still found)
    assert!(git(&r, &["worktree", "remove", &int]).0);
    assert_eq!(since(&s.landings_of(m.id).unwrap()[0]).unwrap(), Since::There);
    // a done milestone takes one as well, and a branch that is deleted is said to be gone
    s.set_status(m.id, "done", None).unwrap();
    put(&s, &s.task(m.id).unwrap(), "feat/x-2", None);
    assert!(git(&r, &["branch", "-D", "feat/x-2"]).0);
    assert_eq!(since(&s.landings_of(m.id).unwrap()[0]).unwrap(), Since::Gone);
    let away = Landing { repo: format!("{}/nowhere", s.kh), ..s.landings_of(m.id).unwrap()[0].clone() };
    assert!(since(&away).unwrap_err().to_string().starts_with(&format!("git could not say which branches {} has: ", away.repo)));
    // a repository that has no checkout of its own is found where the worktree is
    let (bare, at) = (format!("{}/bare.git", s.kh), format!("{}/of-bare", s.kh));
    assert!(git(&r, &["clone", "-q", "--bare", &r, &bare]).0 && git(&bare, &["worktree", "add", "-q", "-b", "feat/y", &at]).0);
    put(&s, &m, "feat/y", Some(&at));
    assert!(s.landings_of(m.id).unwrap().iter().any(|l| l.top == top(&at) && l.branch == "feat/y"));
}

/// A task that worked in another repository than the milestone's needs a branch there; one in a plain directory, or in
/// a directory that is gone, does not.
#[test]
fn a_second_repository_is_asked_for() {
    let _g = env_lock();
    let s = Store::temp();
    let (r, api, plain) = (repo(&s), second(&s, "api"), format!("{}/plain", s.kh));
    fs::create_dir_all(&plain).unwrap();
    let m = milestone(&s, &r);
    let there: Vec<Task> = (0..12).map(|_| done(&s, &m, &api, false)).collect();
    done(&s, &m, &plain, false);
    let gone = done(&s, &m, &r, false);
    s.set_field(gone.id, "repo", &format!("{}/was-here", s.kh)).unwrap();
    assert!(git(&r, &["branch", "feat/x"]).0 && git(&api, &["branch", "feat/api"]).0);
    let ten = there[..10].iter().map(|t| t.label.as_str()).collect::<Vec<_>>().join(", ");
    assert_eq!(put(&s, &m, "feat/x", None).notes, [format!("{ten} and 2 more worked in {0}, where no branch is on record: kfk task branch {1} <branch> --repo {0}", top(&api), m.label)]);
    assert_eq!(put(&s, &m, "feat/api", Some(&api)).notes, Vec::<String>::new());
    assert_eq!(s.landings_of(m.id).unwrap().len(), 2);
    // taken off: which one is said where there are two; one whose repository is gone goes by where it was
    let l = &m.label;
    assert_eq!(refused(&s, &m, "", None), format!("{l} has a branch on record in 2 repositories: say which one (--repo <dir>): {}, {}", top(&api), top(&r)));
    assert_eq!(put(&s, &m, "", Some(&format!("{r}/.")) ).said, format!("{l}: feat/x in {} is on record no longer", top(&r)));
    assert_eq!(refused(&s, &m, "", Some(&r)), format!("{l} has no branch on record in {r}"));
    let was = top(&api);
    fs::rename(&api, format!("{api}-moved")).unwrap();
    s.set_status(m.id, "cancelled", None).unwrap();
    let m = s.task(m.id).unwrap();
    assert_eq!(put(&s, &m, "", Some(&was)).said, format!("{l}: feat/api in {was} is on record no longer"));
    assert_eq!(refused(&s, &m, "", None), format!("{l} has no branch on record"));
    // whether there is a branch to integrate on at all
    let of = |repos: &[&str]| in_a_repository(repos.iter().map(|r| Task { repo: r.to_string(), ..Default::default() }).collect::<Vec<_>>().iter());
    assert!(of(&["", &plain, &r]) && !of(&["", &plain, &was]) && !of(&[]));
}

#[test]
fn what_cannot_be_a_milestones_branch_is_refused_with_what_to_do() {
    let _g = env_lock();
    let s = Store::temp();
    let r = repo(&s);
    let t = top(&r);
    assert!(git(&r, &["branch", "-M", "trunk"]).0 && git(&r, &["branch", "main"]).0 && git(&r, &["branch", "release/2"]).0 && git(&r, &["branch", "feat/x"]).0);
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
    assert_eq!(refused(&s, &s.task(m.id).unwrap(), "release/2", None), lands("release/2"));
    // where there is no repository, and a ticket that is none of these
    let plain = format!("{}/plain", s.kh);
    fs::create_dir_all(&plain).unwrap();
    assert_eq!(refused(&s, &m, "feat/x", Some(&plain)), format!("{plain} is in no git repository"));
    assert_eq!(refused(&s, &m, "feat/x", Some("/no/such/place")), "there is no directory /no/such/place");
    let p = milestone(&s, &plain);
    assert_eq!(refused(&s, &p, "feat/x", None), format!("{0} works in no git repository, so it has no branch to put on record: go on with kfk task done {0} (work in another repository: --repo <dir>)", p.label));
    let task = done(&s, &m, &r, false);
    assert_eq!(refused(&s, &task, "feat/x", None), format!("{} is a task: a branch is put on record for a milestone", task.label));
    s.set_status(m.id, "cancelled", None).unwrap();
    assert_eq!(refused(&s, &s.task(m.id).unwrap(), "feat/x", None), format!("{l} was cancelled: kfk task reopen {l} first"));
}
