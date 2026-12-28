//! work that is on a branch, or is not, though its commits do not show it
mod common;
use common::*;

#[test]
fn a_squash_brings_what_the_task_began_on_also_where_the_task_went_on_with_it() {
    let s = Store::temp();
    let r = checkout(&s, "app");
    private(&r, "key=secret\nretries=1\n");
    let m = milestone(&s, &r);
    let t = ticket(&s, "", "part", Some(m.id), &r);
    commit(&workdir(&s, &t).unwrap(), "own.txt", "key=secret\nretries=5\n", "retry more");
    s.set_status(t.id, "done", None).unwrap();
    attempted(&s, &t);
    let at = integrate(&s, &r, "feat/x", "origin/main");
    squash(&at, &of(&t), "all of it");
    close(&s, &m, "feat/x");
    assert_eq!(stands(&s, &m), nobody(&r, &["wip"]));
    // without the task's branch there is no telling: that holds it too
    ran(&r, &["worktree", "remove", &workdir(&s, &t).unwrap()]);
    ran(&r, &["branch", "-q", "-D", &of(&t)]);
    assert_eq!(stands(&s, &m), held("the branch of T-1 is gone, so what else a squash of it brought cannot be told"));
}

#[test]
fn a_task_that_makes_one_commit_of_its_branch_hides_nothing() {
    let s = Store::temp();
    let r = checkout(&s, "app");
    private(&r, "x");
    let m = milestone(&s, &r);
    let t = done(&s, &m, &r);
    let tree = workdir(&s, &t).unwrap();
    ran(&tree, &["reset", "-q", "--soft", "origin/main"]);
    ran(&tree, &["commit", "-q", "-m", "all of it"]);
    ran(&r, &["branch", "feat/x", &of(&t)]);
    close(&s, &m, "feat/x");
    assert_eq!(stands(&s, &m), nobody(&r, &["wip"]));
}

#[test]
fn a_commit_that_an_agent_takes_over_stays_its_makers() {
    let s = Store::temp();
    let r = checkout(&s, "app");
    ran(&r, &["checkout", "-q", "-b", "wip"]);
    fs::write(format!("{r}/own.txt"), "x").unwrap();
    ran(&r, &["add", "-A"]);
    let old = std::process::Command::new("git").args(["-C", &r, "commit", "-q", "-m", "the owner's"]).env("GIT_AUTHOR_DATE", "2020-01-01T00:00:00Z").env("GIT_COMMITTER_DATE", "2020-01-01T00:00:00Z").status().unwrap();
    assert!(old.success());
    ran(&r, &["checkout", "-q", "main"]);
    let (am, again, copied) = (milestone(&s, &r), milestone(&s, &r), milestone(&s, &r));
    let patch = format!("{}/patch", s.kh);
    fs::write(&patch, ran(&r, &["format-patch", "-1", "--stdout", "wip"]) + "\n").unwrap();
    for (m, how) in [(&am, vec!["am", "-q", &patch]), (&again, vec!["cherry-pick", "-n", "wip"])] {
        let t = done(&s, m, &r);
        let tree = workdir(&s, &t).unwrap();
        ran(&tree, &how);
        if how[0] == "cherry-pick" {
            ran(&tree, &["commit", "-q", "-C", "wip"]);
        }
        let branch = format!("feat/{}", m.label);
        ran(&r, &["branch", &branch, &of(&t)]);
        close(&s, m, &branch);
        assert_eq!(stands(&s, m), nobody(&r, &[&branch]));
    }
    // a branch that is copied has the log of the other one, and is not where that was made (nor was it amended there)
    ran(&r, &["checkout", "-q", "wip"]);
    ran(&r, &["commit", "-q", "--amend", "-m", "the owner's, better"]);
    ran(&r, &["checkout", "-q", "main"]);
    let t = done(&s, &copied, &r);
    ran(&r, &["branch", "-c", "wip", "feat/copied"]);
    let at = format!("{}/copied", s.kh);
    ran(&r, &["worktree", "add", "-q", &at, "feat/copied"]);
    ran(&at, &["cherry-pick", &of(&t)]);
    close(&s, &copied, "feat/copied");
    assert_eq!(stands(&s, &copied), nobody(&r, &["wip"]));
}

