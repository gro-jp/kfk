//! SQLite rows into model structs
use crate::model::*;
use kfk_usage as usage;
use rusqlite::Row;

pub(crate) fn account(r: &Row) -> rusqlite::Result<Account> {
    let kind = r.get::<_, Option<String>>("kind")?.unwrap_or_else(|| "sub".into());
    let paid = (r.get::<_, Option<i64>>("paid_after")?, r.get::<_, Option<f64>>("paid_usd")?, r.get::<_, Option<String>>("paid_to")?);
    Ok(Account {
        slot: r.get("slot")?,
        label: r.get::<_, Option<String>>("label")?.unwrap_or_default(),
        minted: r.get::<_, Option<String>>("minted")?.unwrap_or_default(),
        // (By this an API key is kept from nodes, from questions and from `Store::pick_slot`, which all ask whether an
        // account is off. Agents go to one by its owner's yes alone, `paid`, which ends whenever the column `off` is
        // written: `schema::ADDED`. That column is 1 for a key as well, for an earlier kfk that knows no kinds.)
        off: r.get::<_, i64>("off")? != 0 || kind == "key",
        paid: match (kind.as_str(), paid) {
            ("key", (Some(after), Some(usd), Some(to))) => Some(Paid { after, usd, to }),
            _ => None,
        },
        unpaid: r.get::<_, Option<String>>("unpaid")?.unwrap_or_default(),
        kind,
        wins: usage::parse(&r.get::<_, Option<String>>("windows")?.unwrap_or_default()),
        asof: r.get("asof")?,
        probed: usage::probes(&r.get::<_, Option<String>>("probed")?.unwrap_or_default()),
    })
}

pub(crate) fn seat(r: &Row) -> rusqlite::Result<Seat> {
    Ok(Seat {
        seat: r.get("seat")?,
        role: r.get::<_, Option<String>>("role")?.unwrap_or_default(),
        slot: r.get("slot")?,
        sid: r.get("sid")?,
        pid: r.get("pid")?,
        born: r.get("born")?,
        since: r.get("since")?,
        ctx: r.get("ctx")?,
        model: r.get("model")?,
        effort: r.get("effort")?,
        state: r.get("state")?,
        restarts: serde_json::from_str(&r.get::<_, String>("restarts")?).unwrap_or_default(),
        idle_since: r.get("idle_since")?,
        note: r.get::<_, Option<String>>("note")?.unwrap_or_default(),
        pinned: r.get::<_, Option<i64>>("pinned")?.unwrap_or(0) != 0,
        stuck: r.get("stuck")?,
        compactions: r.get::<_, Option<i64>>("compactions")?.unwrap_or(0),
        compactions_seen: r.get::<_, Option<i64>>("compactions_seen")?.unwrap_or(0),
        renew: r.get::<_, Option<i64>>("renew")?.unwrap_or(0),
        renew_why: r.get("renew_why")?,
        handoff: r.get::<_, Option<String>>("handoff")?.unwrap_or_default(),
        handoff_at: r.get("handoff_at")?,
        handoff_old: r.get::<_, Option<i64>>("handoff_old")?.unwrap_or(0) != 0,
        said: r.get::<_, Option<String>>("said")?.unwrap_or_default(),
        said_at: r.get("said_at")?,
        told: r.get::<_, Option<String>>("told")?.unwrap_or_default(),
        told_at: r.get("told_at")?,
        turn: r.get("turn")?,
        wound: r.get("wound")?,
        window: r.get("window")?,
        ctx0: r.get("ctx0")?,
        cap: r.get("cap")?,
        acted_ctx: r.get("acted_ctx")?,
    })
}

pub(crate) fn session(r: &Row) -> rusqlite::Result<Session> {
    Ok(Session {
        sid: r.get("sid")?,
        seat: r.get("seat")?,
        role: r.get("role")?,
        slot: r.get("slot")?,
        model: r.get("model")?,
        effort: r.get("effort")?,
        started: r.get::<_, Option<f64>>("started")?.unwrap_or(0.0),
        ended: r.get("ended")?,
        path: r.get("path")?,
        bytes_done: r.get("bytes_done")?,
        last: r.get("last")?,
        ctx0: r.get("ctx0")?,
        acted: r.get("acted")?,
        acted_ctx: r.get("acted_ctx")?,
        compactions: r.get::<_, Option<i64>>("compactions")?.unwrap_or(0),
        idle_compactions: r.get::<_, Option<i64>>("idle_compactions")?.unwrap_or(0),
    })
}

pub(crate) fn spend(r: &Row) -> rusqlite::Result<Spend> {
    Ok(Spend { seat: r.get(0)?, role: r.get(1)?, in_tok: r.get(2)?, cw_tok: r.get(3)?, cr_tok: r.get(4)?, out_tok: r.get(5)?, turns: r.get(6)? })
}

