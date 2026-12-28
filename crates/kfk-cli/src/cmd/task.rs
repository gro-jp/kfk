//! tickets: goals, milestones, tasks and sub tasks
use crate::cli::{AddArgs, LsArgs, TaskCmd};
use crate::ctx::Ctx;
use anyhow::{bail, Result};
use kfk_store::{Task, TaskFilter};
use kfk_util::{ago, alive_as, now, table, tail_lines};
use std::io::Read;

/// text as given, `-` for stdin, `@file` for a file
pub(super) fn text(v: Option<String>) -> Result<String> {
    Ok(match v.as_deref() {
        None => String::new(),
        Some("-") => { let mut s = String::new(); std::io::stdin().read_to_string(&mut s)?; s }
        Some(f) if f.starts_with('@') => std::fs::read_to_string(&f[1..])?,
        Some(t) => t.to_string(),
    })
}

/// A ticket for scripts and nodes. `id`, `parent` and `deps` are labels, which every command accepts; the store's
/// own key is `key`.
pub fn json(c: &Ctx, t: &Task) -> Result<serde_json::Value> {
    let label = |id: i64| c.s.task(id).map(|x| x.label).unwrap_or_default();
    let mut v = serde_json::to_value(t)?;
    v["key"] = t.id.into();
    v["id"] = t.label.clone().into();
    v["parent"] = t.parent.map(label).into();
    v["deps"] = t.dep_ids().into_iter().map(label).collect::<Vec<_>>().join(",").into();
    v["asks_owner"] = t.asks_owner().into();
    v["reviews"] = t.reviews.map(label).into();
    Ok(v)
}

/// an attempt for scripts and nodes: `task` is the label of its ticket
pub fn run_json(c: &Ctx, r: &kfk_store::Run) -> Result<serde_json::Value> {
    let mut v = serde_json::to_value(r)?;
    v["task"] = c.s.task(r.task).map(|t| t.label).unwrap_or_default().into();
    Ok(v)
}

fn add(c: &Ctx, a: AddArgs) -> Result<i32> {
    let parent = match &a.parent { Some(p) => Some(c.s.find(p)?), None => None };
    let inherit = |own: Option<String>, f: fn(&Task) -> &String, fallback: String| own.or_else(|| parent.as_ref().map(|p| f(p).clone()).filter(|x| !x.is_empty())).unwrap_or(fallback);
    let repo = match a.repo { Some(r) => Some(std::fs::canonicalize(&r)?.to_string_lossy().into_owned()), None => None };
    // a ticket on its own with an owner is what a stream was: a milestone
    let kind = a.kind.unwrap_or_else(|| if parent.is_none() && a.owner.is_some() { "milestone".into() } else { String::new() });
    let deps = a.dep.iter().map(|d| c.s.find(d).map(|t| t.id.to_string())).collect::<Result<Vec<_>>>()?;
    let reviews = match &a.reviews { Some(piece) => Some(c.s.find(piece)?.id), None => None };
    let t = Task {
        parent: parent.as_ref().map(|p| p.id), kind, reviews,
        owner: inherit(a.owner, |p| &p.owner, std::env::var("KFK_SEAT").unwrap_or_default()),
        repo: inherit(repo, |p| &p.repo, c.s.cfg("project_dir")),
        title: a.title, spec: text(a.spec)?, dod: text(a.dod)?, chk: a.check.unwrap_or_default(), tests: text(a.tests)?, eval: text(a.eval)?, base: a.base.unwrap_or_default(), class: a.class,
        model: a.model.unwrap_or_default(), effort: a.effort.unwrap_or_default(), timeout_s: a.timeout, max_attempts: a.max_attempts, deps: deps.join(","), ..Default::default()
    };
    let t = c.s.task(c.s.add_task(&t)?)?;
    let leaf = matches!(t.kind.as_str(), "task" | "sub");
    // (on stderr: what a script reads of this command is the label alone)
    kfk_engine::doubts(&t.spec, &t.chk).iter().filter(|_| leaf).chain(&kfk_engine::review_notes(&c.s, &t)?).for_each(|d| eprintln!("kfk: note: {}: {d}", t.label));
    println!("{}{}", t.label, if leaf && !t.runnable() { "  (it cannot run until it has a spec, a definition of done and a check)" } else { "" });
    Ok(0)
}

pub fn ls(c: &Ctx, a: LsArgs) -> Result<i32> {
    let parent = match &a.parent { Some(p) => Some(c.s.find(p)?.id), None => None };
    let v = c.s.tasks(&TaskFilter { owner: a.owner, parent, status: a.status, kind: a.kind.or(a.streams.then(|| "milestone".into())), open: a.open, limit: a.limit })?;
    if a.json {
        println!("{}", serde_json::Value::Array(v.iter().map(|t| json(c, t)).collect::<Result<_>>()?));
        return Ok(0);
    }
    let max = c.s.cfgi("max_attempts");
    let rows: Vec<Vec<String>> = v.iter().map(|t| vec![t.label.clone(), t.parent.and_then(|p| c.s.task(p).ok()).map(|p| p.label).unwrap_or_else(|| "-".into()), if t.paused { format!("{} (paused)", t.status) } else { t.status.clone() }, if t.owner.is_empty() { "-".into() } else { t.owner.clone() },
        t.class.clone(), format!("{}/{}", t.attempts, t.max_attempts.unwrap_or(max)), ago(Some(t.updated), now()), t.title.chars().take(70).collect()]).collect();
    println!("{}", table(&["id", "in", "status", "owner", "class", "tries", "age", "title"], &rows));
    Ok(0)
}

