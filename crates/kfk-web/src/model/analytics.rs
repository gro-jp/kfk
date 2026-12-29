//! usage and its trends over a period: the numbers, and the charts made of them
use super::accounts::accounts;
use super::overview::agents;
use super::tree::{board, forest};
use crate::chart::{period, Chart, Form, Series, Time, Unit, PERIODS, USUAL};
use crate::i18n::format::{qty, short};
use crate::i18n::{msg, number, percent, tr};
use crate::lane::Lane;
use crate::probe::Probe;
use anyhow::Result;
use kfk_report::{Column, Trend};
use kfk_store::Store;
use kfk_util::now;

/// how the fleet stands now, whatever the period
pub struct Now {
    /// nodes that are up; `None`: tmux gives no answer
    pub up: Option<usize>,
    pub nodes: usize,
    pub busy: usize,
    /// attempts that are not over: the agents at work, and those whose check says "not yet"
    pub open: usize,
    pub max_agents: i64,
    /// tickets of the board in the two lanes that want somebody: goals, milestones, and tasks that stand alone
    pub stuck: usize,
    pub needs: usize,
    /// accounts that agents may go to, and those of them with a window that is full
    pub accounts: usize,
    pub full: usize,
}

pub struct Analytics {
    pub days: u64,
    pub now: Now,
    /// `None`: nothing is on record yet
    pub shown: Option<Shown>,
}

pub struct Shown {
    pub trend: Trend,
    pub time: Time,
    pub charts: Vec<Chart>,
}

/// `days`: the period, as the address says it; anything else than one there is means the usual one
pub fn analytics(s: &Store, p: &dyn Probe, days: Option<&String>) -> Result<Analytics> {
    let days = days.and_then(|d| d.parse().ok()).filter(|d| PERIODS.contains(d)).unwrap_or(USUAL);
    let (t, fleet) = (now(), standing(s, p)?);
    let (time, back) = period(days, t);
    let shown = kfk_report::trend(s, time.starts, back, t)?.map(|trend| {
        let charts = charts(&trend, days, &fleet);
        Shown { time: Time { step: time.step, starts: trend.starts.clone() }, trend, charts }
    });
    Ok(Analytics { days, now: fleet, shown })
}

fn standing(s: &Store, p: &dyn Probe) -> Result<Now> {
    let (seats, forest) = (s.seats()?, forest(s)?);
    let lanes = board(&forest, 2);
    let count = |lane: Lane| lanes.iter().filter(|l| l.0 == lane).map(|l| l.1.len()).sum();
    let on: Vec<_> = accounts(s)?.into_iter().filter(|a| a.on()).collect();
    Ok(Now {
        up: p.fleet_up(s).map(|_| seats.iter().filter(|x| p.node_state(s, x) == "up").count()),
        nodes: seats.len(),
        busy: agents(s)?.len(),
        open: s.running()?.len(),
        max_agents: s.cfgi("max_agents"),
        stuck: count(Lane::Stuck),
        needs: count(Lane::NeedsYou),
        accounts: on.len(),
        full: on.iter().filter(|a| a.windows.iter().any(|w| w.full)).count(),
    })
}

fn charts(t: &Trend, days: u64, fleet: &Now) -> Vec<Chart> {
    // (true under every heading: a period can hold a lot and no passed task)
    const NONE: &str = "None in this period.";
    let whole = &t.whole;
    let some = |shown: bool, sentence: String| shown.then_some(sentence);
    let counts = |key, name, of: fn(&Column) -> i64| Series { key, name, whole: number(of(whole)), values: t.columns.iter().map(|c| Some(of(c) as f64)).collect() };
    let tokens = |key, name, of: fn(&Column) -> i64| Series { whole: qty(of(whole)), ..counts(key, name, of) };
    let stacked = |key, title, series, says: [Option<String>; 2]| Chart { key, title, says: says.into_iter().flatten().collect(), form: Form::Stacked, unit: Unit::Whole, series, limit: None, beside: None, empty: NONE };
    let mut charts = vec![
        stacked(
            "tasks",
            "Tasks passed",
            vec![counts("first", "At the first try", |c| c.first), counts("later", "After more tries", |c| c.tasks - c.first)],
            [None, None],
        ),
        stacked(
            "tokens",
            "Weighted tokens by role",
            vec![tokens("agents", "Agents", |c| c.agents), tokens("orch", "Orchestrators", |c| c.orchestrators), tokens("cos", "cos", |c| c.cos)],
            [
                some(fleet.open > 0, msg("The tokens of a run are added when it ends, its check included. Not over yet: {count}.", &[("count", &number(fleet.open as i64))])),
                // (more than half a percent, or it would say 0%)
                whole.review_share().filter(|share| *share > 0.5).map(|share| msg("Reviews took {share} of what the agents used.", &[("share", &percent(share, 0))])),
            ],
        ),
        stacked(
            "runs",
            "Agent runs by outcome",
            vec![counts("pass", "Pass", |c| c.pass), counts("fail", "Fail", |c| c.fail), counts("limit", "Limit", |c| c.limit), counts("aside", "Set aside or cut short", |c| c.aside)],
            [some(whole.asked > 0, msg("Reviews that asked for changes, among those set aside: {count}.", &[("count", &number(whole.asked))])), None],
        ),
        Chart {
            key: "busy",
            title: "Agents at work at once",
            says: some(whole.at_most > 0, tr("An average counts idle hours too.").into()).into_iter().collect(),
            form: Form::Lines,
            unit: Unit::Tenth,
            series: vec![
                Series { key: "plain", name: "At most", whole: number(whole.at_most), values: t.columns.iter().map(|c| Some(c.at_most as f64)).collect() },
                Series { key: "agents", name: "On average", whole: short(whole.at_once, 0.0), values: t.columns.iter().map(|c| Some(c.at_once)).collect() },
            ],
            limit: Some(fleet.max_agents as f64),
            beside: None,
            empty: NONE,
        },
    ];
    // (not by the hour: what was used in one hour and what passed in it have little to do with each other)
    if days > 1 {
        let over = t.columns.len() - 1;
        let values: Vec<Option<f64>> = t.columns.iter().enumerate().map(|(i, c)| c.per_pass().filter(|_| i < over).map(|n| n as f64)).collect();
        charts.push(Chart {
            key: "price",
            title: "Weighted tokens per passed task",
            says: some(values.iter().any(Option::is_some), tr("The column that is still filling has no value, nor has one in which no task passed.").into()).into_iter().collect(),
            form: Form::Lines,
            unit: Unit::Whole,
            series: vec![Series { key: "plain", name: "per passed task", whole: String::new(), values }],
            limit: None,
            beside: Some(("Tasks passed", t.columns.iter().map(|c| c.tasks).collect())),
            empty: "No value yet: no task has passed in a column that is over.",
        });
    }
    charts
}
