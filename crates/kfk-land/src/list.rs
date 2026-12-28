//! every milestone with work that is to land, by repository
use crate::aside::Aside;
use crate::judge::judge;
use crate::row::hold_for_others;
use crate::whose::Owners;
use crate::git::{of_origin, Git};
use crate::loose::Loose;
use crate::{git_is_enough, Row, State, Unrecorded};
use anyhow::{anyhow, Result};
use kfk_engine::{git_says, repository_at, standing, Stand};
use kfk_store::{Landing, Store, Task, TaskFilter};
use serde::Serialize;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;
use std::rc::Rc;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Repo {
    /// where it is on this machine
    pub top: String,
    /// `owner/name` of where it is sent to; none where it has no `origin`
    pub name: Option<String>,
    /// its main branch there
    pub base: Option<String>,
    /// when that was fetched last, where that is known
    pub fetched: Option<f64>,
    pub rows: Vec<Row>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct List {
    pub repos: Vec<Repo>,
    pub unrecorded: Vec<Unrecorded>,
    /// where git could not be asked, by milestone
    pub unasked: Vec<String>,
    /// of a milestone that was asked for by name and has nothing to land: how it stands
    pub nothing: Option<String>,
}

type Place = Result<Option<(String, String)>, String>;

/// what the list is made of
pub(crate) struct Asked<'a> {
    pub s: &'a Store,
    pub owners: Owners,
    /// what is on record, by the repository it is known by
    pub records: BTreeMap<String, Vec<Landing>>,
    /// the one milestone that is asked for
    pub only: Option<i64>,
    /// how the open milestones stand
    stands: HashMap<i64, Stand>,
    aside: Aside,
    /// the repositories, each asked once
    gits: RefCell<HashMap<String, Result<Rc<Git>, String>>>,
    /// which repository a directory is in, each asked once
    places: RefCell<HashMap<String, Place>>,
}

/// The list; of one milestone alone, with its commits, where one is named. `alive` as in `standing`.
pub fn list(s: &Store, only: Option<&Task>, alive: &dyn Fn(i64, Option<i64>) -> bool) -> Result<List> {
    git_is_enough(&git_says("/", &["version"]).unwrap_or_default())?;
    let all = s.landings()?;
    let owners = Owners::read(s, &all)?;
    let mut records: BTreeMap<String, Vec<Landing>> = BTreeMap::new();
    all.into_iter().for_each(|l| records.entry(l.repo.clone()).or_default().push(l));
    let stands = standing(s, alive)?.miles.into_iter().map(|m| (m.task.id, m.stand)).collect();
    let asked = Asked { s, owners, records, only: only.map(|m| m.id), stands, aside: Aside::new(s)?, gits: Default::default(), places: Default::default() };
    let mut out = List::default();
    for (repo, records) in &asked.records {
        out.repos.extend(asked.repo(repo, records)?);
    }
    let miles = match only {
        Some(m) => vec![m.clone()],
        None => s.tasks(&TaskFilter { kind: Some("milestone".into()), limit: i64::MAX, ..Default::default() })?,
    };
    let mut loose = vec![];
    for m in miles {
        let l = Loose { below: s.descendants(m.id)?, above: s.ancestors(m.id)?, mile: m };
        if asked.is_over(&l)? {
            loose.push(l);
        }
    }
    asked.ask_at_once(&loose)?;
    for l in &loose {
        out.unrecorded.extend(asked.unrecorded(l, &mut out.unasked)?);
    }
    out.unasked.dedup();
    if let Some(m) = only.filter(|_| out.repos.is_empty() && out.unrecorded.is_empty() && out.unasked.is_empty()) {
        out.nothing = Some(match judge(s, m, &s.descendants(m.id)?, &s.ancestors(m.id)?, asked.stands.get(&m.id).copied())? {
            (_, Some(why)) => format!("{}: no branch on record, and {why}", m.label),
            _ => format!("{}: no branch on record, and its tasks left no commits that the main branch does not have", m.label),
        });
    }
    Ok(out)
}

