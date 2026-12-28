//! everything about one ticket
use crate::ctx::{ran_on, Ctx};
use anyhow::Result;
use kfk_engine::Since;
use kfk_store::{Run, Task};
use kfk_util::{ktok, now, stamp, tail_lines};

pub fn run_line(x: &Run) -> String {
    let dur = (x.ended.unwrap_or_else(now) - x.started).max(0.0) as i64;
    format!("  run {} try {}: {} | {}/{} slot {} | {}m{:02}s | {} turns | out {}, weighted {} | {}", x.id, x.attempt, x.status.to_uppercase(), x.model, x.effort, ran_on(x),
            dur / 60, dur % 60, x.turns, ktok(x.out_tok), ktok(x.weighted()), if x.note.is_empty() { &x.dir } else { &x.note })
}

pub fn show(c: &Ctx, t: &Task, json: bool) -> Result<i32> {
    let (runs, landings) = (c.s.runs_of(t.id)?, c.s.landings_of(t.id)?);
    if json {
        let mut v = super::task::json(c, t)?;
        v["branches"] = landings.iter().map(|l| serde_json::json!({ "repo": l.top, "branch": l.branch, "commit": l.sha, "at": l.at })).collect::<Vec<_>>().into();
        v["starts"] = c.s.starts_of(t.id)?.iter().map(|b| serde_json::json!({ "git_dir": b.repo, "branch": b.branch, "commit": b.sha, "at": b.at })).collect::<Vec<_>>().into();
        v["runs"] = runs.iter().map(|r| super::task::run_json(c, r)).collect::<Result<Vec<_>>>()?.into();
        println!("{v}");
        return Ok(0);
    }
    let dash = |x: &str| if x.is_empty() { "-".to_string() } else { x.to_string() };
    let label = |id: i64| c.s.task(id).map(|x| x.label).unwrap_or_default();
    let held = match c.s.held_by(t.id)? {
        Some(h) if h.id == t.id => ", paused".to_string(),
        Some(h) => format!(", held by {} (paused)", h.label),
        None => String::new(),
    };
    println!("{} [{}{held}] {}\n{} | owner {} | class {} | tries {} | in {} | deps {} | repo {}", t.label, t.status, t.title, t.kind_name(), dash(&t.owner), t.class, t.attempts, t.parent.map(label).unwrap_or_else(|| "-".into()),
             dash(&t.dep_ids().into_iter().map(label).collect::<Vec<_>>().join(",")), dash(&t.repo));
    // a review says what it reads, and a ticket that is reviewed by which tasks: both with how its rounds stand
    let stand = |piece: i64| -> Result<String> {
        let (had, asked) = kfk_store::rounds(&c.s.reviews_of(piece)?);
        Ok(format!("rounds of review so far: {had}, changes asked in {asked}"))
    };
    if let Some(piece) = t.reviews {
        println!("REVIEWS: {} | {}", label(piece), stand(piece)?);
    }
    let by: Vec<String> = c.s.reviews_of(t.id)?.into_iter().filter(|r| r.verdicts > 0 || r.to_come()).map(|r| r.label).collect();
    if !by.is_empty() {
        println!("REVIEWED BY: {} | {}", by.join(","), stand(t.id)?);
    }
    for (head, v) in [("SPEC", &t.spec), ("DONE WHEN", &t.dod), ("TEST CASES", &t.tests), ("EVAL CRITERIA", &t.eval), ("CHECK", &t.chk), ("RESULT", &t.result)] {
        if !v.trim().is_empty() {
            println!("{head}: {}", v.trim());
        }
    }
    // the branch a milestone was integrated on, and whether it is where it was then
    for l in &landings {
        let since = match kfk_engine::since(l) {
            Ok(Since::There) => String::new(),
            // (a closed milestone's check has seen the commit on record, and not what is on the branch now)
            Ok(Since::Moved(sha)) if matches!(t.status.as_str(), "done" | "cancelled") => format!("; it is at {sha} now"),
            Ok(Since::Moved(sha)) => format!("; it is at {sha} now ({} puts that on record)", kfk_engine::to_record(&t.label, Some(&l.branch), &l.top)),
            Ok(Since::Gone) => "; there is no such branch now".into(),
            Err(e) => format!("; {e}"),
        };
        println!("BRANCH: {} at {} in {}{since}{}", l.branch, l.commit(), l.top, c.s.since_then(l, &c.s.descendants(t.id)?)?);
    }
    let at = kfk_engine::worktree_of(&c.s, t);
    if t.tree > 0 || runs.iter().any(|r| r.wd == at) {
        let branch = kfk_engine::branch_of(t, t.tree);
        let top = [&at, &t.repo].into_iter().find_map(|dir| kfk_engine::repository_at(dir).ok().flatten());
        let began = top.and_then(|(top, _)| kfk_engine::start_of(&c.s, t, &top, &branch).ok().flatten()).map(|b| format!(", which began at {}", b.sha.chars().take(7).collect::<String>()));
        println!("WORKTREE: {at} (made on branch {branch}{})", began.unwrap_or_default());
    }
    let kids = c.s.children(t.id)?;
    if !kids.is_empty() {
        let mut n = std::collections::BTreeMap::new();
        for k in &kids {
            *n.entry(k.status.clone()).or_insert(0) += 1;
        }
        println!("HOLDS: {}", n.iter().map(|(s, k)| format!("{k} {s}")).collect::<Vec<_>>().join(", "));
    }
    for r in &runs {
        println!("{}", run_line(r));
    }
    // (an attempt that was never given a place to work in has no files to show)
    if let Some(last) = runs.iter().rev().find(|r| !r.dir.is_empty()).filter(|_| t.status != "done") {
        for (file, label) in [("check.log", "check output"), ("result.md", "agent's last words")] {
            let text = std::fs::read_to_string(format!("{}/{file}", last.dir)).unwrap_or_default();
            if !text.trim().is_empty() {
                println!("--- {label} (tail) ---\n{}", tail_lines(text.trim(), 25, 2500));
            }
        }
    }
    for (ts, actor, _, data) in c.s.events(Some(t.id), &["note"], 50)? {
        println!("NOTE {} {actor}: {data}", stamp(ts, "%m-%d %H:%M"));
    }
    Ok(0)
}
