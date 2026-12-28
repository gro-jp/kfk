//! what is said to be ready holds nothing that nobody meant to send
mod common;
use common::*;

fn nobody(r: &str, revs: &[&str]) -> (State, Vec<String>) {
    let named = revs.iter().map(|rev| ran(r, &["log", "-1", "--format=%h %s", rev])).collect::<Vec<_>>().join(", ");
    held(&format!("{} commit{} on it that none of its tasks made: {named}", revs.len(), if revs.len() == 1 { "" } else { "s" }))
}

#[test]
fn what_the_owner_had_not_sent_when_the_tasks_began_holds_it_also_once_they_took_it_back() {
    let s = Store::temp();
    let r = checkout(&s, "app");
    ran(&r, &["checkout", "-q", "-b", "wip"]);
    (1..=4).for_each(|n| commit(&r, "wip.txt", &format!("{n}"), &format!("try {n}")));
    let tries = ["wip", "wip~1", "wip~2"].map(|rev| ran(&r, &["log", "-1", "--format=%h %s", rev])).join(", ");
    let m = milestone(&s, &r);
    let t = done(&s, &m, &r);
    ran(&r, &["branch", "feat/x", &of(&t)]);
    close(&s, &m, "feat/x");
    let want = held(&format!("4 commits on it that none of its tasks made: {tries}, and 1 more"));
    assert_eq!(stands(&s, &m), want);
    // they amend it, and then delete the branch: the commits are on no branch of theirs, and still on this one
    ran(&r, &["commit", "-q", "--amend", "-m", "try 4, without the password"]);
    assert_eq!(stands(&s, &m), want);
    ran(&r, &["checkout", "-q", "main"]);
    ran(&r, &["branch", "-q", "-D", "wip"]);
    assert_eq!(stands(&s, &m), want);
    // once origin has them on another branch that is said, and holds nothing
    ran(&r, &["push", "-q", "origin", "feat/x~1:refs/heads/shared"]);
    assert_eq!(stands(&s, &m), (State::Ready, vec![format!("4 commits on it that none of its tasks made, and that origin has on another branch: {tries}, and 1 more")]));
}

#[test]
fn what_the_owner_commits_later_holds_it_however_it_came_there() {
    let s = Store::temp();
    let r = checkout(&s, "app");
    let (after, rebased, fixed) = (milestone(&s, &r), milestone(&s, &r), milestone(&s, &r));
    let (a, b, c) = (done(&s, &after, &r), done(&s, &rebased, &r), done(&s, &fixed, &r));
    commit(&r, "own.txt", "x", "the owner's, not sent");
    // the branch to integrate on begins at the checkout; or main is merged into it; or an agent rebased onto main
    let at = integrate(&s, &r, "feat/after", "main");
    merge(&at, &of(&a));
    close(&s, &after, "feat/after");
    assert_eq!(stands(&s, &after), nobody(&r, &["main"]));
    ran(&workdir(&s, &b).unwrap(), &["rebase", "-q", "main"]);
    ran(&r, &["branch", "feat/rebased", &of(&b)]);
    close(&s, &rebased, "feat/rebased");
    assert_eq!(stands(&s, &rebased), nobody(&r, &["main"]));
    // what the orchestrator does on the branch itself is the milestone's own, and what a later task begins on too
    let at = integrate(&s, &r, "feat/fixed", "origin/main");
    squash(&at, &of(&c), "T-3, squashed");
    commit(&at, "fix.txt", "x", "make it fit");
    let later = ticket(&s, "", "later", Some(fixed.id), &r);
    s.set_field(later.id, "base", "feat/fixed").unwrap();
    let tree = workdir(&s, &s.task(later.id).unwrap()).unwrap();
    commit(&tree, "later.txt", "x", "later work");
    s.set_status(later.id, "done", None).unwrap();
    ran(&at, &["merge", "-q", "--ff-only", &of(&later)]);
    close(&s, &fixed, "feat/fixed");
    assert_eq!(stands(&s, &fixed), ready());
}

