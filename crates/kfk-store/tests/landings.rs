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

#[test]
fn what_was_done_after_the_branch_was_put_on_record_is_named() {
    let task = |n: i64, status: &str, updated: f64, reviews: Option<i64>| Task { label: format!("T-{n}"), status: status.into(), updated, reviews, ..Default::default() };
    let l = landing(1, "/r", "b", "3f2");
    // one done before, one that is not done, and a review: none of them is work that is missing
    let mut below = vec![task(1, "done", 999.0, None), task(2, "todo", 1001.0, None), task(3, "done", 1001.0, Some(1))];
    assert_eq!(l.since_then(&below), "");
    below.extend((4..=5).map(|n| task(n, "done", 1001.0, None)));
    assert_eq!(l.since_then(&below), "; done or changed since: T-4, T-5");
    below.extend((6..=15).map(|n| task(n, "done", 1001.0, None)));
    assert_eq!(l.since_then(&below), "; done or changed since: T-4, T-5, T-6, T-7, T-8, T-9, T-10, T-11, T-12, T-13 and 2 more");
}
