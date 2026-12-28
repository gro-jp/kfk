//! the commit a task's branch begins at is noted when kfk makes the branch
mod common;
use common::*;
use std::os::unix::fs::PermissionsExt;

fn at(r: &str, rev: &str) -> String {
    git(r, &["rev-parse", rev]).1
}
fn starts(s: &Store, t: &Task) -> Vec<(String, String)> {
    s.starts_of(t.id).unwrap().into_iter().map(|b| (b.branch, b.sha)).collect()
}

#[test]
fn it_is_what_was_checked_out_or_what_its_base_was_then() {
    let _g = env_lock();
    let s = Store::temp();
    let r = repo(&s);
    let first = at(&r, "HEAD");
    // (a tag that has words of its own is no commit, and stands for one)
    assert!(git(&r, &["-c", "user.email=t@t", "-c", "user.name=t", "tag", "-a", "-m", "x", "v1"]).0);
    let t = task(&s, "at what is checked out", "x", "true", &r);
    workdir(&s, &t).unwrap();
    commit(&r);
    let (now, tagged) = (at(&r, "HEAD"), Task { base: "v1".into(), ..task(&s, "at a tag", "x", "true", &r) });
    let next = task(&s, "at what is checked out later", "x", "true", &r);
    workdir(&s, &tagged).unwrap();
    workdir(&s, &next).unwrap();
    assert!(first != now);
    assert_eq!([starts(&s, &t), starts(&s, &tagged), starts(&s, &next)], [[("kfk/T1".to_string(), first.clone())], [("kfk/T2".to_string(), first.clone())], [("kfk/T3".to_string(), now)]]);
    let known = fs::canonicalize(format!("{r}/.git")).unwrap().display().to_string();
    assert_eq!(s.starts_of(t.id).unwrap()[0].repo, known);
    // the worktree is made again on the branch that is there: that began where it did
    fs::remove_dir_all(wt(&s, &t)).unwrap();
    assert!(git(&r, &["worktree", "prune"]).0);
    workdir(&s, &t).unwrap();
    assert_eq!(starts(&s, &t), [("kfk/T1".to_string(), first)]);
    // a plain directory has no branch
    let plain = task(&s, "no repo", "x", "true", "");
    workdir(&s, &plain).unwrap();
    assert_eq!(starts(&s, &plain), []);
}

#[test]
fn a_branch_that_kfk_did_not_make_has_none() {
    let _g = env_lock();
    let s = Store::temp();
    let r = repo(&s);
    let first = at(&r, "HEAD");
    let t = task(&s, "a branch of that name is there", "x", "true", &r);
    assert!(git(&r, &["branch", "kfk/T1"]).0);
    workdir(&s, &t).unwrap();
    assert_eq!(starts(&s, &t), []);
    // nor one that another git made at another commit, in the moment before kfk's
    commit(&r);
    note_start(&s, &t, &r, "kfk/T1", Some(at(&r, "HEAD"))).unwrap();
    note_start(&s, &t, &r, "kfk/none", Some(first.clone())).unwrap();
    assert_eq!(starts(&s, &t), []);
    note_start(&s, &t, &r, "kfk/T1", Some(first.clone())).unwrap();
    assert_eq!(starts(&s, &t), [("kfk/T1".to_string(), first)]);
}

#[test]
fn a_hook_that_fails_once_the_branch_is_made_changes_nothing_about_it() {
    let _g = env_lock();
    let s = Store::temp();
    let r = repo(&s);
    let hook = format!("{r}/.git/hooks/post-checkout");
    fs::create_dir_all(format!("{r}/.git/hooks")).unwrap();
    fs::write(&hook, "#!/bin/sh\nexit 1\n").unwrap();
    fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
    let t = task(&s, "x", "x", "true", &r);
    workdir(&s, &t).unwrap();
    assert_eq!(starts(&s, &t), [("kfk/T1".to_string(), at(&r, "HEAD"))]);
}