#[test]
fn a_squash_of_anothers_unfinished_task_is_seen_and_of_a_dropped_one() {
    let s = Store::temp();
    let r = checkout(&s, "app");
    let (one, two) = (milestone(&s, &r), milestone(&s, &r));
    let (a, b, dropped) = (done(&s, &one, &r), done(&s, &two, &r), done(&s, &two, &r));
    s.set_status(a.id, "todo", None).unwrap();
    s.set_status(dropped.id, "cancelled", None).unwrap();
    let at = integrate(&s, &r, "feat/two", "origin/main");
    squash(&at, &of(&b), "two");
    close(&s, &two, "feat/two");
    assert_eq!(stands(&s, &two), ready());
    squash(&at, &of(&a), "and one more");
    close(&s, &two, "feat/two");
    assert_eq!(stands(&s, &two), held("work of M-1 on it, which is not to land yet: T-1"));
}

#[test]
fn work_that_was_amended_after_it_was_merged_is_not_there_as_it_is_now() {
    let s = Store::temp();
    let r = checkout(&s, "app");
    let (one, two) = (milestone(&s, &r), milestone(&s, &r));
    let (a, b) = (done(&s, &one, &r), done(&s, &two, &r));
    ran(&r, &["branch", "feat/one", &of(&a)]);
    let at = integrate(&s, &r, "feat/two", &of(&b));
    merge(&at, "feat/one");
    close(&s, &one, "feat/one");
    close(&s, &two, "feat/two");
    let tree = workdir(&s, &a).unwrap();
    fs::write(format!("{tree}/T-1.txt"), "put right").unwrap();
    a_second_later();
    ran(&tree, &["commit", "-q", "-a", "--amend", "--no-edit"]);
    assert_eq!(stands(&s, &one), lacks(&r, "T-1", "feat/one"));
    // it is taken over: what the second has of it is an older state
    ran(&r, &["branch", "-q", "-f", "feat/one", &of(&a)]);
    close(&s, &one, "feat/one");
    assert_eq!(stands(&s, &one), ready());
    assert_eq!(stands(&s, &two), held("work on it that M-1 does not land as it is here: T-1"));
}

#[test]
fn an_agent_that_words_its_commit_better_made_it_all_the_same() {
    let s = Store::temp();
    let r = checkout(&s, "app");
    let m = milestone(&s, &r);
    let (a, b) = (done(&s, &m, &r), done(&s, &m, &r));
    // on the branch it is integrated on, and on none at all
    let at = integrate(&s, &r, "feat/x", &of(&a));
    ran(&at, &["commit", "-q", "--amend", "-m", "worded better"]);
    let tree = workdir(&s, &b).unwrap();
    ran(&tree, &["checkout", "-q", "--detach"]);
    commit(&tree, "more.txt", "x", "on no branch");
    let sha = ran(&tree, &["rev-parse", "HEAD"]);
    s.set_status(b.id, "done", Some(&format!("commit {sha}, check passed on attempt 1"))).unwrap();
    close(&s, &m, "feat/x");
    assert_eq!(stands(&s, &m), lacks(&r, "T-2", "feat/x"));
    merge(&at, &sha);
    close(&s, &m, "feat/x");
    assert_eq!(stands(&s, &m), ready());
}

#[test]
fn work_that_no_log_knows_is_missed_and_listed_all_the_same() {
    let s = Store::temp();
    let r = checkout(&s, "app");
    let (one, two) = (milestone(&s, &r), milestone(&s, &r));
    let (a, b) = (done(&s, &one, &r), done(&s, &two, &r));
    let _ = (a, b);
    ran(&r, &["branch", "feat/x", "main"]);
    close(&s, &one, "feat/x");
    s.set_status(two.id, "done", None).unwrap();
    ran(&r, &["reflog", "expire", "--expire=now", "--all"]);
    assert_eq!(stands(&s, &one), lacks(&r, "T-1", "feat/x"));
    assert_eq!(all(&s).unrecorded.iter().map(|u| u.milestone.as_str()).collect::<Vec<_>>(), ["M-2"]);
}

