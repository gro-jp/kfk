//! What the commits of a branch do not show: work that a squash merge, or a commit made anew, left out or brought. It
//! is asked by content: what merging a commit into the one on record would change.
use crate::git::Git;
use crate::history::{Commit, Left};
use crate::list::Asked;
use crate::row::{first, Row};
use anyhow::Result;
use kfk_engine::{branches_of, to_record};
use kfk_store::{some_labels, Landing, Task};
use std::collections::BTreeMap;

impl Asked<'_> {
    /// What its tasks left that is neither on it nor in the base, in words; empty where nothing is. A commit that was
    /// copied to it is on it, unless it was amended after that.
    pub(crate) fn missing(&self, g: &Git, m: &Task, l: &Landing, tips: &[(&Task, String)], base: &str, r: &Row) -> Result<String> {
        let (mut own, mut strange) = (vec![], vec![]);
        for (t, tip) in tips {
            let beside = g.commits(base, &[tip], &[&l.sha])?;
            if beside.iter().any(|c| self.is_its(g, c, m) && r.keys.get(&c.key).is_none_or(|when| *when < c.when)) {
                own.push((*t, tip.as_str()));
                strange.push(beside);
            }
        }
        let shas: Vec<&str> = own.iter().map(|o| o.1).collect();
        let left: Vec<bool> = g.left_beside(base, &l.sha, &shas)?.into_iter().zip(g.left(base, &shas)?).map(|(beside, left)| beside != Left::Nothing && left != Left::Nothing).collect();
        let tasks: Vec<&Task> = own.iter().zip(&left).filter(|(_, left)| **left).map(|((t, _), _)| *t).collect();
        if tasks.is_empty() {
            return Ok(String::new());
        }
        let strange: Vec<&Commit> = strange.iter().zip(&left).filter(|(_, left)| **left).flat_map(|(all, _)| all).filter(|c| !c.merge && !self.is_its(g, c, m)).collect();
        let how = if strange.is_empty() { "merge it".to_string() } else { format!("its branch also has what none of its tasks made ({}), so take over the rest alone", first(&strange)) };
        let name = r.base.as_deref().unwrap_or_default();
        Ok(format!("the work of {} is neither on it nor in {name}: {how}, then {}", some_labels(&tasks), to_record(&m.label, Some(&l.branch), &self.top(&l.repo))))
    }

    /// The commits that others made and that are on it though it does not have them: what a branch of its tasks has been
    /// at, or a branch of another ticket is at, with nothing in it that is not here.
    pub(crate) fn brought(&self, g: &Git, m: &Task, l: &Landing, below: &[Task], base: &str, r: &Row) -> Result<Vec<Commit>> {
        let branches: Vec<String> = below.iter().filter(|t| self.is_in(g, t)).flat_map(branches_of).filter(|b| !g.is_main(b)).collect();
        let been = |b: &String| g.logs.places(b).iter().chain(g.heads.get(b)).map(String::as_str).filter(|sha| g.has(sha));
        let own: Vec<&str> = branches.iter().flat_map(been).collect();
        // (one whose copy is on it is named there)
        let foreign = |c: &Commit| !c.merge && !self.owners.is_of(g, c, m) && !r.keys.contains_key(&c.key);
        let strange: Vec<Commit> = g.commits(base, &own, &[&l.sha])?.into_iter().filter(foreign).collect();
        let own: Vec<&str> = if strange.is_empty() { vec![] } else { own.into_iter().chain(strange.iter().map(|c| c.sha.as_str())).collect() };
        let records = self.records[&l.repo].iter().filter(|o| o.task != m.id && !g.gone.contains(&o.sha)).map(|o| o.sha.as_str());
        let others: Vec<&str> = self.owners.beside(g, m).chain(records).collect();

        let mut found: BTreeMap<String, Commit> = BTreeMap::new();
        for (at, by_a_ticket) in [(own, false), (others, true)] {
            let near = g.near(base, &l.sha, &at)?;
            let near: Vec<&str> = near.iter().map(String::as_str).collect();
            let left = g.left_beside(base, &l.sha, &near)?;
            for (at, _) in near.iter().zip(left).filter(|(_, left)| *left == Left::Nothing) {
                let all = g.commits(base, &[at], &[&l.sha])?.into_iter().filter(foreign);
                found.extend(all.filter(|c| !by_a_ticket || !self.owners.of(g, c).is_empty()).map(|c| (c.sha.clone(), c)));
            }
        }
        let shas: Vec<&str> = found.keys().map(String::as_str).collect();
        let left = g.left(base, &shas)?;
        Ok(found.values().zip(left).filter(|(_, left)| *left != Left::Nothing).map(|(c, _)| c.clone()).collect())
    }
}