/// integrated, and cleared away by hand
fn cleared(s: &Store, r: &str, t: &Task) {
    assert!(git(r, &["worktree", "remove", "--force", &wt(s, t)]).0 && git(r, &["branch", "-D", &format!("kfk/{}", t.slug())]).0);
}

#[test]
fn what_is_on_record_is_never_of_an_earlier_branch() {
    let _g = env_lock();
    let s = Store::temp();
    let r = repo(&s);
    let first = at(&r, "HEAD");
    let t = task(&s, "x", "x", "true", &r);
    workdir(&s, &t).unwrap();
    let began = |branch: &str| start_of(&s, &t, &r, branch).unwrap().map(|b| b.sha);
    assert_eq!((began("kfk/T1"), began("kfk/T2")), (Some(first), None));
    // (a branch of that name in another repository is another branch)
    let clone = format!("{}/clone", s.kh);
    assert!(git(&s.kh, &["clone", "-q", &r, &clone]).0 && git(&clone, &["branch", "kfk/T1"]).0);
    assert_eq!(start_of(&s, &t, &clone, "kfk/T1").unwrap(), None);
    // made anew, at what a name stands for that only `git worktree add` understands: nothing is known then
    commit(&r);
    cleared(&s, &r, &t);
    workdir(&s, &Task { base: ":/by a test".into(), ..t.clone() }).unwrap();
    assert_eq!((starts(&s, &t), at(&r, "kfk/T1")), (vec![], at(&r, "HEAD")));
    // made anew by kfk, and a hook commits on it at once: git's log says where it began
    let hook = format!("{r}/.git/hooks/post-checkout");
    fs::create_dir_all(format!("{r}/.git/hooks")).unwrap();
    fs::write(&hook, "#!/bin/sh\ngit -c user.email=t@t -c user.name=t commit -q --allow-empty -m 'by a hook'\n").unwrap();
    fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
    cleared(&s, &r, &t);
    workdir(&s, &t).unwrap();
    fs::remove_file(&hook).unwrap();
    let second = at(&r, "HEAD");
    assert_eq!((starts(&s, &t), at(&r, "kfk/T1~1")), (vec![("kfk/T1".to_string(), second.clone())], second.clone()));
    // made anew by somebody else, further on: what they had is not the task's
    commit(&r);
    cleared(&s, &r, &t);
    assert!(git(&r, &["branch", "kfk/T1"]).0);
    assert_eq!((starts(&s, &t).len(), began("kfk/T1")), (1, None));
    workdir(&s, &t).unwrap();
    assert_eq!(starts(&s, &t), []);
    // git keeps no log here: then it is where it is
    assert!(git(&r, &["config", "core.logAllRefUpdates", "false"]).0);
    cleared(&s, &r, &t);
    workdir(&s, &t).unwrap();
    assert_eq!(began("kfk/T1"), Some(at(&r, "HEAD")));
    commit(&wt(&s, &t));
    assert!(began("kfk/T1") == Some(at(&r, "HEAD")) && began("kfk/T1") != Some(at(&r, "kfk/T1")));
}

#[test]
fn a_base_is_what_git_takes_the_name_for() {
    let _g = env_lock();
    let s = Store::temp();
    let r = repo(&s);
    // a tag and a branch of one name: git does not choose, and kfk does not for it
    assert!(git(&r, &["tag", "release"]).0);
    commit(&r);
    assert!(git(&r, &["branch", "release"]).0);
    let t = Task { base: "release".into(), ..task(&s, "x", "x", "true", &r) };
    assert!(workdir(&s, &t).unwrap_err().to_string().contains("ambiguous"));
    assert_eq!(starts(&s, &t), []);
}

