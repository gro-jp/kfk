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
    note_start(&s, &t, &r, "kfk/T1", at(&r, "HEAD")).unwrap();
    note_start(&s, &t, &r, "kfk/none", first.clone()).unwrap();
    assert_eq!(starts(&s, &t), []);
    note_start(&s, &t, &r, "kfk/T1", first.clone()).unwrap();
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
