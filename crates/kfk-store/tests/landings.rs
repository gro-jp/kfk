mod common;
use common::*;

fn landing(task: i64, repo: &str, branch: &str, sha: &str) -> Landing {
    Landing { task, repo: format!("{repo}/.git"), top: repo.into(), branch: branch.into(), sha: sha.into(), at: 1000.0 }
}

#[test]
fn a_milestone_has_one_branch_on_record_in_each_repository_and_its_history_says_which() {
    let s = temp();
    let (m, other) = (add(&s, "invoices", "milestone", None), add(&s, "tax", "milestone", None));
    assert_eq!(s.landings_of(m.id).unwrap(), vec![]);
    let (web, api) = (landing(m.id, "/code/web", "feat/currency", "3f2a91c0aa"), landing(m.id, "/code/api", "feat/currency-api", "88aa010b"));
    s.landing_put(&web).unwrap();
    s.landing_put(&api).unwrap();
    assert_eq!(s.landings_of(m.id).unwrap(), [api.clone(), web.clone()]);
    // the one of another commit, or of another branch, takes the place of the one there was
    let again = Landing { branch: "feat/money".into(), sha: "c0ffee1234".into(), at: 2000.0, ..web.clone() };
    s.landing_put(&again).unwrap();
    assert_eq!(s.landings_of(m.id).unwrap(), [api.clone(), again.clone()]);
    // what another milestone has on record is its own, in the same repository as well
    s.landing_put(&landing(other.id, "/code/web", "feat/tax", "1234567")).unwrap();
    s.landing_drop(&again).unwrap();
    assert_eq!((s.landings_of(m.id).unwrap(), s.landings_of(other.id).unwrap().len()), (vec![api], 1));
    let said: Vec<String> = s.events(Some(m.id), &["branch"], 9).unwrap().into_iter().map(|e| e.3).collect();
    assert_eq!(said, ["feat/currency at 3f2a91c in /code/web", "feat/currency-api at 88aa010 in /code/api", "feat/money at c0ffee1 in /code/web", "feat/money in /code/web taken off the record"]);
}

#[test]
fn a_commit_is_said_with_seven_letters() {
    assert_eq!((landing(1, "/r", "b", "3f2a91c0aa").commit(), landing(1, "/r", "b", "3f2").commit()), ("3f2a91c", "3f2"));
}

/// a ticket beneath another, that was done at `at`; by an attempt that passed then, or by hand
fn done(s: &Store, under: i64, repo: &str, at: f64, by_attempt: bool) -> Task {
    let t = s.add_task(&Task { title: "part".into(), class: "impl".into(), repo: repo.into(), parent: Some(under), ..Default::default() }).unwrap();
    if by_attempt {
        s.c.execute("insert into runs(task, attempt, slot, model, effort, status, started, ended) values(?1, 1, 1, 'm', 'e', 'pass', ?2, ?2)", (t, at)).unwrap();
    }
    s.c.execute("update tasks set status='done', updated=?2 where id=?1", (t, at)).unwrap();
    s.task(t).unwrap()
}

#[test]
fn what_was_done_after_the_branch_was_put_on_record_is_named_where_it_can_be_missing_there() {
    let s = temp();
    let m = s.add_task(&Task { title: "m".into(), kind: "milestone".into(), class: "impl".into(), ..Default::default() }).unwrap();
    let (web, api) = (landing(m, "/code/web", "feat/x", "3f2"), landing(m, "/code/api", "feat/x", "3f2"));
    s.landing_put(&web).unwrap();
    let since = |l: &Landing| s.since_then(l, &s.descendants(m).unwrap()).unwrap();
    let (before, after) = (web.at - 1.0, web.at + 1.0);
    // one done before, also where something of it was put right afterwards; one that is open; a review
    let early = done(&s, m, "/code/web", before, true);
    s.c.execute("update tasks set updated=?2 where id=?1", (early.id, after)).unwrap();
    let open = done(&s, m, "/code/web", after, false);
    s.set_status(open.id, "todo", None).unwrap();
    let review = done(&s, m, "/code/web", after, true);
    s.set_field(review.id, "reviews", &early.label).unwrap();
    // one under a task that was dropped, and one that was only closed then: its part was done before
    let dropped = done(&s, m, "/code/web", before, false);
    done(&s, dropped.id, "/code/web", after, true);
    s.c.execute("update tasks set status='cancelled' where id=?1", [dropped.id]).unwrap();
    let split = done(&s, m, "/code/web", after, false);
    done(&s, split.id, "/code/web", before, true);
    assert_eq!(since(&web), "");
    let late = done(&s, m, "/code/web/sub", after, true);
    let by_hand = done(&s, m, "/code/api", after, false);
    assert_eq!(since(&web), format!("; done since: {}, {}", late.label, by_hand.label));
    // (each where it worked, once the other repository has a branch on record as well)
    s.landing_put(&api).unwrap();
    assert_eq!((since(&web), since(&api)), (format!("; done since: {}", late.label), format!("; done since: {}", by_hand.label)));
    let more: Vec<String> = (0..11).map(|_| done(&s, m, "/code/api", after, false).label).collect();
    assert_eq!(since(&api), format!("; done since: {}, {} and 2 more", by_hand.label, more[..9].join(", ")));
}

#[test]
fn a_task_has_the_start_of_each_of_its_branches_on_record_and_the_last_one_of_a_name() {
    let s = temp();
    let (t, other) = (add(&s, "part", "", None), add(&s, "another", "", None));
    assert_eq!(s.starts_of(t.id).unwrap(), vec![]);
    let start = |branch: &str, sha: &str, at: f64| Start { task: t.id, repo: "/code/web/.git".into(), branch: branch.into(), sha: sha.into(), at };
    let (one, two, again) = (start("kfk/T1", "3f2a91c", 1.0), start("kfk/T1-2", "88aa010", 2.0), start("kfk/T1", "c0ffee1", 3.0));
    for b in [&two, &one, &Start { task: other.id, ..one.clone() }] {
        s.start_put(b).unwrap();
    }
    assert_eq!(s.starts_of(t.id).unwrap(), [one, two.clone()]);
    assert_eq!(s.started().unwrap(), [t.id, other.id].into());
    // (the branch was deleted, and made again)
    s.start_put(&again).unwrap();
    assert_eq!((s.starts_of(t.id).unwrap(), s.starts_of(other.id).unwrap().len()), (vec![two.clone(), again], 1));
    s.start_drop(t.id, "/code/web/.git", "kfk/T1").unwrap();
    s.start_drop(t.id, "/code/api/.git", "kfk/T1-2").unwrap();
    assert_eq!((s.starts_of(t.id).unwrap(), s.starts_of(other.id).unwrap().len()), (vec![two], 1));
}

#[test]
fn since_when_starts_are_noted_is_said_once_and_stays() {
    let s = temp();
    let since = s.starts_since().unwrap();
    assert!((kfk_util::now() - since).abs() < 60.0);
    std::thread::sleep(std::time::Duration::from_millis(20));
    assert_eq!(Store::open(&s.kh).unwrap().starts_since().unwrap(), since);
}
