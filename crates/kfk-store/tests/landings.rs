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