#[test]
fn what_is_missing_is_not_to_be_merged_with_what_the_owner_did() {
    let s = Store::temp();
    let r = checkout(&s, "app");
    private(&r, "x");
    let m = milestone(&s, &r);
    let t = done(&s, &m, &r);
    ran(&r, &["branch", "feat/x", "origin/main"]);
    close(&s, &m, "feat/x");
    let own = ran(&r, &["log", "-1", "--format=%h %s", "wip"]);
    assert_eq!(stands(&s, &m), held(&format!("the work of T-1 is neither on it nor in main: its branch also has what none of its tasks made ({own}), so take over the rest alone, then kfk task branch M-1 feat/x --repo {r}")));
    let _ = t;
}

#[test]
fn work_that_lands_on_another_branch_does_not_go_along_to_main() {
    let s = Store::temp();
    let r = checkout(&s, "app");
    ran(&r, &["push", "-q", "origin", "main:next"]);
    let (one, two) = (milestone(&s, &r), milestone(&s, &r));
    s.set_field(one.id, "base", "origin/next").unwrap();
    let (a, b) = (done(&s, &one, &r), done(&s, &two, &r));
    ran(&r, &["branch", "feat/one", &of(&a)]);
    let at = integrate(&s, &r, "feat/two", &of(&b));
    merge(&at, "feat/one");
    close(&s, &s.task(one.id).unwrap(), "feat/one");
    close(&s, &two, "feat/two");
    assert_eq!((stands(&s, &one), stands(&s, &two)), (ready(), held("work of M-1 on it, which lands on next: T-1")));
}

#[test]
fn a_branch_that_a_result_names_is_the_tasks_in_its_repository_and_no_main_branch_is() {
    let s = Store::temp();
    let (r, other) = (checkout(&s, "app"), checkout(&s, "other"));
    let (m, elsewhere) = (milestone(&s, &r), milestone(&s, &other));
    let t = done(&s, &m, &r);
    for (at, name) in [(&other, "main"), (&r, "spike")] {
        let x = ticket(&s, "", "x", Some(if *at == r { m.id } else { elsewhere.id }), at);
        s.set_status(x.id, "done", Some(&format!("branch {name}, check passed on attempt 1"))).unwrap();
    }
    ran(&other, &["checkout", "-q", "-b", "spike"]);
    commit(&other, "own.txt", "x", "the owner's, in the other one");
    let u = done(&s, &elsewhere, &other);
    ran(&other, &["branch", "feat/y", &of(&u)]);
    close(&s, &elsewhere, "feat/y");
    assert_eq!(stands(&s, &elsewhere), nobody(&other, &["spike"]));
    commit(&r, "own.txt", "x", "the owner's, on main");
    let at = integrate(&s, &r, "feat/x", "main");
    merge(&at, &of(&t));
    close(&s, &m, "feat/x");
    assert_eq!(stands(&s, &m), nobody(&r, &["main"]));
}

#[test]
fn a_task_whose_directory_is_gone_is_looked_for_by_its_branch_and_a_base_is_not_guessed() {
    let s = Store::temp();
    let r = checkout(&s, "app");
    let linked = integrate(&s, &r, "linked", "main");
    let m = milestone(&s, &r);
    let (a, b) = (done(&s, &m, &r), done(&s, &m, &linked));
    ran(&r, &["branch", "feat/x", &of(&a)]);
    close(&s, &m, "feat/x");
    ran(&r, &["worktree", "remove", &linked]);
    assert_eq!(stands(&s, &m), lacks(&r, "T-2", "feat/x"));
    let _ = b;
    s.c.execute("update tasks set repo=?1, base='origin/next' where id=?2", (&linked, m.id)).unwrap();
    assert_eq!(stands(&s, &m), held(&format!("where it lands cannot be told: {linked} is not there")));
}

