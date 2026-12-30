//! the numbers of a period along time: a column for each hour, day or week of it, their sum, and the same stretch of
//! time one period earlier
//!
//! An attempt counts by when it ended: only then is it known how it went, and a column that is over does not change any
//! more.
use crate::at_once;
use anyhow::Result;
use kfk_store::{PastHour, PastRun, Store, SET_ASIDE};
use std::collections::BTreeMap;

/// what was used and what came of it in one stretch of time
#[derive(Default, Clone, Debug, PartialEq, serde::Serialize)]
pub struct Column {
    /// weighted tokens
    pub agents: i64,
    pub orchestrators: i64,
    pub cos: i64,
    /// the part of `agents` that reviews took
    pub review_tokens: i64,
    /// the attempts that ended, each in one of these four; `aside` are those that count neither way: set aside by
    /// their check, stopped, lost
    pub pass: i64,
    pub fail: i64,
    pub limit: i64,
    pub aside: i64,
    /// the part of `aside` that are reviews which asked for changes
    pub asked: i64,
    /// the tasks that passed for the first time, and the reviews that did, which are no task passed
    pub tasks: i64,
    pub reviews: i64,
    /// the tasks (not reviews) that got their first verdict ever, and those for which it was a pass
    pub judged: i64,
    pub first: i64,
    /// how many agents were at work at once, on average and at the most
    pub at_once: f64,
    pub at_most: i64,
}

impl Column {
    pub fn nodes(&self) -> i64 {
        self.orchestrators + self.cos
    }
    pub fn total(&self) -> i64 {
        self.agents + self.nodes()
    }
    pub fn runs(&self) -> i64 {
        self.pass + self.fail + self.limit + self.aside
    }
    /// weighted tokens for each task that passed, with the nodes'; `None` when none passed
    pub fn per_pass(&self) -> Option<i64> {
        (self.tasks > 0).then(|| self.total() / self.tasks)
    }
    pub fn per_pass_agents(&self) -> Option<i64> {
        (self.tasks > 0).then(|| self.agents / self.tasks)
    }
    /// in percent
    pub fn first_share(&self) -> Option<f64> {
        share(self.first, self.judged)
    }
    /// the share of all tokens that went to cos and the orchestrators, in percent
    pub fn coordination(&self) -> Option<f64> {
        share(self.nodes(), self.total())
    }
    pub fn review_share(&self) -> Option<f64> {
        share(self.review_tokens, self.agents)
    }

    fn add(&mut self, r: &PastRun) {
        self.agents += r.weighted;
        self.review_tokens += if r.review { r.weighted } else { 0 };
        let verdict = r.verdict();
        match verdict {
            Some(true) => self.pass += 1,
            Some(false) => self.fail += 1,
            None if r.status == "limit" => self.limit += 1,
            None => self.aside += 1,
        }
        self.asked += i64::from(r.review && r.status == "fail" && r.check_rc == Some(SET_ASIDE));
        if verdict == Some(true) && r.first_pass {
            *(if r.review { &mut self.reviews } else { &mut self.tasks }) += 1;
        }
        if verdict.is_some() && r.first_verdict && !r.review {
            self.judged += 1;
            self.first += i64::from(verdict == Some(true));
        }
    }
}

fn share(part: i64, whole: i64) -> Option<f64> {
    (whole > 0).then(|| 100.0 * part as f64 / whole as f64)
}

/// what a model was used for in the period: weighted tokens
#[derive(Default, Clone, Debug, PartialEq)]
pub struct ModelUse {
    pub model: String,
    pub agents: i64,
    pub nodes: i64,
}

