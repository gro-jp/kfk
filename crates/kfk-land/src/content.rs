//! What the commits of a branch do not show: work that a squash merge, or a commit made anew, left out or brought. It
//! is asked by content: what merging a commit into the one on record would change.
use crate::git::{of_origin, Git};
use crate::history::{Commit, Key, Left};
use crate::list::Asked;
use crate::row::{first, Row};
use anyhow::Result;
use kfk_engine::{branches_of, to_record};
use kfk_store::{some_labels, Landing, Task};
use std::collections::{BTreeMap, HashSet};

/// what a task left: the milestone's work, and what others made
pub(crate) struct LeftBy {
    pub its: Vec<Commit>,
    strange: Vec<Commit>,
}

impl Asked<'_> {
    /// What a task has and others do not. A commit that no log says the maker of is taken for the milestone's work,
    /// unless the task's branch began on it, or `origin` has it on another branch.
    pub(crate) fn left_by(&self, g: &Git, m: &Task, (t, tip): (&Task, &str), base: &str, not: &[&str]) -> Result<LeftBy> {
        let all: Vec<Commit> = g.commits(base, &[tip], not)?.into_iter().filter(|c| !c.merge).collect();
        let mut unknown = HashSet::new();
        if all.iter().any(|c| !g.logs.knows(&c.key)) {
            let branches = branches_of(t);
            let outside: Vec<&str> = branches.iter().filter_map(|b| g.began(b)).chain(g.others_have()).collect();
            unknown = g.commits(base, &[tip], &outside)?.into_iter().filter(|c| !g.logs.knows(&c.key)).map(|c| c.sha).collect();
        }
        let (its, strange) = all.into_iter().partition(|c| unknown.contains(&c.sha) || self.owners.is_of(g, c, m));
        Ok(LeftBy { its, strange })
    }

    /// What its tasks left that is neither on it nor in the base, in words; empty where nothing is.
    pub(crate) fn missing(&self, g: &Git, m: &Task, l: &Landing, tips: &[(&Task, String)], base: &str, r: &Row) -> Result<String> {
        let (mut own, mut older, mut strange) = (vec![], vec![], vec![]);
        for (t, tip) in tips {
            let left = self.left_by(g, m, (t, tip), base, &[&l.sha])?;
            let (mut is_new, mut was) = (false, vec![]);
            for c in &left.its {
                match self.copy_of(g, t, c, base, r)? {
                    Copy::None => is_new = true,
                    Copy::Older(sha) => was.push(sha),
                    Copy::Same => {}
                }
            }
            if is_new || !was.is_empty() {
                own.push((*t, tip.as_str()));
                older.push(was);
                strange.push(left.strange);
            }
        }
        let shas: Vec<&str> = own.iter().map(|o| o.1).collect();
        let (beside, left) = (g.left_beside(base, &l.sha, &shas)?, g.left(base, &shas)?);
        let mut missing = vec![];
        for (i, (t, tip)) in own.iter().enumerate() {
            // (what an amended commit took out is seen the other way round; and one that takes an earlier one back
            // leaves nothing by itself)
            let was: Vec<&str> = older[i].iter().map(String::as_str).collect();
            let is_not_on_it = beside[i] != Left::Nothing || g.left_beside(base, tip, &was)?.iter().any(|l| *l != Left::Nothing);
            if is_not_on_it && (left[i] != Left::Nothing || g.undoes(base, tip)?) {
                missing.push((*t, &strange[i]));
            }
        }
        if missing.is_empty() {
            return Ok(String::new());
        }
        let strange: Vec<&Commit> = missing.iter().flat_map(|(_, strange)| *strange).collect();
        let how = if strange.is_empty() { "merge it".to_string() } else { format!("its branch also has what none of its tasks made ({}), so take over the rest alone", first(&strange)) };
        let (name, tasks) = (r.base.as_deref().unwrap_or_default(), missing.iter().map(|(t, _)| *t).collect::<Vec<_>>());
        Ok(format!("the work of {} is neither on it nor in {name}: {how}, then {}", some_labels(&tasks), to_record(&m.label, Some(&l.branch), &self.top(&l.repo))))
    }

    /// Whether a commit of a task is on a row, or in the base, as another one. It is where that changes the same. Where that changes
    /// what this one did before it was amended, the row has the older of the two. And else it was changed as it was
    /// copied, or this one after that: the later of the two is meant.
    fn copy_of(&self, g: &Git, t: &Task, c: &Commit, base: &str, r: &Row) -> Result<Copy> {
        let on: Vec<Commit> = r.keys.get(&c.key).into_iter().flatten().cloned().chain(g.landed(base, &c.key)?).collect();
        if on.is_empty() {
            return Ok(Copy::None);
        }
        let branches = branches_of(t);
        let been: Vec<&str> = branches.iter().flat_map(|b| g.been(b)).collect();
        let before: Vec<Commit> = g.commits(base, &been, &[])?.into_iter().filter(|b| b.key == c.key && b.sha != c.sha).collect();
        let changes = g.changes(base, on.iter().chain(&before).chain([c]))?;
        if on.iter().any(|o| changes[&o.sha] == changes[&c.sha]) {
            return Ok(Copy::Same);
        }
        let is_older = |o: &&Commit| before.iter().any(|b| changes[&b.sha] == changes[&o.sha]);
        Ok(match on.iter().find(is_older) {
            Some(o) => Copy::Older(o.sha.clone()),
            None if on.iter().all(|o| o.when < c.when) => Copy::None,
            None => Copy::Same,
        })
    }

    /// The commits that others made and that are on it though it does not have them: what its tasks left or a branch of
    /// theirs has been at, or a branch of another ticket has, with nothing in it that is not here.
    pub(crate) fn brought(&self, g: &Git, m: &Task, l: &Landing, below: &[Task], tips: &[(&Task, String)], r: &Row) -> Result<Vec<Commit>> {
        let base = of_origin(r.base.as_deref().unwrap_or_default());
        let base = base.as_str();
        let branches: Vec<String> = below.iter().filter(|t| self.is_in(g, t)).flat_map(branches_of).filter(|b| !g.is_main(b)).collect();
        let own: Vec<&str> = branches.iter().flat_map(|b| g.been(b)).chain(tips.iter().map(|(_, tip)| tip.as_str())).collect();
        // (one whose copy is on it is named there)
        let foreign = |c: &Commit| !c.merge && !self.owners.is_of(g, c, m) && !r.keys.contains_key(&c.key);
        let strange: Vec<Commit> = g.commits(base, &own, &[&l.sha])?.into_iter().filter(foreign).collect();
        let own: Vec<&str> = if strange.is_empty() { vec![] } else { own.into_iter().chain(strange.iter().map(|c| c.sha.as_str())).collect() };
        let records = self.records[&l.repo].iter().filter(|o| o.task != m.id && !g.gone.contains(&o.sha)).map(|o| o.sha.as_str());
        let others: Vec<&str> = self.owners.beside(g, m).chain(records).collect();

        // (a commit is named once, however often it was copied)
        let mut found: BTreeMap<Key, Commit> = BTreeMap::new();
        for (at, by_a_ticket) in [(own, false), (others, true)] {
            let near = g.near(base, &l.sha, &at)?;
            let near: Vec<&str> = near.iter().map(String::as_str).collect();
            let left = g.left_beside(base, &l.sha, &near)?;
            for (at, _) in near.iter().zip(left).filter(|(_, left)| *left == Left::Nothing) {
                let all: Vec<Commit> = g.commits(base, &[at], &[&l.sha])?.into_iter().filter(foreign).filter(|c| !by_a_ticket || !self.owners.of(g, c).is_empty()).collect();
                // (one whose lines a later one of that branch changed is in the base with that)
                let left = g.left(base, &all.iter().map(|c| c.sha.as_str()).collect::<Vec<_>>())?;
                let landed: Vec<&str> = all.iter().zip(&left).filter(|(_, left)| **left == Left::Nothing).map(|(c, _)| c.sha.as_str()).collect();
                let landed = g.commits(base, &landed, &[])?;
                all.into_iter().filter(|c| !landed.contains(c)).for_each(|c| { found.entry(c.key.clone()).or_insert(c); });
            }
        }
        // (a file that the base does not have came with whoever made it, whatever was changed in it since)
        if !strange.is_empty() {
            let new = g.new_files(base, &l.sha)?;
            strange.into_iter().filter(|c| g.touches(base, c, &new)).for_each(|c| { found.entry(c.key.clone()).or_insert(c); });
        }
        Ok(found.into_values().collect())
    }
}

enum Copy {
    None,
    Same,
    Older(String),
}