#[test]
fn a_history_of_its_own_is_said_in_its_row_and_the_others_are_listed() {
    let s = Store::temp();
    let r = checkout(&s, "app");
    let (one, two) = (milestone(&s, &r), milestone(&s, &r));
    let (a, b) = (done(&s, &one, &r), done(&s, &two, &r));
    let tree = workdir(&s, &a).unwrap();
    ran(&tree, &["checkout", "-q", "--orphan", "pages"]);
    commit(&tree, "page", "x", "a history of its own");
    s.set_status(a.id, "done", Some("branch pages, check passed on attempt 1")).unwrap();
    let at = integrate(&s, &r, "feat/two", &of(&b));
    // (beside a branch it is nothing to it, also with a file of the same name)
    commit(&at, "page", "another", "a page here too");
    close(&s, &two, "feat/two");
    assert_eq!(stands(&s, &two), ready());
    ran(&at, &["rm", "-q", "page"]);
    ran(&at, &["commit", "-q", "-m", "and not"]);
    ran(&at, &["merge", "-q", "--no-edit", "--allow-unrelated-histories", "pages"]);
    close(&s, &two, "feat/two");
    assert_eq!(stands(&s, &two), held("work of M-1 on it, which is not to land yet: T-1"));
    // on record by itself it does not merge as it is, which git would refuse
    close(&s, &one, "pages");
    assert_eq!(stands(&s, &one), (State::Ready, vec!["it does not merge into main as it is: there are conflicts".into()]));
}

#[test]
fn a_file_that_only_the_owner_made_came_with_the_owner_though_it_was_changed_since() {
    let s = Store::temp();
    let r = checkout(&s, "app");
    private(&r, "key=secret\n");
    let m = milestone(&s, &r);
    let t = ticket(&s, "", "part", Some(m.id), &r);
    let tree = workdir(&s, &t).unwrap();
    fs::write(format!("{tree}/own.txt"), "key=secret\nretries=5\n").unwrap();
    ran(&tree, &["reset", "-q", "--soft", "origin/main"]);
    commit(&tree, "part.txt", "x", "all of it");
    s.set_status(t.id, "done", None).unwrap();
    ran(&r, &["branch", "feat/x", &of(&t)]);
    close(&s, &m, "feat/x");
    assert_eq!(stands(&s, &m), nobody(&r, &["wip"]));
}

#[test]
fn a_squash_of_a_commit_that_is_on_no_branch_is_looked_at_as_well() {
    let s = Store::temp();
    let r = checkout(&s, "app");
    private(&r, "x");
    let m = milestone(&s, &r);
    let t = done(&s, &m, &r);
    let sha = ran(&r, &["rev-parse", &of(&t)]);
    s.set_status(t.id, "done", Some(&format!("commit {sha}, check passed on attempt 1"))).unwrap();
    let at = integrate(&s, &r, "feat/x", "origin/main");
    squash(&at, &sha, "all of it");
    close(&s, &m, "feat/x");
    ran(&r, &["worktree", "remove", &workdir(&s, &t).unwrap()]);
    ran(&r, &["branch", "-q", "-D", &of(&t)]);
    // (nor is there a log that says whose the task's own commit is)
    assert_eq!(stands(&s, &m), nobody(&r, &["wip", &sha]));
}

#[test]
fn anothers_unfinished_task_that_goes_on_is_on_it_as_it_was() {
    let s = Store::temp();
    let r = checkout(&s, "app");
    let (one, two) = (milestone(&s, &r), milestone(&s, &r));
    let (a, b) = (done(&s, &one, &r), done(&s, &two, &r));
    s.set_status(a.id, "todo", None).unwrap();
    let at = integrate(&s, &r, "feat/two", &of(&b));
    squash(&at, &of(&a), "and one more");
    close(&s, &two, "feat/two");
    let why = held("work of M-1 on it, which is not to land yet: T-1");
    assert_eq!(stands(&s, &two), why);
    a_second_later();
    commit(&workdir(&s, &a).unwrap(), "T-1.txt", "further", "it goes on");
    assert_eq!(stands(&s, &two), why);
}

