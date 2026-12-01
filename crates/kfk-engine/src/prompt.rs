//! the text an agent starts from
use crate::prelude::*;

pub fn prompt(s: &Store, t: &Task, rid: i64, wd: &str) -> String {
    let mut p = format!("{}\n# Task {}: {}\n\n## Spec\n{}\n\n## Done when\n{}\n", kfk_roles::AGENT, t.label, t.title, t.spec.trim(), t.dod.trim());
    for (head, text) in [("Test cases", &t.tests), ("Evaluation criteria", &t.eval)] {
        if !text.trim().is_empty() {
            p += &format!("\n## {head}\n{}\n", text.trim());
        }
    }
    p += &format!("\n## Check (kfk runs this in {wd} after you exit; exit status 0 = pass)\n    {}\n", t.chk.trim());
    if let Ok(Some((dir, at))) = s.last_failed(t.id, rid) {
        if let Ok(log) = fs::read_to_string(format!("{dir}/check.log")) {
            // (by name: a data home that was moved has the same worktrees in another place)
            let name = |p: &str| std::path::Path::new(p).file_name().map(|n| n.to_os_string());
            let left = match name(&at) == name(wd) {
                true => "left this work tree and failed the check".to_string(),
                false => format!("worked in another work tree, {at}, and failed the check (what it did not commit is only there; do not work there)"),
            };
            p += &format!("\n## A previous attempt {left}. Its output (tail):\n```\n{}\n```\nFix what it shows; do not start over unless the approach is wrong.\n", tail_lines(&log, 40, 4000));
        }
    }
    p
}
