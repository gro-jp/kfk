//! every ticket at once: the whole tree in one read, with each ticket's lane, hold and counts
use crate::lane::{lane, Lane, BOARD};
use anyhow::Result;
use kfk_store::{Store, Task};
use std::collections::{HashMap, HashSet};

pub struct Item {
    pub task: Task,
    pub lane: Lane,
    /// it, or a ticket above it, is paused
    pub held: bool,
    /// it, or something beneath it, waits for a decision of the owner; true also while it stands in Paused
    pub asks: bool,
    /// the tickets directly under it, as indexes into `Forest::items`, oldest first
    pub kids: Vec<usize>,
    /// how many of those are done, and how many there are (cancelled ones aside)
    pub done: usize,
    pub total: usize,
    /// tasks at or under it that an agent is on now
    pub running: usize,
    /// the label of the ticket it is under, and of the goal and the milestone above it
    pub parent: Option<String>,
    pub goal: Option<String>,
    pub milestone: Option<String>,
    /// attempts made on it, and the weighted tokens of every attempt on it and beneath it
    pub runs: i64,
    pub weighted: i64,
}

impl Item {
    /// 1 for a goal, 2 for a milestone, 3 for a task, 4 for a sub task
    pub fn level(&self) -> usize {
        level(&self.task.kind)
    }
}

pub fn level(kind: &str) -> usize {
    match kind {
        "goal" => 1,
        "milestone" => 2,
        "sub" => 4,
        _ => 3,
    }
}

/// A label as a key that sorts the way a person counts: by kind, then by each number (`T-9` before `T-10`,
/// `T-2.1` after `T-2`).
pub fn label_key(label: &str) -> String {
    let (kind, nums) = label.split_once('-').unwrap_or(("", label));
    let rank = match kind { "G" => 1, "M" => 2, _ => 3 };
    format!("{rank}{}", nums.split('.').map(|n| format!(".{:0>8}", n)).collect::<String>())
}

pub struct Forest {
    pub items: Vec<Item>,
    /// the tickets with nothing above them, oldest first
    pub top: Vec<usize>,
}

impl Forest {
    pub fn find(&self, label: &str) -> Option<&Item> {
        self.items.iter().find(|i| i.task.label == label)
    }
}

pub fn forest(s: &Store) -> Result<Forest> {
    let (all, totals) = (s.all_tasks()?, s.run_totals()?);
    let at: HashMap<i64, usize> = all.iter().enumerate().map(|(i, t)| (t.id, i)).collect();
    let up = |i: usize| all[i].parent.and_then(|p| at.get(&p)).copied();
    let mut kids: Vec<Vec<usize>> = vec![vec![]; all.len()];
    let mut top = vec![];
    for i in 0..all.len() {
        match up(i) {
            Some(p) => kids[p].push(i),
            None => top.push(i),
        }
    }
    let mut items = vec![];
    for (i, t) in all.iter().enumerate() {
        // what is above it, nearest first, and everything beneath it; neither walk can go round in a circle
        let (mut above, mut next) = (vec![], up(i));
        while let Some(p) = next.filter(|p| *p != i && !above.contains(p)) {
            above.push(p);
            next = up(p);
        }
        // `under` is what still says where it stands: what an agent is on, wherever it is; otherwise nothing
        // dropped, nothing under a dropped ticket, and nothing left open under a ticket closed as done (the rule
        // of `lane::live`)
        let (mut below, mut under, mut seen) = (vec![], vec![], HashSet::from([i]));
        let mut todo: Vec<(usize, bool, bool)> = kids[i].iter().map(|k| (*k, true, false)).collect();
        while let Some((k, counts, shut)) = todo.pop() {
            if seen.insert(k) {
                let (counts, done) = (counts && all[k].status != "cancelled", all[k].status == "done");
                below.push(k);
                if all[k].status == "running" || (counts && (done || !shut)) {
                    under.push(&all[k]);
                }
                todo.extend(kids[k].iter().map(|x| (*x, counts, shut || done)));
            }
        }
        let held = t.paused || above.iter().any(|a| all[*a].paused);
        let live: Vec<&Task> = kids[i].iter().map(|k| &all[*k]).filter(|k| k.status != "cancelled").collect();
        let of = |kind: &str| above.iter().map(|a| &all[*a]).find(|a| a.kind == kind).map(|a| a.label.clone());
        let own = totals.get(&t.id).copied().unwrap_or((0, 0));
        items.push(Item {
            lane: lane(t, &under, held),
            held,
            asks: lane(t, &under, false) == Lane::NeedsYou,
            done: live.iter().filter(|k| k.status == "done").count(),
            total: live.len(),
            running: under.iter().copied().chain(std::iter::once(t)).filter(|k| k.status == "running").count(),
            parent: up(i).map(|p| all[p].label.clone()),
            goal: of("goal"),
            milestone: of("milestone"),
            runs: own.0,
            weighted: own.1 + below.iter().map(|k| totals.get(&all[*k].id).map(|x| x.1).unwrap_or(0)).sum::<i64>(),
            kids: kids[i].clone(),
            task: t.clone(),
        });
    }
    Ok(Forest { items, top })
}

/// The board: per lane, left to right, the tickets of the first `levels` levels (1 = goals only, 4 = everything),
/// the most recently changed first. A task that stands alone, with no milestone above it, is on the board as soon
/// as milestones are: nothing else would show it. Dropped tickets are not on it.
pub fn board(f: &Forest, levels: usize) -> Vec<(Lane, Vec<&Item>)> {
    let levels = levels.clamp(1, 4);
    BOARD.iter().map(|l| {
        let mut v: Vec<&Item> = f.items.iter().filter(|i| i.lane == *l && (i.level() <= levels || (levels >= 2 && i.parent.is_none()))).collect();
        v.sort_by(|a, b| b.task.updated.total_cmp(&a.task.updated).then(b.task.id.cmp(&a.task.id)));
        (*l, v)
    }).collect()
}