impl ModelUse {
    pub fn total(&self) -> i64 {
        self.agents + self.nodes
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Trend {
    /// when the record begins
    pub begins: f64,
    /// when each column begins; each ends where the next begins, and the last is not over yet
    pub starts: Vec<f64>,
    /// the period reaches back to before the record, and its columns from before that were left out
    pub cut: bool,
    pub columns: Vec<Column>,
    /// all of the period
    pub whole: Column,
    /// the same stretch of time one period earlier; `None` where the record does not reach back so far
    pub before: Option<Column>,
    /// the most used first
    pub models: Vec<ModelUse>,
}

/// How long an attempt can hold a place among the agents, by the settings: its own time and that of its check. One
/// that was lost is on record as ended when kfk noticed, which can be a night later.
struct Longest {
    timeout_s: i64,
    check_s: i64,
}

impl Longest {
    fn left(&self, r: &PastRun, now: f64) -> f64 {
        let left = r.left.unwrap_or(now);
        let most = r.started + (r.timeout_s.unwrap_or(self.timeout_s) + self.check_s) as f64;
        if r.status == "lost" { left.min(most) } else { left }
    }
}

/// The columns that begin at `starts` (at least one) and last until `now`. `back` seconds earlier lies the stretch of
/// time they are compared with. `None`: nothing is on record.
pub fn trend(s: &Store, mut starts: Vec<f64>, back: f64, now: f64) -> Result<Option<Trend>> {
    let Some(begins) = s.record_begins()? else { return Ok(None) };
    let before = (begins <= starts[0] - back).then_some((starts[0] - back, (now - back).min(starts[0])));
    // (the column in which the record begins is the first that has something to show)
    let empty = starts.partition_point(|t| *t <= begins).saturating_sub(1);
    let starts = starts.split_off(empty);
    let since = before.map_or(starts[0], |(from, _)| from);
    let (runs, hours) = (s.past_runs(since)?, s.past_hours(since)?);
    let spans = spans(s, &runs, now);
    let edges: Vec<f64> = starts.iter().copied().chain([now]).collect();
    Ok(Some(Trend {
        begins,
        cut: empty > 0,
        columns: tally(&runs, &hours, &spans, &edges, begins),
        whole: tally(&runs, &hours, &spans, &[starts[0], now], begins).remove(0),
        before: before.map(|(from, to)| tally(&runs, &until(&hours, to), &spans, &[from, to], begins).remove(0)),
        models: by_model(&runs, &hours, starts[0], now),
        starts,
    }))
}

/// All of the time from `since` to `now` in one column: the headline of `trend`, for who needs no columns.
pub fn column(s: &Store, since: f64, now: f64) -> Result<Column> {
    let (runs, hours) = (s.past_runs(since)?, s.past_hours(since)?);
    Ok(tally(&runs, &hours, &spans(s, &runs, now), &[since, now], s.record_begins()?.unwrap_or(since)).remove(0))
}

/// from when until when each attempt held a place among the agents
fn spans(s: &Store, runs: &[PastRun], now: f64) -> Vec<(f64, f64)> {
    let longest = Longest { timeout_s: s.cfgi("timeout_s"), check_s: s.cfgi("check_timeout_s") };
    runs.iter().map(|r| (r.started, longest.left(r, now))).collect()
}

/// The hours of the nodes as they stood at `to`: an hour is on record as one number, and of the one that `to` lies in
/// only the part before it is taken. The hour that is under way now is on record in part as well, so what is used at
/// an even pace comes out as even.
fn until(hours: &[PastHour], to: f64) -> Vec<PastHour> {
    hours.iter().map(|h| PastHour { weighted: (h.weighted as f64 * ((to - h.at) / 3600.0).clamp(0.0, 1.0)) as i64, ..h.clone() }).collect()
}

/// One column between each edge and the next. What lies on an edge belongs to the column that begins there. An attempt
/// counts, with its tokens, where it ended, an hour of a node where it began; the headline of a period is made by this
/// too, with two edges, so it cannot say something else than its columns.
fn tally(runs: &[PastRun], hours: &[PastHour], spans: &[(f64, f64)], edges: &[f64], begins: f64) -> Vec<Column> {
    let mut columns = vec![Column::default(); edges.len() - 1];
    let place = |at: f64| edges.partition_point(|e| *e <= at).checked_sub(1).filter(|i| i + 1 < edges.len());
    for r in runs {
        if let Some(i) = r.ended.and_then(place) {
            columns[i].add(r);
        }
    }
    for h in hours {
        if let Some(i) = place(h.at) {
            *(if h.role == "cos" { &mut columns[i].cos } else { &mut columns[i].orchestrators }) += h.weighted;
        }
    }
    for (c, ends) in columns.iter_mut().zip(edges.windows(2)) {
        (c.at_once, c.at_most) = at_once(spans, ends[0].max(begins), ends[1]);
    }
    columns
}

fn by_model(runs: &[PastRun], hours: &[PastHour], from: f64, now: f64) -> Vec<ModelUse> {
    let mut models: BTreeMap<&str, (i64, i64)> = BTreeMap::new();
    for r in runs.iter().filter(|r| r.ended.is_some_and(|at| at >= from && at < now)) {
        models.entry(&r.model).or_default().0 += r.weighted;
    }
    for h in hours.iter().filter(|h| h.at >= from && h.at < now) {
        models.entry(&h.model).or_default().1 += h.weighted;
    }
    let mut models: Vec<ModelUse> = models.into_iter().map(|(model, (agents, nodes))| ModelUse { model: model.into(), agents, nodes }).filter(|m| m.total() > 0).collect();
    models.sort_by_key(|m| -m.total());
    models
}