#[test]
fn a_base_that_only_a_remote_has_is_where_the_tasks_own_branch_begins() {
    let _g = env_lock();
    let s = Store::temp();
    let (r, clone) = (repo(&s), format!("{}/clone", s.kh));
    let main = git(&r, &["branch", "--show-current"]).1;
    for name in ["theirs", "both"] {
        assert!(git(&r, &["checkout", "-q", "-b", name]).0);
        commit(&r);
    }
    assert!(git(&r, &["checkout", "-q", &main]).0 && git(&s.kh, &["clone", "-q", &r, &clone]).0);
    let begun = |title: &str, base: &str| {
        let t = Task { base: base.into(), ..task(&s, title, "x", "true", &clone) };
        workdir(&s, &t).map(|at| (git(&at, &["branch", "--show-current"]).1, starts(&s, &t)[0].1.clone()))
    };
    let theirs = at(&r, "theirs");
    assert_eq!(begun("only origin has it", "theirs").unwrap(), ("kfk/T1".into(), theirs.clone()));
    assert!(!git(&clone, &["rev-parse", "--verify", "--quiet", "refs/heads/theirs"]).0, "no branch of that name is made");
    // what is here comes first, origin next, and then another remote that alone has it, whatever it is called
    assert!(git(&clone, &["branch", "both", "origin/theirs"]).0);
    assert_eq!(begun("it is here as well", "both").unwrap().1, theirs);
    let first = at(&clone, "HEAD");
    for name in ["fork", "third", "team/up"] {
        assert!(git(&clone, &["remote", "add", name, &r]).0);
    }
    for name in ["fork/theirs", "team/up/mine", "fork/two", "third/two"] {
        assert!(git(&clone, &["update-ref", &format!("refs/remotes/{name}"), &first]).0);
    }
    assert_eq!(begun("origin and another", "theirs").unwrap(), ("kfk/T3".into(), theirs));
    assert_eq!(begun("another alone", "mine").unwrap(), ("kfk/T4".into(), first.clone()));
    // of two that have it none is taken, unless git is told which; and git makes no branch of the name
    let said = begun("two others", "two").unwrap_err().to_string();
    assert!(said.contains("Its base, two, is not there"), "{said}");
    // (nor is a pattern a name)
    assert!(begun("a pattern", "min*").unwrap_err().to_string().contains("Its base, min*, is not there"));
    assert!(git(&clone, &["config", "checkout.defaultRemote", "fork"]).0);
    assert_eq!(begun("one of two others", "two").unwrap(), ("kfk/T7".into(), first.clone()));
    assert_eq!(begun("before origin", "theirs").unwrap(), ("kfk/T8".into(), first));
    assert_eq!(git(&clone, &["for-each-ref", "--format=%(refname:short)", "refs/heads/two", "refs/heads/theirs", "refs/heads/mine"]).1, "");
    // where git refuses for another reason, that is not put down to the base
    let blocked = format!("{}/blocked", s.kh);
    assert!(git(&s.kh, &["clone", "-q", &r, &blocked]).0 && git(&blocked, &["branch", "kfk"]).0);
    let t = Task { base: "theirs".into(), ..task(&s, "a branch is in its way", "x", "true", &blocked) };
    let said = workdir(&s, &t).unwrap_err().to_string();
    assert!(said.contains("cannot lock ref") && !said.contains("is not there"), "{said}");
}

#[test]
fn a_repository_without_a_commit_checked_out_does_not_begin_at_the_remotes() {
    let _g = env_lock();
    let s = Store::temp();
    let (r, clone) = (repo(&s), format!("{}/clone", s.kh));
    assert!(git(&s.kh, &["clone", "-q", &r, &clone]).0 && git(&clone, &["checkout", "-q", "--orphan", "fresh"]).0);
    let t = task(&s, "x", "x", "true", &clone);
    let said = workdir(&s, &t).unwrap_err().to_string();
    assert!(said.contains("git worktree add failed"), "{said}");
    assert_eq!(starts(&s, &t), []);
}
