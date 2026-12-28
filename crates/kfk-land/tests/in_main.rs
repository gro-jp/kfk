//! what is in main already, however it got there, and what is not though it looks so
mod common;
use common::*;

#[test]
fn a_squash_merge_counts_for_good_however_much_is_changed_after_it() {
    let s = Store::temp();
    let r = checkout(&s, "app");
    let m = milestone(&s, &r);
    let (a, b) = (done(&s, &m, &r), done(&s, &m, &r));
    let at = integrate(&s, &r, "feat/x", &of(&a));
    merge(&at, &of(&b));
    close(&s, &m, "feat/x");
    assert_eq!(stands(&s, &m), ready());
    squash(&r, "feat/x", "invoices (#7)");
    push(&r);
    assert_eq!(stands(&s, &m), (State::InMain, vec![]));
    (0..25).for_each(|n| commit(&r, "T-1.txt", &format!("{n}"), &format!("later {n}")));
    push(&r);
    assert_eq!(stands(&s, &m), (State::InMain, vec![]));
    assert_eq!(said(&all(&s)), format!("{r} -> acme/app (main as fetched 0s ago)\n  in main    M-1\n{YOURS}"));
}

#[test]
fn a_rebase_merge_counts_too_with_its_first_file_changed_since() {
    let s = Store::temp();
    let r = checkout(&s, "app");
    let m = milestone(&s, &r);
    let t = done(&s, &m, &r);
    let tree = workdir(&s, &t).unwrap();
    commit(&tree, "u.txt", "x", "second");
    commit(&tree, "v.txt", "x", "third");
    ran(&r, &["branch", "feat/x", &of(&t)]);
    close(&s, &m, "feat/x");
    commit(&r, "main.txt", "x", "main goes on");
    ran(&r, &["cherry-pick", &format!("main~1..{}", of(&t))]);
    commit(&r, "T-1.txt", "changed since", "later");
    push(&r);
    assert_eq!(stands(&s, &m), (State::InMain, vec![]));
}

#[test]
fn another_change_of_the_same_lines_is_a_conflict() {
    let s = Store::temp();
    let r = checkout(&s, "app");
    let m = milestone(&s, &r);
    let t = done(&s, &m, &r);
    ran(&r, &["branch", "feat/x", &of(&t)]);
    close(&s, &m, "feat/x");
    commit(&r, "T-1.txt", "something else", "in the way");
    push(&r);
    assert_eq!(stands(&s, &m), (State::Ready, vec!["it does not merge into main as it is: there are conflicts".into()]));
    assert!(one(&s, &m).repos[0].rows[0].conflicts);
}

/// The record alone does not say that the work landed: the milestone has to be done, and its tasks' work to be there.
#[test]
fn an_empty_branch_or_one_that_lacks_a_task_has_not_landed() {
    let s = Store::temp();
    let r = checkout(&s, "app");
    let m = milestone(&s, &r);
    let (a, b) = (done(&s, &m, &r), done(&s, &m, &r));
    ran(&r, &["branch", "feat/x", "main"]);
    branch_on_record(&s, &m, "feat/x", None).unwrap();
    assert_eq!(stands(&s, &m), (State::NotYet, vec!["its own check has not passed: kfk task done M-1".into(), "nothing of what is on record is left to land: it is in main".into()]));
    s.set_status(m.id, "done", None).unwrap();
    let lacks = |tasks: &str| held(&format!("the work of {tasks} is neither on it nor in main: merge it, then kfk task branch M-1 feat/x --repo {r}"));
    assert_eq!(stands(&s, &m), lacks("T-1, T-2"));
    ran(&r, &["branch", "-f", "feat/x", &of(&a)]);
    close(&s, &m, "feat/x");
    assert_eq!(stands(&s, &m), lacks("T-2"));
    // the one is in main by a merge there, and the other by a squash onto the branch that was changed after it
    let at = format!("{}/x", s.kh);
    ran(&r, &["worktree", "add", "-q", &at, "feat/x"]);
    squash(&at, &of(&b), "two");
    commit(&at, "T-2.txt", "put right", "after the squash");
    close(&s, &m, "feat/x");
    assert_eq!(stands(&s, &m), ready());
    // one that was picked onto it is on it
    let c = done(&s, &m, &r);
    ran(&at, &["cherry-pick", &of(&c)]);
    close(&s, &m, "feat/x");
    assert_eq!(stands(&s, &m), ready());
}

