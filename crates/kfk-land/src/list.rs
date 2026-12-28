//! every milestone with work that is to land, by repository
use crate::aside::Aside;
use crate::judge::judge;
use crate::along::hold_for_others;
use crate::whom::{known, whom, LandAs};
use crate::whose::Owners;
use crate::git::{of_origin, Git};
use crate::hub::Hub;
use crate::loose::Loose;
use crate::there::There;
use crate::{git_is_enough, Row, State, Unrecorded};
use anyhow::{anyhow, Result};
use kfk_engine::{branches_of, git_says, repository_at, standing, to_record, Stand};
use kfk_store::{some_labels, Closing, Landing, Store, Task, TaskFilter};
use serde::Serialize;
use std::cell::{OnceCell, RefCell};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;
use std::rc::Rc;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Repo {
    /// where it is on this machine
    pub top: String,
    /// `owner/name` of where it is sent to; none where it has no `origin`
    pub name: Option<String>,
    /// the login that its work would be sent there as, by the setting `land_as`
    pub login: Option<String>,
    /// or why it would not be sent; neither where that is not set
    pub out: Option<String>,
    /// its main branch there
    pub base: Option<String>,
    /// when that was fetched last, where that is known
    pub fetched: Option<f64>,
    /// what else GitHub says of it, where that was asked
    pub notes: Vec<String>,
    pub rows: Vec<Row>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct List {
    pub repos: Vec<Repo>,
    pub unrecorded: Vec<Unrecorded>,
    /// how many finished milestones without a branch on record were not looked at: they were finished before kfk noted
    /// where the branches of tasks begin
    pub older: usize,
    /// where git could not be asked, by milestone
    pub unasked: Vec<String>,
    /// of a milestone that was asked for by name and has nothing to land: how it stands
    pub nothing: Option<String>,
}

/// which repository a directory is in, each asked once: its top there, and what it is known by
#[derive(Default)]
struct Places(RefCell<HashMap<String, Place>>);
type Place = Result<Option<(String, String)>, String>;

impl Places {
    fn of(&self, dir: &str) -> Place {
        self.0.borrow_mut().entry(dir.into()).or_insert_with(|| repository_at(dir).map_err(|e| e.to_string())).clone()
    }
}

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
    /// and how it went when a ticket was to be closed last
    pub closed: HashMap<i64, Closing>,
    aside: Aside,
    /// GitHub, where it is to be asked as well
    hub: Option<&'a Hub>,
    /// the repositories on GitHub that kfk knows, where that is asked
    known: OnceCell<Vec<String>>,
    /// the repositories, each asked once
    gits: RefCell<HashMap<String, Result<Rc<Git>, String>>>,
    places: Places,
}