#[test]
fn a_copy_of_the_owners_commit_is_the_owners() {
    let s = Store::temp();
    let r = checkout(&s, "app");
    ran(&r, &["checkout", "-q", "-b", "wip"]);
    commit(&r, "own.txt", "x", "the owner's, not sent");
    let (rebased, picked, squashed) = (milestone(&s, &r), milestone(&s, &r), milestone(&s, &r));
    let (a, b, c) = (done(&s, &rebased, &r), done(&s, &picked, &r), done(&s, &squashed, &r));
    ran(&r, &["checkout", "-q", "main"]);
    commit(&r, "main.txt", "x", "main goes on");
    push(&r);
    let at = integrate(&s, &r, "feat/rebased", &of(&a));
    ran(&at, &["rebase", "-q", "origin/main"]);
    close(&s, &rebased, "feat/rebased");
    assert_eq!(stands(&s, &rebased), nobody(&r, &["feat/rebased~1"]));
    let at = integrate(&s, &r, "feat/picked", "origin/main");
    ran(&at, &["cherry-pick", &format!("main~1..{}", of(&b))]);
    // (amended after that: still not the milestone's)
    ran(&at, &["reset", "-q", "--hard", "HEAD~1"]);
    ran(&at, &["commit", "-q", "--amend", "-m", "with another subject"]);
    ran(&at, &["cherry-pick", &of(&b)]);
    close(&s, &picked, "feat/picked");
    // (the copy is named, and what it is a copy of)
    assert_eq!(stands(&s, &picked), nobody(&r, &["feat/picked~1", "wip"]));
    // a squash holds what the task's branch began on, under a subject of its own
    let at = integrate(&s, &r, "feat/squashed", "origin/main");
    squash(&at, &of(&c), "all of it");
    close(&s, &squashed, "feat/squashed");
    assert_eq!(stands(&s, &squashed), nobody(&r, &["wip"]));
}

#[test]
fn where_the_branch_of_a_task_is_gone_its_commits_are_nobodys() {
    let s = Store::temp();
    let r = checkout(&s, "app");
    let m = milestone(&s, &r);
    let t = done(&s, &m, &r);
    ran(&r, &["branch", "feat/x", &of(&t)]);
    close(&s, &m, "feat/x");
    assert_eq!(stands(&s, &m), ready());
    ran(&r, &["worktree", "remove", &workdir(&s, &t).unwrap()]);
    ran(&r, &["branch", "-q", "-D", &of(&t)]);
    assert_eq!(stands(&s, &m), nobody(&r, &["feat/x"]));
    // a branch that the task's result names counts for what was done on it since the task is there
    let old = std::process::Command::new("git").args(["-C", &r, "commit-tree", "-m", "a spike", "-p", "main", "main^{tree}"]).env("GIT_AUTHOR_DATE", "2020-01-01T00:00:00Z").output().unwrap();
    assert!(old.status.success());
    ran(&r, &["checkout", "-q", "-b", "spike/auth"]);
    fs::write(format!("{r}/spike.txt"), "x").unwrap();
    ran(&r, &["add", "-A"]);
    let spiked = std::process::Command::new("git").args(["-C", &r, "commit", "-q", "-m", "a spike of the owner's"]).env("GIT_COMMITTER_DATE", "2020-01-01T00:00:00Z").status().unwrap();
    assert!(spiked.success());
    let two = milestone(&s, &r);
    let t = done(&s, &two, &r);
    s.set_status(t.id, "done", Some("branch spike/auth, check passed on attempt 1")).unwrap();
    ran(&r, &["branch", "feat/y", "spike/auth"]);
    close(&s, &two, "feat/y");
    assert_eq!(stands(&s, &two), nobody(&r, &["spike/auth"]));
}

#[test]
fn work_of_another_milestone_goes_along_only_where_it_lands_itself() {
    let s = Store::temp();
    let r = checkout(&s, "app");
    let (one, two) = (milestone(&s, &r), milestone(&s, &r));
    let (a, b) = (done(&s, &one, &r), done(&s, &two, &r));
    ran(&r, &["branch", "feat/one", &of(&a)]);
    let at = integrate(&s, &r, "feat/two", &of(&b));
    merge(&at, "feat/one");
    close(&s, &one, "feat/one");
    close(&s, &two, "feat/two");
    let whose = |what: &str| held(&format!("work of M-1 on it, which is not to land yet: {what}"));
    assert_eq!((stands(&s, &one), stands(&s, &two)), (ready(), ready()));
    s.pause(one.id, How::Finish).unwrap();
    assert_eq!(stands(&s, &two), whose("T-1"));
    // it is refused and goes on: what is here is an older state of it, by its task and by what is on record
    s.resume(one.id).unwrap();
    s.set_status(one.id, "todo", None).unwrap();
    commit(&workdir(&s, &a).unwrap(), "more.txt", "x", "put right");
    ran(&r, &["branch", "-q", "-f", "feat/one", &of(&a)]);
    branch_on_record(&s, &one, "feat/one", None).unwrap();
    assert_eq!(stands(&s, &two), whose("T-1"));
    ran(&workdir(&s, &a).unwrap(), &["commit", "-q", "--amend", "-m", "put right again"]);
    ran(&r, &["branch", "-q", "-m", &of(&a), "feat/renamed"]);
    s.set_status(a.id, "done", Some("branch feat/renamed, check passed on attempt 1")).unwrap();
    assert_eq!(stands(&s, &two), whose("T-1"));
    // origin has it on a branch: that does not make it ready for main
    ran(&r, &["push", "-q", "origin", "feat/one"]);
    assert_eq!(stands(&s, &two), whose("T-1"));
    // it is in main, by a squash, and has no record any more: nobody waits for it
    branch_on_record(&s, &one, "", None).unwrap();
    squash(&r, "feat/one", "one, squashed");
    push(&r);
    assert_eq!(stands(&s, &two), ready());
}