#[test]
fn a_milestone_that_starts_from_another_branch_of_origin_lands_there() {
    let s = Store::temp();
    let r = checkout(&s, "app");
    ran(&r, &["push", "-q", "origin", "main:release/2"]);
    let m = milestone(&s, &r);
    s.set_field(m.id, "base", "origin/release/2").unwrap();
    let t = done(&s, &m, &r);
    ran(&r, &["branch", "feat/x", &of(&t)]);
    close(&s, &s.task(m.id).unwrap(), "feat/x");
    let sha = short(&r, "feat/x");
    assert!(said(&all(&s)).contains(&format!("\n  ready      M-1  feat/x at {sha}, 1 commit -> release/2 | invoices\n")));
    ran(&r, &["push", "-q", "origin", "feat/x:release/2"]);
    assert_eq!(stands(&s, &m).0, State::InMain);
    assert!(said(&all(&s)).contains("\n  in release/2  M-1\n"));
}

#[test]
fn a_squash_counts_where_main_had_renamed_the_file_and_changed_it_since() {
    let s = Store::temp();
    let r = checkout(&s, "app");
    let lines = |one: &str| (0..20).map(|n| if n == 9 { format!("{one}\n") } else { format!("line {n}\n") }).collect::<String>();
    commit(&r, "app.py", &lines("a"), "app");
    push(&r);
    let m = milestone(&s, &r);
    let t = ticket(&s, "", "part", Some(m.id), &r);
    commit(&workdir(&s, &t).unwrap(), "app.py", &lines("b"), "put right");
    s.set_status(t.id, "done", None).unwrap();
    ran(&r, &["branch", "feat/x", &of(&t)]);
    close(&s, &m, "feat/x");
    ran(&r, &["mv", "app.py", "moved.py"]);
    ran(&r, &["commit", "-q", "-m", "moved"]);
    squash(&r, "feat/x", "put right (#2)");
    commit(&r, "moved.py", &lines("c"), "later");
    push(&r);
    assert_eq!(stands(&s, &m), (State::InMain, vec![]));
}

#[test]
fn a_squash_counts_where_main_renamed_one_of_its_files_after_it() {
    let s = Store::temp();
    let r = checkout(&s, "app");
    let lines = |one: &str| (0..20).map(|n| if n == 9 { format!("{one}\n") } else { format!("line {n}\n") }).collect::<String>();
    commit(&r, "app.py", &lines("a"), "app");
    push(&r);
    let m = milestone(&s, &r);
    let t = ticket(&s, "", "part", Some(m.id), &r);
    let at = workdir(&s, &t).unwrap();
    commit(&at, "app.py", &lines("b"), "put right");
    commit(&at, "other.py", "x", "and another file");
    commit(&at, "TODO", "x", "for a moment");
    ran(&at, &["rm", "-q", "TODO"]);
    ran(&at, &["commit", "-q", "-m", "no more"]);
    commit(&r, "notes.md", "x", "main goes on");
    push(&r);
    merge(&at, "main");
    s.set_status(t.id, "done", None).unwrap();
    ran(&r, &["branch", "feat/x", &of(&t)]);
    close(&s, &m, "feat/x");
    squash(&r, "feat/x", "put right (#2)");
    (0..3).for_each(|n| commit(&r, "other.py", &format!("{n}"), "goes on"));
    // (what a merge of main brought to the branch, and what the branch took back, is no file of the work)
    ["notes.md", "TODO"].iter().for_each(|f| commit(&r, f, "once more", "main alone"));
    // (git says from now on that the merge would change `moved.py`, which nothing did when the work landed)
    ran(&r, &["mv", "app.py", "moved.py"]);
    ran(&r, &["commit", "-q", "-m", "moved"]);
    commit(&r, "moved.py", &lines("c"), "later");
    push(&r);
    assert_eq!(stands(&s, &m), (State::InMain, vec![]));
}

#[test]
fn a_squash_counts_where_git_makes_up_the_name_of_what_is_left() {
    let s = Store::temp();
    let r = checkout(&s, "app");
    fs::create_dir_all(format!("{r}/lib")).unwrap();
    ["lib/a.py", "lib/b.py", "lib/c.py"].iter().for_each(|f| commit(&r, f, f, "lib"));
    push(&r);
    let m = milestone(&s, &r);
    let t = ticket(&s, "", "part", Some(m.id), &r);
    let at = workdir(&s, &t).unwrap();
    commit(&at, "lib/a.py", "changed", "one that was there");
    commit(&at, "lib/extra.py", "extra", "and a new one");
    commit(&at, "rules", "a file", "and one beside them");
    s.set_status(t.id, "done", None).unwrap();
    ran(&r, &["branch", "feat/x", &of(&t)]);
    close(&s, &m, "feat/x");
    squash(&r, "feat/x", "extra (#3)");
    // (it would add `src/extra.py` now, and a `rules~<commit>`: main never had either)
    ran(&r, &["rm", "-q", "lib/extra.py", "rules"]);
    fs::create_dir_all(format!("{r}/rules")).unwrap();
    commit(&r, "rules/one", "x", "a directory of that name");
    ran(&r, &["mv", "lib", "src"]);
    ran(&r, &["commit", "-q", "-m", "moved"]);
    push(&r);
    assert_eq!(stands(&s, &m), (State::InMain, vec![]));
}