#[test]
fn a_commit_that_is_worded_anew_in_a_rebase_is_not_its_neighbours_makers() {
    let s = Store::temp();
    let r = checkout(&s, "app");
    private(&r, "x");
    ran(&r, &["checkout", "-q", "main"]);
    let m = milestone(&s, &r);
    let t = done(&s, &m, &r);
    let tree = workdir(&s, &t).unwrap();
    pick(&tree, "wip");
    let rebase = "GIT_SEQUENCE_EDITOR=\"sed -i.b 's/^pick/reword/'\" GIT_EDITOR=\"sed -i.b '1s/^/feat: /'\" git rebase -q -i origin/main";
    assert!(std::process::Command::new("sh").args(["-c", rebase]).current_dir(&tree).status().unwrap().success());
    assert_eq!(ran(&tree, &["log", "-2", "--format=%s"]), "feat: the owner's, not sent\nfeat: work of T-1");
    ran(&r, &["branch", "feat/x", &of(&t)]);
    close(&s, &m, "feat/x");
    // (as it is on it, and as it was: one of the two copies of that)
    let (state, notes) = stands(&s, &m);
    let words = notes[0].split(", ").flat_map(|n| n.split(' ').filter(|w| w.len() != 7 || !w.chars().all(|c| c.is_ascii_hexdigit()))).collect::<Vec<_>>().join(" ");
    assert_eq!((state, words.as_str(), notes.len()), (State::Held, "2 commits on it that none of its tasks made: feat: the owner's not sent the owner's not sent", 1));
}

#[test]
fn what_undoes_itself_did_not_land() {
    let s = Store::temp();
    let r = checkout(&s, "app");
    let (one, two) = (milestone(&s, &r), milestone(&s, &r));
    let a = done(&s, &one, &r);
    ran(&workdir(&s, &a).unwrap(), &["rm", "-q", "T-1.txt"]);
    ran(&workdir(&s, &a).unwrap(), &["commit", "-q", "-m", "and out again"]);
    ran(&r, &["checkout", "-q", "--detach", &of(&a)]);
    let b = done(&s, &two, &r);
    ran(&r, &["branch", "feat/two", &of(&b)]);
    close(&s, &two, "feat/two");
    assert_eq!(stands(&s, &two), held("work of M-1 on it, which is not to land yet: T-1"));
}

#[test]
fn a_branch_that_a_result_names_is_the_tasks_as_long_as_an_agent_worked_on_it() {
    let s = Store::temp();
    let r = checkout(&s, "app");
    let m = milestone(&s, &r);
    let t = ticket(&s, "", "part", Some(m.id), &r);
    let tree = workdir(&s, &t).unwrap();
    ran(&tree, &["checkout", "-q", "-b", "spike/auth"]);
    commit(&tree, "part.txt", "x", "part");
    s.set_status(t.id, "done", Some("branch spike/auth, check passed on attempt 1")).unwrap();
    attempted(&s, &t);
    ran(&r, &["worktree", "remove", &tree]);
    ran(&r, &["branch", "feat/x", "spike/auth"]);
    close(&s, &m, "feat/x");
    assert_eq!(stands(&s, &m), ready());
    // the owner goes on there
    a_second_later();
    a_second_later();
    ran(&r, &["checkout", "-q", "spike/auth"]);
    commit(&r, "own.txt", "x", "the owner's, later");
    ran(&r, &["branch", "-q", "-f", "feat/x", "spike/auth"]);
    close(&s, &m, "feat/x");
    assert_eq!(stands(&s, &m), nobody(&r, &["spike/auth"]));
}
