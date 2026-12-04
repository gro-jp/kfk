//! the text an agent starts from
use crate::prelude::*;

pub fn prompt(s: &Store, t: &Task, rid: i64, wd: &str) -> String {
    let mut p = format!("{}\n# Task {}: {}\n\n## Spec\n{}\n\n## Done when\n{}\n", kfk_roles::AGENT, t.label, t.title, t.spec.trim(), t.dod.trim());
    for (head, text) in [("Test cases", &t.tests), ("Evaluation criteria", &t.eval)] {
        if !text.trim().is_empty() {
            p += &format!("\n## {head}\n{}\n", text.trim());
        }
    }
    p += &format!("\n## Check (kfk runs this in {wd} after you exit; exit 0 = pass, 75 = your work is done and what it waits for has not settled: kfk runs it again)\n    {}\n", t.chk.trim());
    // (a place is told by the last two parts of its path: a data home that was moved has the same ones elsewhere)
    let place = |p: &str| std::path::Path::new(p).components().rev().take(2).map(|c| c.as_os_str().to_os_string()).collect::<Vec<_>>();
    let before = s.runs_of(t.id).unwrap_or_default().into_iter().rfind(|r| r.id < rid && r.pid.is_some());
    if let Some(b) = before.filter(|b| place(&b.wd) != place(wd)) {
        p += &format!("\n## An earlier attempt worked in another place\nIt worked in {}. What it did not commit on the task's branch is only there: look, but do not work there.\n", b.wd);
    }
    if let Ok(Some((dir, at))) = s.last_failed(t.id, rid) {
        if let Ok(log) = fs::read_to_string(format!("{dir}/check.log")) {
            let left = if place(&at) == place(wd) { "left this work tree and failed the check" } else { "failed the check" };
            p += &format!("\n## A previous attempt {left}. Its output (tail):\n```\n{}\n```\nFix what it shows; do not start over unless the approach is wrong.\n", tail_lines(&log, 40, 4000));
        }
    }
    p
}
