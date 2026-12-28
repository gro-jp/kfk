//! The work of others that is on some rows of a repository: it goes along only where it lands with a milestone of its
//! own, on the same branch and as it is here, or has landed.
use crate::git::{of_origin, Git};
use crate::history::Left;
use crate::list::Asked;
use crate::row::{Other, Row};
use crate::State;
use anyhow::Result;
use std::collections::{BTreeMap, HashSet};

const ON_RECORD: &str = "what it has on record";

/// what is on a row and would go along: the milestone it is under, what it is, and whether that milestone has it as
/// it is here
type Along = (Option<i64>, String, bool);
/// the milestones that are to land, or have, and where (also one that lacks something still)
type Lands = BTreeMap<i64, Option<String>>;

fn lands(rows: &[Row]) -> Lands {
    rows.iter().filter(|r| r.merged || matches!(r.state, State::Ready | State::InReview | State::InMain)).map(|r| (r.id, r.base.clone())).collect()
}
fn stays(r: &Row, lands: &Lands, (mile, _, same): &Along) -> bool {
    !(*same && mile.and_then(|m| lands.get(&m)).is_some_and(|base| *base == r.base))
}

pub(crate) fn hold_for_others(asked: &Asked, g: &Git, rows: &mut [Row]) -> Result<()> {
    let shas: BTreeMap<i64, String> = rows.iter().map(|r| (r.id, r.commit.clone())).collect();
    let mut along: BTreeMap<i64, Vec<Along>> = BTreeMap::new();
    for r in rows.iter_mut() {
        // (what git cannot answer about one row is said in that row)
        let found = of_others(g, r, &shas).unwrap_or_else(|e| {
            r.hold(e.to_string());
            r.others.iter().map(|o| (o.mile, o.label.clone(), false)).collect()
        });
        along.insert(r.id, found.into_iter().chain(r.records.iter().map(|m| (Some(*m), ON_RECORD.to_string(), true))).collect());
    }
    // (one that is held for another's work holds those that its own is on)
    loop {
        let lands = lands(rows);
        let held: Vec<i64> = rows.iter().filter(|r| matches!(r.state, State::Ready | State::InReview) && along[&r.id].iter().any(|a| stays(r, &lands, a))).map(|r| r.id).collect();
        rows.iter_mut().filter(|r| held.contains(&r.id)).for_each(|r| r.state = State::Held);
        if held.is_empty() {
            break;
        }
    }
    let lands = lands(rows);
    for r in rows.iter_mut().filter(|r| r.state == State::Held) {
        let mut why: BTreeMap<String, Vec<&str>> = BTreeMap::new();
        for (mile, what, _) in along[&r.id].iter().filter(|a| stays(r, &lands, a)) {
            let label = mile.map(|m| asked.s.task(m)).transpose()?.map(|t| t.label);
            let of = match (label, mile.and_then(|m| lands.get(&m))) {
                (Some(m), Some(Some(base))) if Some(base) != r.base.as_ref() => format!("work of {m} on it, which lands on {base}"),
                (Some(m), Some(_)) => format!("work on it that {m} does not land as it is here"),
                (Some(m), None) => format!("work of {m} on it, which is not to land yet"),
                (None, _) => "work on it of tickets that are under no milestone".into(),
            };
            let all = why.entry(of).or_default();
            // (what is on record is said where no ticket's work is)
            if !all.contains(&what.as_str()) && (what != ON_RECORD || all.is_empty()) {
                all.push(what);
            }
        }
        r.notes.extend(why.into_iter().map(|(of, all)| format!("{of}: {}", all.join(", "))));
    }
    Ok(())
}

/// The work of others on a row that is not in its base. (A commit whose lines a later one changed is there with that.)
fn of_others(g: &Git, r: &Row, shas: &BTreeMap<i64, String>) -> Result<Vec<Along>> {
    let mut out = vec![];
    if r.others.is_empty() {
        return Ok(out);
    }
    let base = of_origin(r.base.as_deref().unwrap_or_default());
    let left = g.left(&base, &r.others.iter().map(|o| o.commit.sha.as_str()).collect::<Vec<_>>())?;
    let mut landed: Vec<&Other> = vec![];
    for (o, _) in r.others.iter().zip(left).filter(|(_, left)| *left == Left::Nothing) {
        // (changes that undo each other did not land for that)
        if !g.undoes(&base, &o.commit.sha)? {
            landed.push(o);
        }
    }
    for o in &r.others {
        let with: Vec<&str> = landed.iter().filter(|l| l.mile == o.mile).map(|l| l.commit.sha.as_str()).collect();
        if g.commits(&base, &with, &[])?.contains(&o.commit) {
            continue;
        }
        let its = o.mile.and_then(|m| shas.get(&m)).filter(|sha| !g.gone.contains(*sha));
        let same = match its {
            Some(sha) => g.commits(&base, &[sha], &[])?.contains(&o.commit) || g.left_beside(&base, sha, &[&o.commit.sha])? == [Left::Nothing],
            None => false,
        };
        out.push((o.mile, o.label.clone(), same));
    }
    let mut seen = HashSet::new();
    out.retain(|a| seen.insert(a.clone()));
    Ok(out)
}
