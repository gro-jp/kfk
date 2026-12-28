//! what a task left and the branch on record lacks, or has in another form
mod common;
use common::*;

/// one line of a file with nine others on each side
fn with(line: &str) -> String {
    (0..19).map(|n| if n == 9 { format!("{line}\n") } else { format!("line {n}\n") }).collect()
}

#[test]
fn what_a_task_began_on_and_no_log_here_knows_is_not_its_work() {
    let s = Store::temp();
    let r = checkout(&s, "app");
    a_colleagues(&s, &r);
    let (m, other) = (milestone(&s, &r), milestone(&s, &r));
    let t = done(&s, &m, &r);
    let looked = |m: &Task| {
        let t = ticket(&s, "", "look", Some(m.id), &r);
        workdir(&s, &t).unwrap();
        s.set_status(t.id, "done", None).unwrap();
    };
    looked(&m);
    looked(&other);
    let at = integrate(&s, &r, "feat/x", "origin/main");
    pick(&at, &of(&t));
    close(&s, &m, "feat/x");
    s.set_status(other.id, "done", None).unwrap();
    assert_eq!((stands(&s, &m), all(&s).unrecorded.len()), (ready(), 0));
    // merged with it later, it is named, and not to be merged
    let tree = workdir(&s, &t).unwrap();
    commit(&tree, "more.txt", "x", "more");
    let theirs = ran(&r, &["log", "-1", "--format=%h %s", "theirs"]);
    assert_eq!(stands(&s, &m), held(&format!("the work of T-1 is neither on it nor in main: its branch also has what none of its tasks made ({theirs}), so take over the rest alone, then kfk task branch M-1 feat/x --repo {r}")));
}

#[test]
fn a_branch_of_the_owners_that_is_deleted_holds_nothing_that_was_taken_from_it() {
    let s = Store::temp();
    let r = checkout(&s, "app");
    private(&r, "x");
    let m = milestone(&s, &r);
    let t = done(&s, &m, &r);
    let at = integrate(&s, &r, "feat/x", "origin/main");
    pick(&at, &of(&t));
    close(&s, &m, "feat/x");
    assert_eq!(stands(&s, &m), ready());
    ran(&r, &["checkout", "-q", "main"]);
    ran(&r, &["branch", "-q", "-D", "wip"]);
    assert_eq!(stands(&s, &m), ready());
}

#[test]
fn a_branch_that_was_renamed_is_still_the_tasks() {
    let s = Store::temp();
    let r = checkout(&s, "app");
    let m = milestone(&s, &r);
    let (a, b) = (done(&s, &m, &r), ticket(&s, "", "part", Some(m.id), &r));
    let tree = workdir(&s, &b).unwrap();
    ran(&tree, &["checkout", "-q", "-b", "feat/t2"]);
    commit(&tree, "part.txt", "x", "part");
    s.set_status(b.id, "done", Some("branch feat/t2, check passed on attempt 1")).unwrap();
    attempted(&s, &b);
    ran(&r, &["branch", "-m", "feat/t2", "feat/t2-final"]);
    ran(&r, &["branch", "feat/x", &of(&a)]);
    close(&s, &m, "feat/x");
    assert_eq!(stands(&s, &m), lacks(&r, "T-2", "feat/x"));
    merge(&integrate(&s, &r, "feat/y", "feat/x"), "feat/t2-final");
    close(&s, &m, "feat/y");
    assert_eq!(stands(&s, &m), ready());
}

#[test]
fn a_task_that_takes_an_earlier_one_back_is_missed() {
    let s = Store::temp();
    let r = checkout(&s, "app");
    let m = milestone(&s, &r);
    let a = done(&s, &m, &r);
    ran(&r, &["branch", "feat/x", &of(&a)]);
    ran(&r, &["checkout", "-q", "feat/x"]);
    let b = ticket(&s, "", "not after all", Some(m.id), &r);
    let tree = workdir(&s, &b).unwrap();
    ran(&tree, &["revert", "--no-edit", "HEAD"]);
    s.set_status(b.id, "done", None).unwrap();
    close(&s, &m, "feat/x");
    assert_eq!(stands(&s, &m), lacks(&r, "T-2", "feat/x"));
}

