//! Where the open work stands, as the store has it: every open milestone by what it waits for, and every task that
//! is to do beneath one by why it has not begun. It is the rule a loop starts tasks by (`leaves`, `exec_stream`),
//! asked of every open milestone at once. No model reads the tickets for it.
use crate::prelude::*;
use kfk_store::TaskFilter;
use std::collections::{BTreeMap, HashMap, HashSet};

/// Where an open milestone stands. `standing` says which of these holds; they are listed from the one where the
/// most is happening to the one where the least is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stand {
    /// an agent is on a task beneath it
    AtWork,
    /// a task beneath it could begin now
    CanStart,
    /// what is to do beneath it waits for a ticket that is to do or at work; or nothing is beneath it yet, and it
    /// waits for such a ticket itself
    Waits,
    /// it is paused, or a ticket over it is, or what is to do beneath it is
    Paused,
    /// it is blocked or failed itself
    SetAside,
    /// what is open beneath it is blocked or failed, or waits behind such a ticket
    Stuck,
    /// nothing beneath it is left to run or to mend, and it is not closed
    Finished,
    /// nothing is beneath it yet, and it waits for no other ticket
    NotCut,
}

impl Stand {
    /// in words, after how many milestones stand so
    pub fn words(self) -> &'static str {
        match self {
            Stand::AtWork => "at work",
            Stand::CanStart => "with a task that can start",
            Stand::Waits => "waiting for another ticket",
            Stand::Paused => "paused",
            Stand::SetAside => "blocked or failed themselves",
            Stand::Stuck => "with only blocked or failed work left",
            Stand::Finished => "finished beneath and not closed",
            Stand::NotCut => "not cut into tasks yet",
        }
    }
}

/// Why a task that is to do beneath an open milestone has not begun, from the one that is nearest to beginning to
/// the one that is furthest from it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Why {
    /// it could begin now, and a loop runs a ticket over it: it begins as soon as an agent is free
    Ready,
    /// it could begin now, and no loop runs a ticket over it: `kfk exec` starts one
    NoLoop,
    /// it waits for a ticket that an agent is on
    BehindWork,
    /// it waits for a ticket that is to do
    BehindTodo,
    /// it waits for a ticket that is blocked, failed, cancelled or gone: as things are, it never begins
    BehindStuck,
    /// it is paused, or a ticket over it is
    Paused,
    /// it has no spec, no definition of done or no check
    NotWhole,
}

impl Why {
    /// in words, after how many tasks it holds for
    pub fn words(self) -> &'static str {
        match self {
            Why::Ready => "can start, and a loop is there to start them",
            Why::NoLoop => "can start, and no loop runs them",
            Why::BehindWork => "wait for a ticket that is at work",
            Why::BehindTodo => "wait for a ticket that is to do",
            Why::BehindStuck => "wait for a ticket that is blocked, failed or cancelled",
            Why::Paused => "paused",
            Why::NotWhole => "without a spec, a definition of done or a check",
        }
    }
}

/// an open milestone and where it stands
#[derive(Debug, Clone)]
pub struct Mile {
    pub task: Task,
    pub stand: Stand,
    /// when it, or a ticket beneath it, last changed
    pub still: f64,
    /// of each task that is to do beneath it, why it has not begun
    pub todo: Vec<Why>,
}

/// where the open work stands: the open milestones, the oldest first
#[derive(Debug, Clone, Default)]
pub struct Standing {
    pub miles: Vec<Mile>,
}

impl Standing {
    /// the milestones that stand each way, in the order of `Stand`; of those that stand one way, the one that has
    /// stood still the longest is first
    pub fn by_stand(&self) -> Vec<(Stand, Vec<&Mile>)> {
        let mut by: BTreeMap<Stand, Vec<&Mile>> = BTreeMap::new();
        for m in &self.miles {
            by.entry(m.stand).or_default().push(m);
        }
        by.values_mut().for_each(|v| v.sort_by(|a, b| a.still.total_cmp(&b.still)));
        by.into_iter().collect()
    }
    /// how many tasks have not begun for each reason, in the order of `Why`
    pub fn by_why(&self) -> Vec<(Why, usize)> {
        let mut by: BTreeMap<Why, usize> = BTreeMap::new();
        for w in self.miles.iter().flat_map(|m| &m.todo) {
            *by.entry(*w).or_default() += 1;
        }
        by.into_iter().collect()
    }
    /// one line: how many milestones are open, and how many stand each way
    pub fn line(&self) -> String {
        let each = self.by_stand().into_iter().map(|(st, v)| format!(" | {} {}", v.len(), st.words())).collect::<String>();
        format!("open milestones: {}{each}", self.miles.len())
    }
    /// one line: how many tasks are to do beneath them, and how many have not begun for each reason
    pub fn todo_line(&self) -> String {
        let each = self.by_why().into_iter().map(|(w, n)| format!(" | {n} {}", w.words())).collect::<String>();
        format!("tasks to do beneath them: {}{each}", self.miles.iter().map(|m| m.todo.len()).sum::<usize>())
    }
}