/// the columns of a ticket, in the order `task_by` reads them
pub(crate) const TASK: [&str; 32] = ["id", "kind", "num", "label", "old", "parent", "owner", "title", "spec", "dod", "chk", "tests", "eval", "repo", "base", "class", "model", "effort", "timeout_s", "max_attempts", "deps", "status", "paused", "attempts", "runner", "result", "created", "updated", "runner_born", "deaths", "tree", "reviews"];

fn task_by<I: rusqlite::RowIndex>(r: &Row, at: impl Fn(usize) -> I) -> rusqlite::Result<Task> {
    Ok(Task {
        id: r.get(at(0))?,
        kind: r.get(at(1))?,
        num: r.get(at(2))?,
        label: r.get(at(3))?,
        old: r.get(at(4))?,
        parent: r.get(at(5))?,
        owner: r.get(at(6))?,
        title: r.get(at(7))?,
        spec: r.get(at(8))?,
        dod: r.get(at(9))?,
        chk: r.get(at(10))?,
        tests: r.get(at(11))?,
        eval: r.get(at(12))?,
        repo: r.get(at(13))?,
        base: r.get(at(14))?,
        class: r.get(at(15))?,
        model: r.get(at(16))?,
        effort: r.get(at(17))?,
        timeout_s: r.get(at(18))?,
        max_attempts: r.get(at(19))?,
        deps: r.get(at(20))?,
        status: r.get(at(21))?,
        paused: r.get::<_, Option<i64>>(at(22))?.unwrap_or(0) != 0,
        attempts: r.get(at(23))?,
        runner: r.get(at(24))?,
        result: r.get(at(25))?,
        created: r.get::<_, Option<f64>>(at(26))?.unwrap_or(0.0),
        updated: r.get::<_, Option<f64>>(at(27))?.unwrap_or(0.0),
        runner_start: born(r.get(at(28))?, r.get(at(24))?),
        deaths: r.get::<_, Option<i64>>(at(29))?.unwrap_or(0),
        tree: r.get::<_, Option<i64>>(at(30))?.unwrap_or(0),
        reviews: r.get(at(31))?,
    })
}

/// When the runner's process started, from what was recorded with the claim ("<process id>:<start>"): only if it was
/// recorded for the runner the task has now.
fn born(recorded: Option<String>, runner: Option<i64>) -> Option<i64> {
    let (pid, at) = recorded.as_deref()?.split_once(':')?;
    (runner.is_some() && pid.parse().ok() == runner).then(|| at.parse().ok()).flatten()
}

/// a ticket from any row that has its columns, in whatever order (`select *`): each is found by its name
pub(crate) fn task(r: &Row) -> rusqlite::Result<Task> {
    task_by(r, |i| TASK[i])
}

/// A ticket from a row that selects exactly `TASK`, in that order. Finding 30 columns by name costs more than
/// reading them, which shows when every ticket is read at once.
pub(crate) fn task_in_order(r: &Row) -> rusqlite::Result<Task> {
    task_by(r, |i| i)
}

pub(crate) fn run(r: &Row) -> rusqlite::Result<Run> {
    Ok(Run {
        id: r.get("id")?,
        task: r.get("task")?,
        attempt: r.get("attempt")?,
        slot: r.get("slot")?,
        model: r.get("model")?,
        effort: r.get("effort")?,
        pid: r.get("pid")?,
        runner: r.get("runner")?,
        pid_start: r.get("pid_start")?,
        runner_start: r.get("runner_start")?,
        mark: r.get("mark")?,
        work: r.get::<_, Option<String>>("work")?.and_then(|w| w.split_once(':').and_then(|(pid, at)| Some((pid.parse().ok()?, at.parse().ok()?)))),
        status: r.get("status")?,
        started: r.get::<_, Option<f64>>("started")?.unwrap_or(0.0),
        ended: r.get("ended")?,
        dir: r.get("dir")?,
        wd: r.get("wd")?,
        check_rc: r.get("check_rc")?,
        pending_since: r.get("pending_since")?,
        in_tok: r.get("in_tok")?,
        cw_tok: r.get("cw_tok")?,
        cr_tok: r.get("cr_tok")?,
        out_tok: r.get("out_tok")?,
        cost: r.get("cost")?,
        turns: r.get("turns")?,
        compactions: r.get::<_, Option<i64>>("compactions")?.unwrap_or(0),
        note: r.get("note")?,
        kind: r.get("kind")?,
        src: r.get("src")?,
        allowed: r.get("allowed")?,
    })
}