#[test]
fn an_older_state_of_a_commit_is_known_by_what_it_changes() {
    let s = Store::temp();
    let r = checkout(&s, "app");
    let m = milestone(&s, &r);
    let t = done(&s, &m, &r);
    let tree = workdir(&s, &t).unwrap();
    fs::write(format!("{tree}/logo.png"), [0u8, 1, 2]).unwrap();
    ran(&tree, &["add", "-A"]);
    ran(&tree, &["commit", "-q", "--amend", "--no-edit"]);
    let at = integrate(&s, &r, "feat/x", &of(&t));
    let amend = |bytes: &[u8]| {
        fs::write(format!("{tree}/logo.png"), bytes).unwrap();
        ran(&tree, &["commit", "-q", "-a", "--amend", "--no-edit"]);
    };
    // the picture is another one now; and it is the old one that is brought up to date later
    amend(&[0, 3, 4]);
    close(&s, &m, "feat/x");
    assert_eq!(stands(&s, &m), lacks(&r, "T-1", "feat/x"));
    commit(&r, "later.txt", "x", "later");
    push(&r);
    a_second_later();
    ran(&at, &["rebase", "-q", "origin/main"]);
    close(&s, &m, "feat/x");
    assert_eq!(stands(&s, &m), lacks(&r, "T-1", "feat/x"));
    // what was taken out is not to go along
    ran(&at, &["reset", "-q", "--hard", &of(&t)]);
    close(&s, &m, "feat/x");
    assert_eq!(stands(&s, &m), ready());
    ran(&tree, &["rm", "-q", "logo.png"]);
    ran(&tree, &["commit", "-q", "--amend", "--no-edit"]);
    assert_eq!(stands(&s, &m), lacks(&r, "T-1", "feat/x"));
}

#[test]
fn a_task_that_is_brought_up_to_date_is_not_missed() {
    let s = Store::temp();
    let r = checkout(&s, "app");
    let m = milestone(&s, &r);
    let a = done(&s, &m, &r);
    let at = integrate(&s, &r, "feat/x", &of(&a));
    ran(&r, &["checkout", "-q", "--detach", "feat/x"]);
    let b = done(&s, &m, &r);
    ran(&r, &["checkout", "-q", "main"]);
    commit(&r, "later.txt", "x", "later");
    push(&r);
    a_second_later();
    for t in [&a, &b] {
        ran(&workdir(&s, t).unwrap(), &["rebase", "-q", "origin/main"]);
    }
    pick(&at, &of(&b));
    close(&s, &m, "feat/x");
    assert_eq!(stands(&s, &m), ready());
}

#[test]
fn a_copy_whose_conflict_was_settled_counts_and_so_it_does_once_it_landed_with_a_merge() {
    let s = Store::temp();
    let r = checkout(&s, "app");
    commit(&r, "log.txt", &with("as it was"), "a log");
    push(&r);
    let m = milestone(&s, &r);
    let t = ticket(&s, "", "part", Some(m.id), &r);
    commit(&workdir(&s, &t).unwrap(), "log.txt", &with("the task's"), "part");
    s.set_status(t.id, "done", None).unwrap();
    commit(&r, "log.txt", &with("main's"), "main went on");
    push(&r);
    let at = integrate(&s, &r, "feat/x", "origin/main");
    a_second_later();
    assert!(!git(&at, &["cherry-pick", &of(&t)]).0);
    fs::write(format!("{at}/log.txt"), with("main's and the task's")).unwrap();
    ran(&at, &["add", "-A"]);
    ran(&at, &["-c", "core.editor=true", "cherry-pick", "--continue"]);
    close(&s, &m, "feat/x");
    assert_eq!(stands(&s, &m), ready());
    merge(&r, "feat/x");
    push(&r);
    assert_eq!(stands(&s, &m), (State::InMain, vec![]));
}

#[test]
fn what_the_owner_landed_in_the_meantime_holds_nothing() {
    let s = Store::temp();
    let r = checkout(&s, "app");
    commit(&r, "app.txt", &with("as it was"), "app");
    push(&r);
    ran(&r, &["checkout", "-q", "-b", "wip"]);
    commit(&r, "app.txt", &with("mine"), "mine");
    let m = milestone(&s, &r);
    commit(&r, "app.txt", &with("mine, better"), "mine, better");
    let t = done(&s, &m, &r);
    ran(&r, &["checkout", "-q", "main"]);
    squash(&r, "wip", "mine (#1)");
    push(&r);
    ran(&workdir(&s, &t).unwrap(), &["rebase", "-q", "--onto", "origin/main", "wip"]);
    // (it touches what the owner did as well)
    commit(&workdir(&s, &t).unwrap(), "app.txt", &(with("mine, better") + "one more line\n"), "one more line");
    ran(&r, &["branch", "feat/x", &of(&t)]);
    close(&s, &m, "feat/x");
    assert_eq!(stands(&s, &m), ready());
}

#[test]
fn what_landed_of_another_milestone_line_by_line_holds_nothing() {
    let s = Store::temp();
    let r = checkout(&s, "app");
    commit(&r, "app.txt", &with("as it was"), "app");
    push(&r);
    let (one, two) = (milestone(&s, &r), milestone(&s, &r));
    let a = ticket(&s, "", "part", Some(one.id), &r);
    for line in ["a first try", "a second one"] {
        commit(&workdir(&s, &a).unwrap(), "app.txt", &with(line), line);
    }
    squash(&r, &of(&a), "one (#1)");
    push(&r);
    let b = ticket(&s, "", "next", Some(two.id), &r);
    commit(&workdir(&s, &b).unwrap(), "app.txt", &(with("a second one") + "one more line\n"), "one more line");
    s.set_status(b.id, "done", None).unwrap();
    ran(&r, &["branch", "feat/two", &of(&b)]);
    close(&s, &two, "feat/two");
    assert_eq!(stands(&s, &two), ready());
}