/// Where every open milestone stands (one that is neither done nor cancelled), and why each task that is to do
/// beneath one has not begun. `alive` says of a loop on record whether its process still runs
/// (`kfk_util::alive_as`).
///
/// A task that is to do is paused where it or a ticket over it is, and not whole without a spec, a definition of
/// done or a check. Else it can start once every ticket it waits for is done: its own dependencies and those of
/// every ticket over it, as for a loop. Until then it waits behind the worst of them: one that is blocked, failed,
/// cancelled or gone, else one that is to do, else one that is at work.
///
/// A milestone is at work while an agent is on a task beneath it. Else it is paused where it or a ticket over it
/// is. Else a task beneath it can start. Else it is set aside where it is blocked or failed itself. Where nothing
/// is beneath it, it stands as a task would that waited for what the milestone and the tickets over it wait for:
/// its turn has not come while one of those is not done, and only else is it not cut yet. Else it stands as the
/// best of what is to do beneath it does: waiting for a ticket that can still be done, then paused, then stuck;
/// and stuck too where nothing is to do and a ticket beneath it is blocked or failed (unless a closed ticket is
/// over that one: then nobody waits for it). What is left is finished beneath: every ticket there is closed, or
/// only waits to be closed itself.
///
/// A fleet that is held (`kfk down`) is not looked at: what could start is said to, as if the fleet were up.
pub fn standing(s: &Store, alive: &dyn Fn(i64, Option<i64>) -> bool) -> Result<Standing> {
    let loops: HashSet<i64> = s.exec_loops()?.into_iter().filter(|l| alive(l.pid, l.born)).map(|l| l.task).collect();
    let at_work: HashSet<i64> = s.running()?.into_iter().map(|r| r.task).collect();
    let open = |t: &Task| t.status != "done" && t.status != "cancelled";
    let mut out = Standing::default();
    for m in s.tasks(&TaskFilter { kind: Some("milestone".into()), limit: i64::MAX, ..Default::default() })?.into_iter().filter(open) {
        let below = s.descendants(m.id)?;
        let above: Vec<Task> = std::iter::once(m.clone()).chain(s.ancestors(m.id)?).collect();
        let by: HashMap<i64, &Task> = below.iter().map(|k| (k.id, k)).collect();
        // the tickets over one that is beneath the milestone, up to the milestone itself (and no more steps than
        // there are tickets, should tickets somehow hold each other)
        let over = |k: &Task| std::iter::successors(k.parent, |p| by.get(p).and_then(|a| a.parent)).take(below.len() + 1).collect::<Vec<i64>>();
        // how a ticket that is waited for stands, wherever it is; one that is gone is never done
        let status = |id: i64| by.get(&id).map(|k| k.status.clone()).or_else(|| s.task(id).ok().map(|t| t.status)).unwrap_or_default();
        // behind which of the tickets it waits for a ticket stands: the worst of those that are not done, if any
        let behind = |deps: &[i64]| {
            let unmet: Vec<String> = deps.iter().map(|d| status(*d)).filter(|st| st != "done").collect();
            if unmet.is_empty() {
                None
            } else if unmet.iter().any(|st| st != "todo" && st != "running") {
                Some(Why::BehindStuck)
            } else if unmet.iter().any(|st| st == "todo") {
                Some(Why::BehindTodo)
            } else {
                Some(Why::BehindWork)
            }
        };
        let mut todo = vec![];
        for l in leaves(&below, &above).iter().filter(|l| l.task.status == "todo") {
            todo.push(if l.held {
                Why::Paused
            } else if !l.task.runnable() {
                Why::NotWhole
            } else if let Some(why) = behind(&l.deps) {
                why
            } else if above.iter().map(|a| a.id).chain(over(l.task)).any(|id| loops.contains(&id)) {
                // a loop runs it where one is alive for the milestone, a ticket over that, or a task it is a part of
                Why::Ready
            } else {
                Why::NoLoop
            });
        }
        let has = |any: &[Why]| todo.iter().any(|w| any.contains(w));
        let aside = |k: &Task| (k.status == "blocked" || k.status == "failed") && over(k).iter().all(|id| by.get(id).is_none_or(|a| open(a)));
        let stand = if below.iter().any(|k| k.status == "running" || at_work.contains(&k.id)) {
            Stand::AtWork
        } else if above.iter().any(|a| a.paused) {
            Stand::Paused
        } else if has(&[Why::Ready, Why::NoLoop]) {
            Stand::CanStart
        } else if m.status == "blocked" || m.status == "failed" {
            Stand::SetAside
        } else if below.is_empty() {
            match behind(&above.iter().flat_map(|a| a.dep_ids()).collect::<Vec<_>>()) {
                None => Stand::NotCut,
                Some(Why::BehindStuck) => Stand::Stuck,
                Some(_) => Stand::Waits,
            }
        } else if has(&[Why::BehindWork, Why::BehindTodo]) {
            Stand::Waits
        } else if has(&[Why::Paused]) {
            Stand::Paused
        } else if has(&[Why::BehindStuck, Why::NotWhole]) || below.iter().any(aside) {
            Stand::Stuck
        } else {
            Stand::Finished
        };
        let still = below.iter().map(|k| k.updated).fold(m.updated, f64::max);
        out.miles.push(Mile { task: m, stand, still, todo });
    }
    Ok(out)
}