/// done only when the ticket's own check passes
fn done(c: &Ctx, t: &Task, result: Option<String>, force: bool) -> Result<i32> {
    let l = &t.label;
    if t.status == "running" && t.runner.map(|p| alive_as(p, t.runner_start)).unwrap_or(false) {
        bail!("{l} is being run by kfk right now (kfk wait {l})");
    }
    let open = c.s.open_children(t.id)?;
    if open > 0 && !force {
        bail!("{l} still has {open} open ticket(s) beneath it: finish or cancel them (kfk task ls --parent {l} --open), or --force");
    }
    if !t.chk.trim().is_empty() {
        let wd = if !t.repo.is_empty() && std::path::Path::new(&t.repo).is_dir() { t.repo.clone() } else { ".".into() };
        let log = format!("{}/done-{}.log", c.s.kh, t.slug());
        let rc = kfk_engine::check(&c.s, t, &wd, &log)?;
        if rc != 0 {
            c.s.event(Some(t.id), "done-refused", &format!("check exit {rc}"));
            let why = match rc {
                75 => " (not yet: what it waits for has not settled; run it again later)",
                69 => " (what it needs is not there)",
                _ => "",
            };
            eprintln!("kfk: {l} is NOT done: its check exited {rc}{why} in {wd}\n{}", tail_lines(&std::fs::read_to_string(&log).unwrap_or_default(), 15, 2000));
            return Ok(3);
        }
    }
    c.s.set_status(t.id, "done", result.as_deref())?;
    println!("{l} done{}", if t.chk.trim().is_empty() { " (it has no check)" } else { " (check passed)" });
    Ok(0)
}

pub fn task(c: &Ctx, cmd: Option<TaskCmd>) -> Result<i32> {
    let mark = |id: &str, st: &str, result: Option<String>| -> Result<i32> {
        let t = c.s.find(id)?;
        c.s.set_status(t.id, st, result.as_deref())?;
        println!("{} {st}", t.label);
        Ok(0)
    };
    match cmd {
        None => ls(c, LsArgs { open: true, limit: 60, ..Default::default() }),
        Some(TaskCmd::Add(a)) => add(c, *a),
        Some(TaskCmd::Ls(a)) => ls(c, a),
        Some(TaskCmd::Show { id, json }) => super::task_show::show(c, &c.s.find(&id)?, json),
        Some(TaskCmd::Set { id, kv }) => {
            let t = c.s.find(&id)?;
            for x in &kv {
                let Some((k, v)) = x.split_once('=') else { bail!("{x:?} is not key=value") };
                c.s.set_field(t.id, k, &text(Some(v.to_string()))?)?;
            }
            let now = c.s.task(t.id)?;
            let said = if kv.iter().any(|x| x.starts_with("reviews=")) { kfk_engine::review_notes(&c.s, &now)? } else { vec![] };
            kfk_engine::doubts(&now.spec, &now.chk).iter().filter(|_| matches!(now.kind.as_str(), "task" | "sub")).chain(&said).for_each(|d| eprintln!("kfk: note: {}: {d}", t.label));
            // (a question that is taken off a ticket by hand leaves the owner's lists, and the ticket waits on)
            if t.asks_owner() && !now.asks_owner() {
                eprintln!("kfk: note: {}: it no longer asks its owner, and it is still blocked: kfk task reopen {} lets it run; kfk task block {} -r \"needs owner: ...\" asks again", t.label, t.label, t.label);
            }
            println!("{} updated", t.label);
            Ok(0)
        }
        Some(TaskCmd::Note { id, text }) => {
            let t = c.s.find(&id)?;
            c.s.event(Some(t.id), "note", &text);
            println!("{} noted", t.label);
            Ok(0)
        }
        Some(TaskCmd::Branch(a)) => {
            let on = kfk_engine::branch_on_record(&c.s, &c.s.find(&a.id)?, &a.branch, a.repo.as_deref())?;
            on.notes.iter().for_each(|n| eprintln!("kfk: note: {n}"));
            println!("{}", on.said);
            Ok(0)
        }
        Some(TaskCmd::Done { id, result, force }) => done(c, &c.s.find(&id)?, result, force),
        Some(TaskCmd::Fail { id, result }) => mark(&id, "failed", result),
        Some(TaskCmd::Block { id, result }) => mark(&id, "blocked", result),
        Some(TaskCmd::Cancel { id, result }) => mark(&id, "cancelled", result),
        Some(TaskCmd::Reopen { id }) => {
            // (a review that is run once more is one more round of review of what it reads)
            let t = c.s.find(&id)?;
            kfk_engine::review_notes(&c.s, &t)?.iter().for_each(|d| eprintln!("kfk: note: {}: {d}", t.label));
            mark(&id, "todo", None)
        }
        Some(TaskCmd::NewWorktree { id }) => {
            println!("{}", kfk_engine::new_worktree(&c.s, &c.s.find(&id)?)?);
            Ok(0)
        }
        Some(TaskCmd::Pause { id, stop, finish }) => {
            let t = c.s.find(&id)?;
            let how = if stop { kfk_store::How::Stop } else if finish { kfk_store::How::Finish } else { kfk_store::How::IfIdle };
            let did = kfk_engine::pause(&c.s, t.id, how)?;
            if !did.paused {
                // nothing was changed: the owner decides at this moment, knowing what is running
                bail!("{}:\n  {}\nchoose: kfk task pause {l} --stop     stop them now; their attempts are not counted\n        kfk task pause {l} --finish   let them finish their attempts; nothing new starts", did.says, did.at_work.join("\n  "), l = t.label);
            }
            println!("{}", did.says);
            Ok(0)
        }
        Some(TaskCmd::Resume { id }) => {
            println!("{}", kfk_engine::resume(&c.s, c.s.find(&id)?.id)?);
            Ok(0)
        }
    }
}