#[test]
fn work_that_landed_in_parts_is_for_a_person_to_look_at() {
    let s = Store::temp();
    let r = checkout(&s, "app");
    let m = milestone(&s, &r);
    let (a, b) = (done(&s, &m, &r), done(&s, &m, &r));
    let at = integrate(&s, &r, "feat/x", &of(&a));
    merge(&at, &of(&b));
    close(&s, &m, "feat/x");
    squash(&r, &of(&a), "one part");
    commit(&r, "T-1.txt", "changed since", "later");
    squash(&r, &of(&b), "the other part");
    push(&r);
    let (state, notes) = stands(&s, &m);
    assert_eq!((state, notes[0].as_str()), (State::Held, "every part of it is in main by itself: look whether anything is left to land"));
}

#[test]
fn what_is_begun_on_work_that_landed_since_is_not_held_for_it() {
    let s = Store::temp();
    let r = checkout(&s, "app");
    let (one, two) = (milestone(&s, &r), milestone(&s, &r));
    let a = done(&s, &one, &r);
    let tree = workdir(&s, &a).unwrap();
    commit(&tree, "T-1.txt", "put right", "the same line again");
    let b = ticket(&s, "", "next", Some(two.id), &r);
    s.set_field(b.id, "base", &of(&a)).unwrap();
    let b = s.task(b.id).unwrap();
    commit(&workdir(&s, &b).unwrap(), "next.txt", "x", "next");
    s.set_status(b.id, "done", None).unwrap();
    ran(&r, &["branch", "feat/two", &of(&b)]);
    close(&s, &two, "feat/two");
    assert_eq!(stands(&s, &two), held("work of M-1 on it, which is not to land yet: T-1"));
    squash(&r, &of(&a), "one (#1)");
    push(&r);
    assert_eq!(stands(&s, &two), ready());
}

#[test]
fn what_takes_back_a_merge_did_not_land_with_it() {
    let s = Store::temp();
    let r = checkout(&s, "app");
    ran(&r, &["checkout", "-q", "-b", "page"]);
    commit(&r, "page.txt", "x", "a page");
    ran(&r, &["checkout", "-q", "main"]);
    merge(&r, "page");
    push(&r);
    ran(&r, &["checkout", "-q", "page"]);
    let m = milestone(&s, &r);
    let t = ticket(&s, "", "no page after all", Some(m.id), &r);
    ran(&workdir(&s, &t).unwrap(), &["revert", "--no-edit", "HEAD"]);
    s.set_status(t.id, "done", None).unwrap();
    ran(&r, &["branch", "feat/x", &of(&t)]);
    close(&s, &m, "feat/x");
    assert_eq!(stands(&s, &m), ready());
    s.landings().unwrap();
    branch_on_record(&s, &m, "", None).unwrap();
    assert_eq!(all(&s).unrecorded.len(), 1);
}

