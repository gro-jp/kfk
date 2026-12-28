//! every milestone with work that is to land, by repository
use crate::whose::{beside, Other};
use crate::{judge, named_in, Git, Left, State};
use anyhow::Result;
use kfk_engine::{is_own, places, since, standing, to_record, Since, Stand};
use kfk_store::{Landing, Store, Task, TaskFilter};
use serde::Serialize;
use std::collections::{BTreeMap, HashMap};

/// how many commits of a milestone are listed when it is asked for by name
const SHOWN: &str = "--max-count=50";

/// the work of one milestone in one repository
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Row {
    #[serde(skip)]
    pub id: i64,
    pub milestone: String,
    pub title: String,
    pub owner: String,
    pub branch: String,
    pub commit: String,
    pub state: State,
    /// how many commits the main branch does not have
    pub commits: usize,
    /// why it is in that state, and what else is to be known about it
    pub notes: Vec<String>,
    /// the commits, where the milestone was asked for by name: `3f2a91c who@wrote.it its subject`
    pub log: Vec<String>,
    /// whose work is on it beside its own
    #[serde(skip)]
    pub others: Vec<Other>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Repo {
    /// where it is on this machine
    pub top: String,
    /// `owner/name` of where it is sent to; none where it has no `origin`
    pub name: Option<String>,
    /// its main branch there
    pub base: Option<String>,
    /// when that was fetched last
    pub fetched: Option<f64>,
    pub rows: Vec<Row>,
}

/// a milestone with nothing left to do, and commits in a repository where no branch is on record for it
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Unrecorded {
    pub milestone: String,
    pub title: String,
    pub owner: String,
    /// what puts the branch on record; with the branch, where the milestone's result names one that is there
    pub command: String,
    /// the branches the result names, where it names several
    pub several: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct List {
    pub repos: Vec<Repo>,
    pub unrecorded: Vec<Unrecorded>,
}

/// what the list is made of
struct Asked<'a> {
    s: &'a Store,
    aside: String,
    /// how the open milestones stand
    stands: HashMap<i64, Stand>,
    /// what is on record, by the repository it is known by
    records: HashMap<String, Vec<Landing>>,
    /// the one milestone that is asked for
    only: Option<i64>,
}

/// The list; of one milestone alone, with its commits, where one is named. `alive` as in `standing`.
pub fn list(s: &Store, only: Option<&Task>, alive: &dyn Fn(i64, Option<i64>) -> bool) -> Result<List> {
    let aside = format!("{}/land.{}", s.kh, std::process::id());
    std::fs::create_dir_all(&aside)?;
    let stands = standing(s, alive)?.miles.into_iter().map(|m| (m.task.id, m.stand)).collect();
    let mut records: HashMap<String, Vec<Landing>> = HashMap::new();
    s.landings()?.into_iter().for_each(|l| records.entry(l.repo.clone()).or_default().push(l));
    let made = Asked { s, aside: aside.clone(), stands, records, only: only.map(|m| m.id) }.list();
    std::fs::remove_dir_all(&aside)?;
    made
}

impl Asked<'_> {
    /// (Of one milestone too all are looked at: whether its work can land can depend on another's that is on its branch.)
    fn list(&self) -> Result<List> {
        let miles = self.s.tasks(&TaskFilter { kind: Some("milestone".into()), limit: i64::MAX, ..Default::default() })?;
        let asked = |id: i64| self.only.is_none_or(|only| only == id);
        let (mut repos, mut out): (BTreeMap<String, Repo>, List) = Default::default();
        for m in miles.iter().rev() {
            let (below, above, on_record) = (self.s.descendants(m.id)?, self.s.ancestors(m.id)?, self.s.landings_of(m.id)?);
            for l in &on_record {
                let g = Git { repo: l.repo.clone(), aside: self.aside.clone() };
                let row = self.row(&g, l, m, &below, &above)?;
                let new = || Repo { top: l.top.clone(), name: g.origin(), base: g.base(""), fetched: g.fetched(), rows: vec![] };
                repos.entry(l.top.clone()).or_insert_with(new).rows.push(row);
            }
            if asked(m.id) && !std::iter::once(m).chain(&above).any(|t| t.status == "cancelled") && at_rest(&below) {
                out.unrecorded.extend(self.unrecorded(m, &below, &on_record)?);
            }
        }
        for r in repos.values_mut() {
            let landable: Vec<i64> = r.rows.iter().filter(|r| matches!(r.state, State::Ready | State::InMain)).map(|r| r.id).collect();
            r.rows.retain(|r| asked(r.id));
            r.rows.iter_mut().filter(|r| r.state == State::Ready).for_each(|r| self.hold_for_others(r, &landable));
            r.rows.sort_by_key(|r| (r.state, r.id));
        }
        out.repos = repos.into_values().filter(|r| !r.rows.is_empty()).collect();
        Ok(out)
    }

    /// Work of another milestone's that is not to land itself does not go along with this one's.
    fn hold_for_others(&self, r: &mut Row, landable: &[i64]) {
        for other in &r.others {
            let (what, mile) = match other {
                Other::Milestone(id) => ("what it has on record".to_string(), self.s.task(*id).ok()),
                // (a branch of a data home there was before is of no ticket here)
                Other::Branch(name) => {
                    let task = self.s.find(name.trim_start_matches("kfk/").split('-').next().unwrap_or(""));
                    (format!("the work on {name}"), task.and_then(|t| self.s.ancestors(t.id)).unwrap_or_default().into_iter().find(|t| t.kind == "milestone"))
                }
            };
            match mile {
                Some(m) if landable.contains(&m.id) => continue,
                Some(m) => r.notes.push(format!("work of {} is on it, which is not to land yet: {what}", m.label)),
                None => r.notes.push(format!("{what} is on it, and kfk does not know whose that is")),
            }
            r.state = State::Held;
        }
    }

    fn row(&self, g: &Git, l: &Landing, m: &Task, below: &[Task], above: &[Task]) -> Result<Row> {
        let mut r = Row {
            id: m.id, milestone: m.label.clone(), title: m.title.clone(), owner: m.owner.clone(), branch: l.branch.clone(), commit: l.commit().into(),
            state: State::NoRemote, commits: 0, notes: vec![], log: vec![], others: vec![],
        };
        if !std::path::Path::new(&l.repo).is_dir() {
            (r.state, r.notes) = (State::Held, vec!["the repository is not there".into()]);
            return Ok(r);
        }
        if g.origin().is_none() {
            r.notes.push("the repository has no remote called origin, so there is nowhere to send it".into());
            return Ok(r);
        }
        // (whatever git cannot answer about a row is said in that row: the others are listed all the same)
        if let Err(e) = self.look(g, l, m, (below, above), &mut r) {
            (r.state, r.notes) = (State::Held, vec![e.to_string()]);
        }
        Ok(r)
    }

    fn look(&self, g: &Git, l: &Landing, m: &Task, (below, above): (&[Task], &[Task]), r: &mut Row) -> Result<()> {
        let Some(base) = g.base(if is_own(self.s, m, &l.repo) { &m.base } else { "" }).map(|b| format!("refs/remotes/origin/{b}")) else {
            r.state = State::Held;
            r.notes.push(format!("the main branch of origin is not known here: git -C {} remote set-head origin --auto", l.top));
            return Ok(());
        };
        let left = g.left(&base, &l.sha)?;
        if left == Left::Nothing {
            r.state = State::InMain;
            return Ok(());
        }
        let range = [l.sha.as_str(), "--not", &base];
        r.commits = g.lines(&[&["rev-list"], &range[..]].concat())?.len();
        if self.only == Some(m.id) {
            r.log = g.lines(&[&["log", SHOWN, "--format=%h %ae %s"], &range[..]].concat())?;
        }
        let not_yet = judge(self.s, l, m, below, above, self.stands.get(&m.id).copied())?;
        r.state = if not_yet.is_some() { State::NotYet } else { State::Ready };
        r.notes.extend(not_yet);
        let b = beside(g, m, below, l, &self.records[&l.repo])?;
        if !b.before.is_empty() {
            r.notes.push(format!("it holds {} from before its tasks began: {}", commits(b.before.len()), first(&b.before)));
        }
        if !b.unknown.is_empty() {
            r.notes.push(format!("git does not say any more where the branches of {} began, so it may hold work from before them", b.unknown.join(", ")));
        }
        if r.state == State::Ready && !(b.before.is_empty() && b.unknown.is_empty()) {
            r.state = State::Held;
        }
        r.others = b.others;
        if left == Left::Conflicts {
            r.notes.push("it does not merge as it is: there are conflicts".into());
        }
        match since(l)? {
            Since::There => {}
            Since::Gone => r.notes.push("the branch is gone, and its commit is still there".into()),
            Since::Moved(now) => r.notes.push(format!("the branch is at {now} now ({} puts that on record)", to_record(&m.label, Some(&l.branch), &l.top))),
        }
        if g.has_hook(&l.top) {
            r.notes.push("a push runs a hook of the repository's (pre-push)".into());
        }
        Ok(())
    }

    /// The repositories in which a milestone's tasks left commits and no branch is on record. Those whose work is in the
    /// main branch already are left out, as far as it can be told: by the branch that the milestone's result names, or
    /// by the branches of its tasks.
    fn unrecorded(&self, m: &Task, below: &[Task], on_record: &[Landing]) -> Result<Vec<Unrecorded>> {
        let mut out = vec![];
        for p in places(self.s, m, below)?.all.into_iter().filter(|p| !on_record.iter().any(|l| l.repo == p.repo)) {
            let g = Git { repo: p.repo.clone(), aside: self.aside.clone() };
            let (heads, base) = (g.heads()?, g.base(if is_own(self.s, m, &p.repo) { &m.base } else { "" }));
            let named: Vec<String> = named_in(&m.result, &heads).into_iter().filter(|b| Some(b) != base.as_ref()).collect();
            let tips: Vec<String> = if named.is_empty() { p.tasks.iter().map(|(_, at)| at.clone()).collect() } else { named.iter().map(|b| format!("refs/heads/{b}")).collect() };
            let landed = |tip: &String| base.as_ref().is_some_and(|base| g.left(&format!("refs/remotes/origin/{base}"), tip).is_ok_and(|l| l == Left::Nothing));
            if tips.iter().all(landed) {
                continue;
            }
            let branch = if named.len() == 1 { named.first().map(String::as_str) } else { None };
            out.push(Unrecorded {
                milestone: m.label.clone(), title: m.title.clone(), owner: m.owner.clone(), command: to_record(&m.label, branch, &p.top),
                several: if named.len() > 1 { named.clone() } else { vec![] },
            });
        }
        Ok(out)
    }
}

/// there was work beneath a milestone, some of it was done, and nothing is waiting to run or running
fn at_rest(below: &[Task]) -> bool {
    below.iter().any(|t| t.status == "done") && !below.iter().any(|t| t.status == "todo" || t.status == "running")
}

pub(crate) fn commits(n: usize) -> String {
    format!("{n} commit{}", if n == 1 { "" } else { "s" })
}

/// the first three of some commits
fn first(all: &[String]) -> String {
    let more = if all.len() > 3 { format!(", and {} more", all.len() - 3) } else { String::new() };
    format!("{}{more}", all.iter().take(3).cloned().collect::<Vec<_>>().join(", "))
}
