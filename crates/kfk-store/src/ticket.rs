//! the four levels of a ticket (goal, milestone, task, sub task): their labels, what a typed reference means, and
//! the adoption of tickets written before the levels existed
use crate::{model::Task, rows, Store};
use anyhow::{anyhow, bail, Result};
use rusqlite::{params, OptionalExtension};

pub const KINDS: [&str; 4] = ["goal", "milestone", "task", "sub"];

pub fn kind_name(kind: &str) -> &'static str {
    match kind {
        "goal" => "goal",
        "milestone" => "milestone",
        "sub" => "sub task",
        _ => "task",
    }
}

/// The kind of a new ticket: the one asked for (`""` = not said), else one level below its parent, else a task.
/// A goal holds milestones, a milestone holds tasks, a task holds sub tasks; a milestone or a task may also stand
/// alone.
pub fn kind_for(asked: &str, parent: Option<&str>) -> Result<&'static str> {
    if !asked.is_empty() && !KINDS.contains(&asked) {
        bail!("kind is one of goal, milestone, task, sub (got {asked:?})");
    }
    Ok(match (asked, parent) {
        ("goal", None) => "goal",
        ("milestone", None | Some("goal")) | ("", Some("goal")) => "milestone",
        ("task" | "", None | Some("milestone")) => "task",
        ("sub" | "", Some("task")) => "sub",
        (k, p) => bail!(
            "{} cannot go {}: a goal holds milestones, a milestone holds tasks, a task holds sub tasks",
            if k.is_empty() { "a ticket".to_string() } else { format!("a {}", kind_name(k)) },
            p.map(|p| format!("under a {}", kind_name(p))).unwrap_or_else(|| "on its own".into())
        ),
    })
}

/// What someone typed, as a label: `G-3`, `g3`, `M-5`, `T-7`, `T7`, `7`, `T-7.2`, `7.2`. A bare number is a task.
pub fn canon(typed: &str) -> Option<String> {
    let r = typed.trim();
    let (letter, rest) = match r.chars().next()? {
        c @ ('G' | 'g' | 'M' | 'm' | 'T' | 't') => (c.to_ascii_uppercase(), &r[1..]),
        _ => ('T', r),
    };
    let parts: Vec<u64> = rest.strip_prefix('-').unwrap_or(rest).split('.').map(|p| p.parse().ok().filter(|_| p.bytes().all(|b| b.is_ascii_digit()))).collect::<Option<_>>()?;
    (letter == 'T' || parts.len() == 1).then(|| format!("{letter}-{}", parts.iter().map(|n| n.to_string()).collect::<Vec<_>>().join(".")))
}

impl Store {
    /// the ticket someone means by `G-1`, `M-2`, `T-3`, `T-3.1` (or `3`, `T3`), or by the label it had before
    pub fn find(&self, typed: &str) -> Result<Task> {
        let label = canon(typed).ok_or_else(|| anyhow!("no ticket {typed:?}: a ticket is written G-1, M-2, T-3 or T-3.1"))?;
        self.c.query_row("select * from tasks where label=?1 or old=?1 order by label=?1 desc limit 1", [&label], rows::task).optional()?.ok_or_else(|| anyhow!("no ticket {label}"))
    }

    /// the next free number for a ticket of `kind`; a number once written as `T<n>` is never given to another task
    pub(crate) fn next_num(&self, kind: &str, parent: Option<i64>) -> Result<i64> {
        Ok(match kind {
            "sub" => self.c.query_row("select coalesce(max(num),0)+1 from tasks where parent=?1", [parent], |r| r.get(0))?,
            "task" => self.c.query_row("select coalesce(max(n),0)+1 from (select num n from tasks where kind='task' union all select cast(substr(old,3) as integer) from tasks where old!='')", [], |r| r.get(0))?,
            _ => self.c.query_row("select coalesce(max(num),0)+1 from tasks where kind=?1", [kind], |r| r.get(0))?,
        })
    }

    pub(crate) fn label_for(&self, kind: &str, num: i64, parent: Option<&Task>) -> String {
        match (kind, parent) {
            ("goal", _) => format!("G-{num}"),
            ("milestone", _) => format!("M-{num}"),
            ("sub", Some(p)) => format!("{}.{num}", p.label),
            _ => format!("T-{num}"),
        }
    }

    /// Tickets written before the levels existed get a kind and a label, once. A ticket on top was a stream and
    /// becomes a milestone (`M-1`, ...) that remembers its old label; but one that holds nothing and that agents
    /// ran, or that no orchestrator owns, was a task added by hand, and stays a task. A ticket under a stream
    /// becomes a task and keeps its number, so its branch and worktree keep their names; anything deeper becomes a
    /// sub task.
    pub(crate) fn adopt(&self) -> Result<()> {
        if self.c.query_row("select count(*) from tasks where kind=''", [], |r| r.get::<_, i64>(0))? == 0 {
            return Ok(());
        }
        self.tx(|| {
            for (id, parent) in self.list("select id,parent from tasks where kind='' order by id", [], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, Option<i64>>(1)?)))? {
                let above = parent.and_then(|p| self.task(p).ok());
                let by_hand: bool = self.c.query_row("select not exists(select 1 from tasks where parent=?1) and (exists(select 1 from runs where task=?1) or coalesce(owner,'')='') from tasks where id=?1", [id], |r| r.get(0))?;
                let kind = match above.as_ref().map(|p| p.kind.as_str()) {
                    None if by_hand => "task",
                    None | Some("goal") => "milestone",
                    Some("milestone") => "task",
                    Some(_) => "sub",
                };
                let free = kind == "task" && self.find(&format!("T-{id}")).is_err();
                let num = if free { id } else { self.next_num(kind, parent)? };
                self.c.execute("update tasks set kind=?1, num=?2, label=?3, old=?4 where id=?5", params![kind, num, self.label_for(kind, num, above.as_ref()), if free { String::new() } else { format!("T-{id}") }, id])?;
            }
            Ok(())
        })
    }
}