#[test]
fn a_squash_is_found_among_very_many_commits_of_the_same_files() {
    let s = Store::temp();
    let r = checkout(&s, "app");
    let lines = |a: &str, z: &str| format!("{a}\n{}{z}\n", "between\n".repeat(9));
    commit(&r, "beta.txt", &lines("a", "z"), "beta");
    commit(&r, "log.txt", "0\n", "a log");
    push(&r);
    let (on, beside) = (milestone(&s, &r), milestone(&s, &r));
    // (one begins on the main line, and one at a branch that main takes by a merge)
    ran(&r, &["checkout", "-q", "-b", "page"]);
    commit(&r, "page.txt", "x", "a page");
    let tasks: Vec<Task> = [(&on, "main", "beta.txt", lines("a", "the task's")), (&beside, "page", "other.txt", "x".to_string())].into_iter().map(|(m, from, file, text)| {
        ran(&r, &["checkout", "-q", from]);
        let t = ticket(&s, "", "part", Some(m.id), &r);
        let tree = workdir(&s, &t).unwrap();
        fs::write(format!("{tree}/log.txt"), format!("{}0\n{}", if file == "beta.txt" { "" } else { "top\n" }, if file == "beta.txt" { "end\n" } else { "" })).unwrap();
        commit(&tree, file, &text, "part");
        s.set_status(t.id, "done", None).unwrap();
        ran(&r, &["branch", &format!("feat/{}", m.label), &of(&t)]);
        close(&s, m, &format!("feat/{}", m.label));
        t
    }).collect();
    ran(&r, &["checkout", "-q", "main"]);
    merge(&r, "page");
    commit(&r, "beta.txt", &lines("another", "z"), "beta went on");
    let many = |name: &str| {
        let feed: String = (0..510).map(|n| format!("commit refs/heads/main\ncommitter t <t@t> {} +0000\ndata 1\nc\n{}M 100644 inline notes.txt\ndata <<E\n{name} {n}\nE\n\n", 1700000000 + n, if n == 0 { "from refs/heads/main^0\n" } else { "" })).collect();
        let f = format!("{}/feed", s.kh);
        fs::write(&f, feed.replace("notes.txt", name)).unwrap();
        assert!(std::process::Command::new("git").args(["-C", &r, "fast-import", "--quiet", "--force"]).stdin(fs::File::open(&f).unwrap()).status().unwrap().success());
        ran(&r, &["reset", "-q", "--hard", "main"]);
    };
    // (they change what the tasks change as well: a file of its own for each line, so that the squash fits)
    many("notes.txt");
    for t in &tasks {
        squash(&r, &of(t), "all of it");
    }
    commit(&r, "beta.txt", &lines("another", "changed since"), "beta went on again");
    commit(&r, "other.txt", "changed since", "so did the other");
    many("log.txt");
    push(&r);
    assert_eq!((stands(&s, &on), stands(&s, &beside)), ((State::InMain, vec![]), (State::InMain, vec![])));
}

#[test]
fn what_takes_back_a_merge_did_not_land_before_it_either() {
    let s = Store::temp();
    let r = checkout(&s, "app");
    let lines = |banner: &str, foot: &str| format!("{banner}\n{}{foot}\n", "between\n".repeat(9));
    commit(&r, "app.txt", &lines("no banner", "2025"), "app");
    push(&r);
    ran(&r, &["checkout", "-q", "-b", "banner"]);
    commit(&r, "app.txt", &lines("a banner", "2025"), "a banner");
    ran(&r, &["checkout", "-q", "main"]);
    commit(&r, "app.txt", &lines("no banner", "2026"), "foot of 2026");
    merge(&r, "banner");
    push(&r);
    ran(&r, &["checkout", "-q", "banner"]);
    let m = milestone(&s, &r);
    let t = ticket(&s, "", "no banner after all", Some(m.id), &r);
    ran(&workdir(&s, &t).unwrap(), &["revert", "--no-edit", "HEAD"]);
    s.set_status(t.id, "done", None).unwrap();
    ran(&r, &["branch", "feat/x", &of(&t)]);
    close(&s, &m, "feat/x");
    assert_eq!(stands(&s, &m), ready());
}

#[test]
fn a_squash_is_found_whose_files_went_on_one_after_the_other() {
    let s = Store::temp();
    let r = checkout(&s, "app");
    let lines = |a: &str, z: &str| format!("{a}\n{}{z}\n", "between\n".repeat(9));
    commit(&r, "one.txt", &lines("a", "z"), "one");
    commit(&r, "two.txt", &lines("a", "z"), "two");
    push(&r);
    let m = milestone(&s, &r);
    let t = ticket(&s, "", "part", Some(m.id), &r);
    let tree = workdir(&s, &t).unwrap();
    fs::write(format!("{tree}/one.txt"), lines("the task's", "z")).unwrap();
    commit(&tree, "two.txt", &lines("the task's", "z"), "part");
    s.set_status(t.id, "done", None).unwrap();
    ran(&r, &["branch", "feat/x", &of(&t)]);
    close(&s, &m, "feat/x");
    squash(&r, "feat/x", "part (#1)");
    commit(&r, "two.txt", &lines("changed since", "z"), "two went on");
    commit(&r, "one.txt", &lines("the task's", "changed since"), "one went on");
    commit(&r, "two.txt", &lines("changed since", "and again"), "two as well");
    commit(&r, "one.txt", &lines("changed since", "changed since"), "and all of it");
    push(&r);
    assert_eq!(stands(&s, &m), (State::InMain, vec![]));
}