#[test]
fn a_dropped_task_of_a_milestone_that_lands_and_one_under_no_milestone_hold_it() {
    let s = Store::temp();
    let r = checkout(&s, "app");
    let (one, two) = (milestone(&s, &r), milestone(&s, &r));
    let (kept, dropped, b) = (done(&s, &one, &r), done(&s, &one, &r), done(&s, &two, &r));
    let alone = ticket(&s, "task", "alone", None, &r);
    commit(&workdir(&s, &alone).unwrap(), "alone.txt", "x", "work of its own");
    s.set_status(dropped.id, "cancelled", None).unwrap();
    ran(&r, &["branch", "feat/one", &of(&kept)]);
    close(&s, &one, "feat/one");
    let at = integrate(&s, &r, "feat/two", &of(&b));
    merge(&at, &of(&dropped));
    close(&s, &two, "feat/two");
    assert_eq!(stands(&s, &two), held("work on it that M-1 does not land: T-2"));
    merge(&at, &of(&alone));
    close(&s, &two, "feat/two");
    assert_eq!(stands(&s, &two).1, ["work on it of tickets that are under no milestone: T-4", "work on it that M-1 does not land: T-2"]);
}

#[test]
fn two_milestones_squashed_onto_one_branch_land_together_or_not_at_all() {
    let s = Store::temp();
    let r = checkout(&s, "app");
    let (one, two) = (milestone(&s, &r), milestone(&s, &r));
    let (a, b) = (done(&s, &one, &r), done(&s, &two, &r));
    let at = integrate(&s, &r, "kfk/both", "origin/main");
    squash(&at, &of(&a), "one");
    squash(&at, &of(&b), "two");
    close(&s, &one, "kfk/both");
    close(&s, &two, "kfk/both");
    assert_eq!((stands(&s, &one), stands(&s, &two)), (ready(), ready()));
    s.pause(one.id, How::Finish).unwrap();
    assert_eq!(stands(&s, &two), held("work of M-1 on it, which is not to land yet: what it has on record"));
    // (another task that was only moved up to it made nothing)
    s.resume(one.id).unwrap();
    let third = milestone(&s, &r);
    let t = ticket(&s, "", "begins there", Some(third.id), &r);
    ran(&workdir(&s, &t).unwrap(), &["merge", "-q", "--ff-only", "kfk/both"]);
    assert_eq!(stands(&s, &two), ready());
}

#[test]
fn what_is_held_for_anothers_work_holds_what_its_own_is_on() {
    let s = Store::temp();
    let r = checkout(&s, "app");
    let (one, two, three) = (milestone(&s, &r), milestone(&s, &r), milestone(&s, &r));
    let (a, b, c) = (done(&s, &one, &r), done(&s, &two, &r), done(&s, &three, &r));
    ran(&r, &["branch", "feat/one", &of(&a)]);
    let at = integrate(&s, &r, "feat/two", &of(&b));
    merge(&at, "feat/one");
    // (the third has the work of the second alone)
    let at = integrate(&s, &r, "feat/three", &of(&c));
    merge(&at, &of(&b));
    [(&one, "feat/one"), (&two, "feat/two"), (&three, "feat/three")].iter().for_each(|(m, b)| close(&s, m, b));
    assert_eq!(stands(&s, &three), ready());
    s.pause(one.id, How::Finish).unwrap();
    assert_eq!(stands(&s, &two), held("work of M-1 on it, which is not to land yet: T-1"));
    assert_eq!(stands(&s, &three), held("work of M-2 on it, which is not to land yet: T-2"));
}