/// The list; of one milestone alone, with its commits, where one is named. Of those without a branch on record also the
/// `older` ones, where they are asked for. With `hub` GitHub is asked too about what is to go there. `alive` as in
/// `standing`.
pub fn list(s: &Store, only: Option<&Task>, older: bool, hub: Option<&Hub>, alive: &dyn Fn(i64, Option<i64>) -> bool) -> Result<List> {
    git_is_enough(&git_says("/", &["version"]).unwrap_or_default())?;
    let all = s.landings()?;
    let places = Places::default();
    let owners = Owners::read(s, &all, &|dir| places.of(dir).ok().flatten().map(|(_, repo)| repo))?;
    let mut records: BTreeMap<String, Vec<Landing>> = BTreeMap::new();
    let on_record: BTreeSet<i64> = all.iter().map(|l| l.task).collect();
    all.into_iter().for_each(|l| records.entry(l.repo.clone()).or_default().push(l));
    let stands = standing(s, alive)?.miles.into_iter().map(|m| (m.task.id, m.stand)).collect();
    let asked = Asked { s, owners, records, only: only.map(|m| m.id), stands, closed: s.closings()?, aside: Aside::new(s)?, hub, known: OnceCell::new(), gits: Default::default(), places };
    let mut out = List::default();
    for (repo, records) in &asked.records {
        out.repos.extend(asked.repo(repo, records)?);
    }
    let miles = match only {
        Some(m) => vec![m.clone()],
        None => s.tasks(&TaskFilter { kind: Some("milestone".into()), limit: i64::MAX, ..Default::default() })?,
    };
    let (mut loose, started, since) = (vec![], s.started()?, s.starts_since()?);
    for m in miles {
        let l = Loose { below: s.descendants(m.id)?, above: s.ancestors(m.id)?, mile: m };
        if !asked.is_over(&l)? {
            continue;
        }
        let current = || on_record.contains(&l.mile.id) || l.below.iter().any(|t| started.contains(&t.id)) || asked.finished_at(&l) >= since;
        if older || only.is_some() || current() {
            loose.push(l);
        } else if asked.has_a_repository(&l)? {
            out.older += 1;
        }
    }
    asked.ask_at_once(&loose)?;
    for l in &loose {
        out.unrecorded.extend(asked.unrecorded(l, &mut out.unasked)?);
    }
    out.unasked.dedup();
    if let Some(m) = only.filter(|_| out.repos.is_empty() && out.unrecorded.is_empty() && out.unasked.is_empty()) {
        out.nothing = Some(asked.nothing(m)?);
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
        self.places.of(dir).map_err(|e| anyhow!(e))
    }
    /// Whether a ticket's work is in a repository. Where its directory is gone, a branch of its says so.
    pub(crate) fn is_in(&self, g: &Git, t: &Task) -> bool {
        !t.repo.is_empty() && match self.places.of(&t.repo) {
            Ok(found) => found.is_some_and(|(_, repo)| repo == g.repo),
            Err(_) => branches_of(t).iter().any(|b| g.head(b).is_some()),
        }
    }
    /// where a person finds a repository that work is on record in: the first of the places that is there, or else a
    /// worktree that is
    pub(crate) fn top(&self, repo: &str) -> String {
        let is_there = |t: &String| Path::new(t).is_dir();
        let mut tops = self.records[repo].iter().map(|l| l.top.clone());
        let first = tops.next().unwrap_or_default();
        let trees = || {
            let all = git_says(repo, &["worktree", "list", "--porcelain"]).unwrap_or_default();
            all.split("\n\n").filter(|t| !t.lines().any(|l| l == "bare")).filter_map(|t| t.lines().next()?.strip_prefix("worktree ").map(String::from)).find(is_there)
        };
        if is_there(&first) { first } else { tops.find(is_there).or_else(trees).unwrap_or(first) }
    }
    fn judge(&self, m: &Task, below: &[Task], above: &[Task]) -> Result<(State, Option<String>)> {
        judge(self.s, m, below, above, self.stands.get(&m.id).copied(), self.closed.get(&m.id))
    }
    /// when a milestone was closed; or the last ticket beneath it was changed that is done, where it is open still
    fn finished_at(&self, l: &Loose) -> f64 {
        let closed = self.closed.get(&l.mile.id).filter(|_| l.mile.status == "done").map(|c| c.at);
        closed.unwrap_or_else(|| l.below.iter().filter(|t| t.status == "done").map(|t| t.updated).fold(0.0, f64::max))
    }
    /// whether there may be a branch to put on record (in a directory that is gone there may have been)
    fn has_a_repository(&self, l: &Loose) -> Result<bool> {
        let work = self.s.work_beneath(&l.below)?;
        Ok(work.iter().map(|t| &t.repo).chain([&l.mile.repo]).any(|dir| !dir.is_empty() && !matches!(self.places.of(dir), Ok(None))))
    }
    /// what speaks against a milestone, by its tickets
    pub(crate) fn against(&self, l: &Loose) -> Result<Option<String>> {
        Ok(self.judge(&l.mile, &l.below, &l.above)?.1)
    }
    /// how a milestone stands that there is nothing to say about
    fn nothing(&self, m: &Task) -> Result<String> {
        let l = Loose { below: self.s.descendants(m.id)?, above: self.s.ancestors(m.id)?, mile: m.clone() };
        if let Some(why) = self.against(&l)? {
            return Ok(format!("{}: no branch on record, and {why}", m.label));
        }
        let (work, mut gone) = (self.s.work_beneath(&l.below)?, vec![]);
        let at = |t: &Task| self.git(&self.repository(&t.repo).ok()??.1).ok();
        for (t, g) in work.iter().filter_map(|t| Some((t, at(t)?))) {
            gone.extend(self.gone(&g, &[t])?);
        }
        let gone = if gone.is_empty() { String::new() } else { format!(" (the branch of {} is gone)", some_labels(&gone)) };
        Ok(format!("{}: no branch on record, and kfk found no commits of its tasks that the main branch does not have{gone}", m.label))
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
                    tips.entry((g.repo.clone(), base)).or_default().extend(self.tips(&g, &work).into_iter().map(|(_, tip)| tip));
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
        // (and on GitHub it may have been merged with that of any of them)
        if self.hub.is_some() && !todo.is_empty() {
            todo.extend(records.iter().map(|l| l.task));
        }
        while let Some(id) = todo.pop() {
            let Some(l) = records.iter().find(|l| l.task == id && !rows.contains_key(&id)) else { continue };
            let r = self.row(g.as_deref(), l)?;
            todo.extend(r.records.iter().copied().chain(r.others.iter().filter_map(|o| o.mile)));
            rows.insert(id, r);
        }
        let top = self.top(repo);
        let said = g.as_ref().map_or(Ok(Default::default()), |g| self.whom(g, &top, &mut rows));
        let (login, out, notes) = said.unwrap_or_else(|why| (None, Some(why.to_string()), vec![]));
        let mut rows: Vec<Row> = rows.into_values().collect();
        if let Ok(g) = &g {
            hold_for_others(self, g, &mut rows)?;
        }
        rows.retain(|r| self.only.is_none_or(|only| only == r.id));
        rows.sort_by_key(|r| (r.state, r.id));
        let base = g.as_ref().ok().and_then(|g| g.base(""));
        let fetched = g.as_ref().ok().zip(base.as_ref()).and_then(|(g, b)| g.fetched(b));
        Ok((!rows.is_empty()).then(|| Repo { top, name: g.ok().and_then(|g| g.origin.clone()), login, out, base, fetched, notes, rows }))
    }
    /// As whom work would be sent, or why it would not be; and what else GitHub says of the repository, where it is
    /// asked. What it says of a row is put there.
    fn whom(&self, g: &Git, top: &str, rows: &mut BTreeMap<i64, Row>) -> Result<(Option<String>, Option<String>, Vec<String>)> {
        let said = self.s.cfg("land_as");
        if said.trim().is_empty() || g.to.is_empty() {
            return Ok(Default::default());
        }
        let known = self.known.get_or_init(|| known(self.s).unwrap_or_default());
        let who = LandAs::parse(&said).map_err(|e| anyhow!("not sent: {e}"))?;
        let (login, name) = whom(&who, g, known)?;
        let to_ask = rows.values().any(|r| matches!(r.state, State::Ready | State::Held));
        let Some(hub) = self.hub.filter(|_| to_ask) else { return Ok((Some(login), None, vec![])) };
        let mut there = There::open(hub, &who, said.trim(), &login, &name, top)?;
        there.look(g, top, rows);
        Ok((Some(login.clone()), None, there.notes))
    }

    /// (Whatever git cannot answer about a row is said in that row: the others are listed all the same.)
    fn row(&self, g: std::result::Result<&Git, &anyhow::Error>, l: &Landing) -> Result<Row> {
        let m = self.s.task(l.task)?;
        let (below, above) = (self.s.descendants(m.id)?, self.s.ancestors(m.id)?);
        let mut r = Row::new(l, &m, self.judge(&m, &below, &above)?);
        let looked = match g {
            Ok(g) => self.look(g, l, &m, &below, &mut r),
            Err(e) => Err(anyhow!("{e} (where that is for good, {} takes it off the record)", to_record(&m.label, Some(""), &l.top))),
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
