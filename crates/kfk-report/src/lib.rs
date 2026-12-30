//! delivery and token numbers over a period: what passed, what it cost, and how much of it was coordination
mod brief;
mod contexts;
mod limits;
mod period;
mod trend;
pub use brief::*;
pub use contexts::*;
pub use limits::*;
pub use period::*;
pub use trend::*;

use anyhow::Result;
use kfk_store::{Spend, Store, TaskFilter};
use std::collections::BTreeMap;

/// agent runs of one task class on one model/effort
#[derive(Default, Debug, Clone, PartialEq, serde::Serialize)]
pub struct Rung {
    pub class: String,
    pub model: String,
    pub runs: i64,
    pub pass: i64,
    pub fail: i64,
    pub limit: i64,
    /// attempts whose check said "not yet" until its time was up, or that what it needs is not there: the agent's
    /// work was not at fault, and they are counted neither way
    pub set_aside: i64,
    pub weighted: i64,
    pub secs: i64,
}

impl Rung {
    pub fn pass_rate(&self) -> i64 {
        100 * self.pass / (self.pass + self.fail).max(1)
    }
}

/// a milestone touched in the period: how many of its tasks are done and what everything beneath it has cost
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct MilestoneLine {
    pub label: String,
    pub status: String,
    pub owner: String,
    pub done: i64,
    pub children: i64,
    pub weighted: i64,
    pub title: String,
}

/// The reviews in the period (the tasks that say what they review, `kfk task add --reviews`): what they took, and
/// how many rounds of review the pieces of work they read have had by now (`kfk_store::Review`).
#[derive(Default, Debug, Clone, PartialEq, serde::Serialize)]
pub struct Reviews {
    pub runs: i64,
    pub weighted: i64,
    /// the pieces of work that were reviewed in the period
    pub pieces: i64,
    /// the piece with the most rounds of review, and how many
    pub most: Option<(String, i64)>,
    /// the pieces on which changes were asked `kfk_store::ROUNDS` times or more
    pub sent_back: Vec<String>,
}

#[derive(Default, Debug, Clone, serde::Serialize)]
pub struct Summary {
    pub since: f64,
    /// what passed and what it took, counted as for the Analytics page (`Column`)
    pub whole: Column,
    /// what the agent runs cost by Claude Code's estimate, in dollars at list price; and the part of it on API keys
    pub cost: f64,
    pub cost_key: f64,
    /// how many of the runs were on an API key
    pub on_key: i64,
    pub rungs: Vec<Rung>,
    pub spend: Vec<Spend>,
    pub milestones: Vec<MilestoneLine>,
    /// how the sessions of the nodes went
    pub contexts: Vec<NodeContext>,
    /// agent runs that were compacted at least once, and how often all of them were
    pub compacted_runs: i64,
    pub run_compactions: i64,
    pub reviews: Reviews,
}

/// How many were at work at once between `since` and `now`, by when each began and ended: on average, and at the
/// most. Each counts for the part of it that lies in the period.
pub fn at_once(spans: &[(f64, f64)], since: f64, now: f64) -> (f64, i64) {
    let within: Vec<(f64, f64)> = spans.iter().map(|(a, b)| (a.max(since), b.min(now))).filter(|(a, b)| b > a).collect();
    let mut edges: Vec<(f64, i64)> = within.iter().flat_map(|(a, b)| [(*a, 1), (*b, -1)]).collect();
    // (at one moment an end comes before a beginning: one that takes the place of another is not one more)
    edges.sort_by(|x, y| x.0.total_cmp(&y.0).then(x.1.cmp(&y.1)));
    let (mut at, mut most) = (0, 0);
    for (_, step) in edges {
        at += step;
        most = most.max(at);
    }
    (within.iter().map(|(a, b)| b - a).sum::<f64>() / (now - since).max(1.0), most)
}

/// The numbers of the time from `since` (`begins`) to `now`, and what is under them. An attempt counts, with all it
/// used, where it ended.
pub fn summarise(s: &Store, since: f64, now: f64) -> Result<Summary> {
    let runs = s.runs_ended(since, now)?;
    let mut agg: BTreeMap<(String, String), Rung> = BTreeMap::new();
    // (of each task that ran: its class, and what it reviews where it is a review)
    let mut classes: BTreeMap<i64, (String, Option<i64>)> = BTreeMap::new();
    let (mut reviews, mut pieces) = (Reviews::default(), std::collections::BTreeSet::new());
    for r in &runs {
        let (class, piece) = classes.entry(r.task).or_insert_with(|| s.task(r.task).map(|t| (t.class, t.reviews)).unwrap_or_default()).clone();
        if let Some(piece) = piece {
            reviews.runs += 1;
            reviews.weighted += r.weighted();
            pieces.insert(piece);
        }
        let model = format!("{}/{}", r.model, r.effort);
        let a = agg.entry((class.clone(), model.clone())).or_insert_with(|| Rung { class, model, ..Default::default() });
        a.runs += 1;
        a.weighted += r.weighted();
        // (the time an attempt waited for something outside is not its agent's time)
        a.secs += (r.pending_since.or(r.ended).unwrap_or(now) - r.started).max(0.0) as i64;
        match r.status.as_str() {
            "pass" => a.pass += 1,
            "fail" if matches!(r.check_rc, Some(75) | Some(69)) => a.set_aside += 1,
            "fail" => a.fail += 1,
            "limit" => a.limit += 1,
            _ => {}
        }
    }
    // (how the pieces that were reviewed in the period stand: by every round they have had, whenever)
    reviews.pieces = pieces.len() as i64;
    for piece in pieces {
        let (label, (had, asked)) = (s.task(piece)?.label, kfk_store::rounds(&s.reviews_of(piece)?));
        if asked >= kfk_store::ROUNDS {
            reviews.sent_back.push(label.clone());
        }
        if had > reviews.most.as_ref().map_or(0, |m| m.1) {
            reviews.most = Some((label, had));
        }
    }
    // (the whole hours that begin in the period, as in `whole`: one that began before it is not of it)
    let spend = s.spend_since((since / 3600.0).ceil() * 3600.0)?;
    let mut milestones = vec![];
    for t in s.tasks(&TaskFilter { kind: Some("milestone".into()), limit: 500, ..Default::default() })?.into_iter().filter(|t| t.updated > since) {
        let below = s.descendants(t.id)?;
        let mut w = 0;
        for k in &below {
            w += s.runs_of(k.id)?.iter().map(|r| r.weighted()).sum::<i64>();
        }
        let tasks: Vec<_> = below.iter().filter(|k| k.kind == "task").collect();
        milestones.push(MilestoneLine { label: t.label, status: t.status, owner: t.owner, done: tasks.iter().filter(|k| k.status == "done").count() as i64, children: tasks.len() as i64, weighted: w, title: t.title });
    }
    Ok(Summary {
        since,
        whole: column(s, since, now)?,
        cost: runs.iter().map(|r| r.cost).sum(),
        cost_key: runs.iter().filter(|r| r.on_key()).map(|r| r.cost).sum(),
        on_key: runs.iter().filter(|r| r.on_key()).count() as i64,
        rungs: agg.into_values().collect(),
        spend,
        milestones,
        contexts: contexts(s, since)?,
        compacted_runs: runs.iter().filter(|r| r.compactions > 0).count() as i64,
        run_compactions: runs.iter().map(|r| r.compactions).sum(),
        reviews,
    })
}