impl Asked<'_> {
    pub(crate) fn git(&self, repo: &str) -> Result<Rc<Git>> {
        let mut gits = self.gits.borrow_mut();
        let commits: Vec<&str> = self.records.get(repo).into_iter().flatten().map(|l| l.sha.as_str()).collect();
        gits.entry(repo.into()).or_insert_with(|| Git::open(repo, &self.aside.0, &commits).map(Rc::new).map_err(|e| e.to_string())).clone().map_err(|e| anyhow!(e))
    }
    /// the top of the repository a directory is in, and what it is known by; none for a plain directory
    pub(crate) fn repository(&self, dir: &str) -> Result<Option<(String, String)>> {
        let mut places = self.places.borrow_mut();
        places.entry(dir.into()).or_insert_with(|| repository_at(dir).map_err(|e| e.to_string())).clone().map_err(|e| anyhow!(e))
    }
    pub(crate) fn is_in(&self, t: &Task, repo: &str) -> bool {
        !t.repo.is_empty() && self.repository(&t.repo).ok().flatten().is_some_and(|(_, of)| of == repo)
    }
    /// how a milestone stands that is not closed
    pub(crate) fn stands_open(&self, m: &Task) -> Option<String> {
        let found = judge(self.s, m, &self.s.descendants(m.id).ok()?, &self.s.ancestors(m.id).ok()?, self.stands.get(&m.id).copied()).ok()?;
        found.1.filter(|_| m.status != "done" || found.0 == State::Held)
    }

    /// Ask git about the work of all of them, by what it lands on. What it says is kept, and what goes wrong is said of
    /// the milestone it is about.
    fn ask_at_once(&self, loose: &[Loose]) -> Result<()> {
        let mut tips: BTreeMap<(String, String), Vec<String>> = BTreeMap::new();
        for l in loose {
            let work = self.s.work_beneath(&l.below)?;
            let repos: BTreeSet<String> = work.iter().filter_map(|t| self.repository(&t.repo).ok().flatten()).map(|(_, repo)| repo).collect();
            for g in repos.iter().filter_map(|r| self.git(r).ok()) {
                if let Some((_, base)) = self.lands_on(&g, &l.mile) {
                    tips.entry((g.repo.clone(), base)).or_default().extend(self.tips(&g, &work));
                }
            }
        }
        for ((repo, base), tips) in &tips {
            let _ = self.git(repo)?.left(base, &tips.iter().map(String::as_str).collect::<Vec<_>>());
        }
        Ok(())
    }

    /// The rows of one repository; none where the milestone that is asked for has nothing on record there.
    fn repo(&self, repo: &str, records: &[Landing]) -> Result<Option<Repo>> {
        let g = self.git(repo);
        if let Some((g, base)) = g.as_ref().ok().and_then(|g| Some((g, of_origin(&g.base("")?)))).filter(|_| self.only.is_none()) {
            let _ = g.left(&base, &records.iter().map(|l| l.sha.as_str()).filter(|sha| !g.gone.contains(*sha)).collect::<Vec<_>>());
        }
        let mut rows: BTreeMap<i64, Row> = BTreeMap::new();
        // (of one milestone the others are looked at whose work is on it: whether it can land depends on them)
        let mut todo: Vec<i64> = records.iter().map(|l| l.task).filter(|id| self.only.is_none_or(|only| only == *id)).collect();
        while let Some(id) = todo.pop() {
            let Some(l) = records.iter().find(|l| l.task == id && !rows.contains_key(&id)) else { continue };
            let r = self.row(g.as_deref(), l)?;
            todo.extend(r.records.iter().copied().chain(r.others.iter().filter_map(|o| o.0)));
            rows.insert(id, r);
        }
        let mut rows: Vec<Row> = rows.into_values().collect();
        if let Ok(g) = &g {
            hold_for_others(self, g, &mut rows)?;
        }
        rows.retain(|r| self.only.is_none_or(|only| only == r.id));
        rows.sort_by_key(|r| (r.state, r.id));
        let tops: Vec<&String> = records.iter().map(|l| &l.top).collect();
        let top = tops.iter().find(|t| Path::new(t.as_str()).is_dir()).or(tops.first()).map(|t| t.to_string()).unwrap_or_default();
        let base = g.as_ref().ok().and_then(|g| g.base(""));
        let fetched = g.as_ref().ok().zip(base.as_ref()).and_then(|(g, b)| g.fetched(b));
        Ok((!rows.is_empty()).then(|| Repo { top, name: g.ok().and_then(|g| g.origin.clone()), base, fetched, rows }))
    }

    /// (Whatever git cannot answer about a row is said in that row: the others are listed all the same.)
    fn row(&self, g: std::result::Result<&Git, &anyhow::Error>, l: &Landing) -> Result<Row> {
        let m = self.s.task(l.task)?;
        let (below, above) = (self.s.descendants(m.id)?, self.s.ancestors(m.id)?);
        let mut r = Row::new(l, &m, judge(self.s, &m, &below, &above, self.stands.get(&m.id).copied())?);
        let looked = match g {
            Ok(g) => self.look(g, l, &m, &below, &mut r),
            Err(e) => Err(anyhow!("{e}")),
        };
        if let Err(e) = looked {
            r.hold(e.to_string());
        }
        Ok(r)
    }
}

pub(crate) fn commits(n: usize) -> String {
    format!("{n} commit{}", if n == 1 { "" } else { "s" })
}
