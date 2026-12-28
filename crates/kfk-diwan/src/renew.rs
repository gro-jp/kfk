//! A node's session is replaced by a new one before it grows old. A session is a cache of the work, not its record:
//! the record is the store. So a node is not left to compact one conversation for weeks, each summary longer than
//! the one before; once its context has reached `node_fresh`, it was compacted in the middle of a turn, or it has
//! run for `node_age_h` hours, it is asked for a hand-off
//! (`kfk handoff`): told so in the middle of its turn, and asked as the turn ends. diwan then starts a new session,
//! which picks the work up from the store (`kfk brief`). Claude Code tells kfk of a tool call that ended, of the end
//! of a turn, and of a compaction, through the hooks in the node's settings file (`node_settings`); no model is
//! asked anything here. docs/sessions.md says how it goes. The same hooks say whether a node is in the middle of a
//! turn, which is what `kfk down` waits for (docs/shutdown.md).
use crate::prelude::*;
use kfk_store::{stage, HANDOFF_MAX};

/// A session is not replaced for its size before it has grown by this much, in tokens, since its first step on the
/// work (`Store::seat_acted`): what it read to pick the work up is not what it has grown by, and one that was
/// replaced as soon as it had read that would leave the same reading to the next.
pub const GROWN: i64 = 20_000;

/// And one that has taken no step on the work yet, not before it has grown by this much since it was first seen:
/// more than a session reads to pick its work up. On a model that takes little, such a session reaches its
/// compaction before that, and is replaced for the compaction: a lower bound would replace a session that is
/// still reading, and the next one after it.
pub const PICKUP: i64 = 130_000;

/// the least a model takes, in tokens: what is assumed of a model on an account where no node has run with it yet
pub const SMALLEST: i64 = 200_000;

/// What a node keeps free, in tokens, below the size at which its session compacts, to hand over in: this much, and
/// three tenths of that size where that is more.
pub const ROOM: i64 = 80_000;

/// a node in whose window someone typed less than this long ago is not given a new session yet
pub const ATTENDED_S: f64 = 180.0;

/// what the summary of a compaction is asked to keep to, in a node that is given new sessions
pub const SUMMARY: &str = "kfk: what this node has done is on record in kfk (tickets and their notes), and its session is replaced by a new one when this turn ends. So keep this summary short, at most 800 words: what you are in the middle of and its next step, what you need to finish this turn, what you wait for and from whom, and what you were told that no ticket or note holds yet. Leave out earlier messages, finished work, and everything a ticket holds.";

/// What the summary of a compaction between turns is asked to keep to. Claude Code compacts a long conversation
/// that was left alone for about an hour, before its prompt cache runs out; the session goes on from the summary.
pub const SUMMARY_IDLE: &str = "kfk: this session goes on from this summary, and what this node has done is on record in kfk (tickets and their notes). So keep the summary short, at most 800 words: what you are in the middle of and its next step, what you wait for and from whom, what you were told that no ticket or note holds yet, and the tickets, files and commands to go on with, by name. Leave out earlier messages, finished work, and everything a ticket holds.";

/// What a node is told, in the middle of a turn, of a fleet that is being taken down (`kfk down`): to bring its
/// turn to an end. `kfk down` stops a node when its turn has ended, and waits for that a while.
pub const WOUND: &str = "kfk: the fleet is being taken down by its owner (to restart the machine, say); `kfk up` brings it back and goes on with the work. Finish the step you are in, start no new one, and end the turn. No agent starts now: `kfk run` and `kfk exec` are refused until `kfk up`, which starts the loops of `kfk exec` again by itself. Your session is kept and goes on from here, unless kfk asks you for a hand-off as this turn ends. What this session has running in the background, and its scheduled wake-ups, end with the fleet.";

/// what the hook at the end of a turn answers
#[derive(Debug, PartialEq)]
pub enum Verdict {
    /// the turn ends
    Go,
    /// the node is asked for its hand-off first, in these words
    Ask(String),
}

/// The settings a node's Claude Code is started with: its status line, messages from the other nodes, and the hooks
/// by which it tells kfk of a turn that begins, of each tool call that ended in it, of its end, and of a
/// compaction. `exe` is this kfk.
pub fn node_settings(exe: &str) -> Value {
    let run = |event: &str| serde_json::json!([{"hooks": [{"type": "command", "command": format!("'{exe}' _hook {event}"), "timeout": 60}]}]);
    let mut after = run("compact");
    after[0]["matcher"] = "compact".into();
    serde_json::json!({
        "statusLine": {"type": "command", "command": format!("'{exe}' _statusline")},
        "crossSessionInbound": "accept",
        "hooks": {"Stop": run("stop"), "StopFailure": run("failed"), "UserPromptSubmit": run("prompt"), "PostToolUse": run("tool"), "PreCompact": run("precompact"), "SessionStart": after},
    })
}

/// what a node is told first in a new session that takes over from one before it; `why` says of that one why it was
/// replaced ("its context had reached 123k")
pub fn pickup_prompt(why: &str) -> String {
    format!("kfk: you start with a new session. The one before yours was replaced ({why}); the work was not lost: it is on record in kfk. Run `kfk brief` now: it shows what that session left for you and where every ticket of yours stands. Then continue from there.")
}

/// what a node whose window was started again is told first in the session it takes up again; `why` says what
/// happened ("kfk up", "it had exited")
pub fn resume_prompt(why: &str, seat: &str) -> String {
    format!("kfk: this node was restarted ({why}); your session is kept. What it had running in the background, and its scheduled wake-ups, are gone: start again what you still need (`kfk exec <ticket>` joins the loop that runs a ticket). Read `kfk status` and `kfk task ls --owner {seat} --open`, then continue from the task states.")
}

/// The size of the context the last answer in a transcript was given with: input, cache write and cache read of the
/// last message of the node itself (not of an agent it started) in `tail`, the end of the transcript.
pub fn tail_ctx(tail: &str) -> Option<i64> {
    tail.lines().rev().find_map(|line| {
        let v: Value = serde_json::from_str(line).ok()?;
        if v.get("type")?.as_str()? != "assistant" || v.get("isSidechain").and_then(Value::as_bool).unwrap_or(false) {
            return None;
        }
        let u = v.pointer("/message/usage")?;
        Some(["input_tokens", "cache_creation_input_tokens", "cache_read_input_tokens"].iter().map(|k| u.get(k).and_then(Value::as_i64).unwrap_or(0)).sum())
    })
}

fn times(n: i64) -> String {
    if n == 1 { "once".into() } else { format!("{n} times") }
}

/// The size at which a session is replaced: `fresh`, the setting `node_fresh` (0: none is replaced for what it has
/// grown to), and no more than leaves its node room (`ROOM`) below `cap`, the size at which the session compacts
/// (`Seat::compacts_at`; 0: not known). A session whose model takes 200k is so replaced at 120k, whatever the
/// setting says, and one that compacts at 650k at 450k (455k is the most it could be there).
pub fn fresh_at(fresh: i64, cap: i64) -> i64 {
    match (fresh > 0, cap > 0) {
        (false, _) => 0,
        (true, false) => fresh,
        (true, true) => fresh.min(cap - ROOM.max(cap * 3 / 10)).max(1),
    }
}

/// the setting that says where the session of this seat's node compacts: what a node is started with
fn compact_set(s: &Store, seat: &Seat) -> i64 {
    s.cfgi(if seat.role == "cos" { "cos_compact" } else { "orch_compact" })
}

/// the size at which the session of this seat is replaced, by the settings and by where the session of the node
/// that runs compacts (`fresh_at`)
pub fn fresh_of(s: &Store, seat: &Seat) -> i64 {
    fresh_at(s.cfgi("node_fresh"), seat.compacts_at(compact_set(s, seat)))
}

/// Why the session of a seat is due for a new one: it was compacted in the middle of a turn, or its context
/// (`ctx`) has reached `fresh` (`fresh_of`; 0: no session is replaced for what it has grown to). One that only has
/// the size is left until it has done some work with it: grown by `GROWN` since its first step on the work, or,
/// where it has taken none, by `PICKUP` since it was first seen.
pub fn due(seat: &Seat, ctx: Option<i64>, fresh: i64) -> Option<String> {
    if fresh <= 0 {
        return None;
    }
    if seat.compactions > 0 {
        return Some(format!("it had been compacted {}", times(seat.compactions)));
    }
    let grown = |c: i64| match seat.acted_ctx {
        Some(from) => c - from >= GROWN,
        None => c - seat.ctx0.unwrap_or(0) >= PICKUP,
    };
    ctx.filter(|c| *c >= fresh && grown(*c)).map(|c| format!("its context had reached {}", ktok(c)))
}

/// Why the session of a seat is due for a new one for its age, at `t`: it started more hours ago than the setting
/// `node_age_h` (0: a session is kept for any time). The summary of a compaction between turns is longer each
/// time, and nothing else ends a session that never fills up.
pub fn aged(s: &Store, seat: &Seat, t: f64) -> Result<Option<String>> {
    let hours = s.cfgi("node_age_h");
    let Some(sid) = seat.sid.as_ref().filter(|_| hours > 0) else { return Ok(None) };
    let old = s.session(sid)?.map(|x| ((t - x.started) / 3600.0) as i64).filter(|h| *h >= hours);
    Ok(old.map(|h| format!("it had run for {h} hours")))
}

/// Why the session of a seat ends with the turn that ends at `t`: it has grown or was compacted in the middle of a
/// turn (`due`), or it has aged (`aged`).
pub fn turn_due(s: &Store, seat: &Seat, ctx: Option<i64>, t: f64) -> Result<Option<String>> {
    match due(seat, ctx, fresh_of(s, seat)) {
        Some(why) => Ok(Some(why)),
        None => aged(s, seat, t),
    }
}

/// Why a node that starts does not take up the session its seat had (`kfk up`, a node that had exited): its
/// hand-off is written, or it has grown, and would be replaced at the end of its next turn anyway. `None`: it is
/// taken up again.
///
/// Not for its age: a session that has only aged is small enough to take up, and is asked for its hand-off as its
/// next turn ends. One that is given up here is not asked, and the hours a fleet was down would count against
/// every session it had. And by where the session of the node that starts will compact (the settings as they are
/// now), not by what the node that ran was started with.
pub fn spent(s: &Store, seat: &Seat) -> Option<String> {
    seat.sid.as_ref()?;
    if seat.renew >= stage::HANDED {
        return Some(seat.renew_why.clone().unwrap_or_else(|| "it had handed over".into()));
    }
    due(seat, seat.ctx, fresh_at(s.cfgi("node_fresh"), seat.would_compact_at(compact_set(s, seat))))
}

/// Whether a seat that is about to start has a session that can be given up for it. Not while its process is alive: tmux
/// shows no window of it then because it does not answer, and the node is at work.
pub fn may_renew(seat: &Seat) -> bool {
    seat.sid.is_some() && !seat.pid.is_some_and(|pid| kfk_util::alive_as(pid, seat.born))
}

/// Why a node that starts on the account in `slot` does not take up the session its seat had, whatever the
/// settings say: its context leaves no room (`ROOM`) in what the seat's model takes on that account. That is known
/// from what the account answered when it was asked about the model, or from the status line of a node that ran so
/// (`Store::window_of`): a model can take less on one account than on another, and a seat can be given another
/// model. Where neither has said it, what the node of this very session said stands, if the session ran this model
/// on this account (`Seat::window`: it fitted there); otherwise the least a model takes is assumed (`SMALLEST`).
/// `None`: it fits, or how large it is is not known.
pub fn too_large(s: &Store, seat: &Seat, slot: i64) -> Result<Option<String>> {
    let (Some(ctx), Some(sid)) = (seat.ctx, seat.sid.as_ref()) else { return Ok(None) };
    let known = match s.window_of(&seat.model, slot)? {
        Some(w) => Some(w),
        None => s.session(sid)?.filter(|was| was.model == seat.model && was.slot == Some(slot)).and(seat.window.filter(|w| *w > 0)),
    };
    let window = known.unwrap_or(SMALLEST);
    if ctx < window - ROOM.max(window * 3 / 10) {
        return Ok(None);
    }
    Ok(Some(match known {
        Some(w) => format!("its context of {} leaves no room in the {} that {} takes on its account", ktok(ctx), ktok(w), seat.model),
        None => format!("its context had reached {}, and what {} takes on its account is not known yet", ktok(ctx), seat.model),
    }))
}

/// Why diwan gives the node of a seat a new session in this round, and whether it does so whoever is typing in its
/// window: its session was compacted `max` times (the setting `node_compactions`; 0: never for that) within one
/// turn, which has not ended, and is replaced in the middle of it; or its turn has ended with the hand-off asked
/// for. Compactions of earlier turns do not count for the first, and with `fresh` (the setting `node_fresh`) at 0
/// no session is replaced for them at all.
pub fn renew_now(seat: &Seat, max: i64, fresh: i64) -> Option<(String, bool)> {
    let in_turn = seat.compactions - seat.compactions_seen;
    if fresh > 0 && max > 0 && in_turn >= max {
        return Some((format!("it had been compacted {} in one turn, which had not ended", times(in_turn)), true));
    }
    (seat.renew == stage::READY).then(|| (seat.renew_why.clone().unwrap_or_else(|| "a new session was asked for".into()), false))
}

/// what tmux is asked to say of each terminal on its server, for `typed_ago_in`
pub const CLIENTS: &str = "#{client_activity}\t#{session_group}\t#{session_name}\t#{window_name}";

/// How long ago someone last typed in the window of `seat`, by what tmux lists of every terminal on its server
/// (`CLIENTS`), one a line: when it last had a key from its user (seconds since the epoch), the group of its
/// session, its session, and the window it shows. The terminals that count are those on the fleet's `session` and
/// those on a session grouped with it: a terminal in the web view has a session of its own, in the fleet's group.
pub fn typed_ago_in(clients: &str, session: &str, seat: &str, t: f64) -> Option<f64> {
    let typed = |line: &str| {
        let f: Vec<&str> = line.split('\t').collect();
        let ours = f.len() == 4 && (f[1] == session || f[2] == session) && f[3] == seat;
        ours.then(|| f[0].parse::<f64>().ok()).flatten()
    };
    clients.lines().filter_map(typed).map(|at| t - at).min_by(f64::total_cmp)
}

/// what a node is asked at the end of a turn after which its session is replaced; `left` is how many background
/// commands and scheduled wake-ups the session still has
fn ask(why: &str, left: (usize, usize)) -> String {
    let some = |n: usize, what: &str| (n > 0).then(|| format!("{n} {what}{}", if n == 1 { "" } else { "s" }));
    let ends: Vec<String> = [some(left.0, "background command"), some(left.1, "scheduled wake-up")].into_iter().flatten().collect();
    let ends = if ends.is_empty() { String::new() } else { format!(" This session still has {}: they end with it, so name in the hand-off what the next session has to start again.", ends.join(" and ")) };
    format!("kfk: this session is replaced by a new one now ({why}). The work goes on from what kfk has on record, so put on record what is only in this conversation. First, lasting facts and decisions as notes on their tickets: `kfk task note <label> \"...\"`. Then the hand-off for the session that follows you: `kfk handoff \"<text>\"` (at most {HANDOFF_MAX} characters; `kfk handoff -` reads it from standard input). It says what no ticket holds: what you are in the middle of and its next step, what you wait for and from whom, and what you were last told that is not on a ticket yet.{ends} Then stop, and start nothing new.")
}

/// A tool call has ended in the seat's node, in the middle of a turn. A session that has grown by then
/// (`due`) is told so now, once, while it has room to hand over: a long turn would reach its compaction before its
/// end. From then on a new session is due: the node is asked as its turn ends, unless its hand-off is written.
pub fn mid_turn(s: &Store, seat: &Seat, ctx: Option<i64>) -> Result<Option<String>> {
    if seat.renew != stage::NONE {
        return Ok(None);
    }
    let Some(why) = due(seat, ctx, fresh_of(s, seat)) else { return Ok(None) };
    s.seat_renew(&seat.seat, stage::DUE, Some(&why))?;
    Ok(Some(format!("kfk: this session is replaced by a new one when this turn ends ({why}). The work goes on from what kfk has on record. Finish the step you are in, and start no new one. Put lasting facts and decisions on their tickets (`kfk task note <label> \"...\"`), write the hand-off for the session that follows you (`kfk handoff \"<text>\"`, at most {HANDOFF_MAX} characters: what you are in the middle of and its next step, what you wait for and from whom, what you were last told that no ticket holds), and end the turn.")))
}

/// The end of a turn of the seat's node, at `t`. What it said last is kept. A session that is due for a new one is
/// asked for its hand-off, once; when its turn ends again, with the hand-off or without, it is ready for diwan.
pub fn turn_end(s: &Store, seat: &Seat, ctx: Option<i64>, said: &str, left: (usize, usize), t: f64) -> Result<Verdict> {
    s.seat_turn(&seat.seat)?;
    let why = match seat.renew {
        stage::READY => return Ok(Verdict::Go),
        stage::ASKED | stage::HANDED => {
            // (a turn that began after the last word on record, with the hand-off written or the node asked for
            // it: what the node answered is kept, beside what it was told)
            if seat.told_at.is_some_and(|told| told > seat.said_at.unwrap_or(0.0).max(seat.handoff_at.unwrap_or(0.0))) {
                s.seat_said(&seat.seat, said)?;
            }
            s.seat_renew(&seat.seat, stage::READY, None)?;
            return Ok(Verdict::Go);
        }
        stage::DUE => Some(seat.renew_why.clone().unwrap_or_else(|| "a new session was asked for".into())),
        _ => turn_due(s, seat, ctx, t)?,
    };
    // (what it said before it was asked: what it says after is that the hand-off is written)
    s.seat_said(&seat.seat, said)?;
    let Some(why) = why else { return Ok(Verdict::Go) };
    s.seat_renew(&seat.seat, stage::ASKED, Some(&why))?;
    Ok(Verdict::Ask(ask(&why, left)))
}

/// What a node was told, as it is kept: a message of another node as `<its name>: <the message>`, without what
/// Claude Code wraps it in; anything else as it is.
pub fn heard(prompt: &str) -> String {
    let prompt = prompt.trim();
    let message = || {
        let inner = prompt.strip_prefix("<cross-session-message")?.strip_suffix("</cross-session-message>")?;
        let (head, text) = inner.split_once('>')?;
        let from = head.split_once("from-name=\"")?.1.split_once('"')?.0;
        Some(format!("{from}: {}", text.trim()))
    };
    message().unwrap_or_else(|| prompt.to_string())
}

/// how old a hand-off may be when a turn begins after it, in seconds, before the node is asked for a new one
const HANDOFF_OLD_S: f64 = 600.0;

/// A turn begins in the seat's node, with `prompt`. What the node is told is kept (`heard`): a prompt of its owner,
/// a message of another node; not what kfk tells it as it starts, nor the notice that a background command has
/// ended. One whose last turn had ended ready for a new session, and which diwan has not replaced yet, is at work
/// again: it is replaced when this turn ends, and not in the middle of it; where the new session has been waiting (for
/// someone who types, or for a token) and the hand-off is old by now, the node is asked for one again. One that was asked for its hand-off in a
/// turn that never ended (it was interrupted) is asked again when this one ends.
pub fn turn_begins(s: &Store, seat: &Seat, prompt: &str) -> Result<()> {
    s.seat_turn(&seat.seat)?;
    let prompt = prompt.trim();
    if !prompt.is_empty() && !prompt.starts_with("kfk: ") && !prompt.starts_with("<task-notification") {
        s.seat_told(&seat.seat, &heard(prompt))?;
    }
    match seat.renew {
        stage::READY if seat.handoff_at.is_some_and(|at| now() - at > HANDOFF_OLD_S) => s.seat_renew(&seat.seat, stage::DUE, None),
        stage::READY => s.seat_renew(&seat.seat, stage::ASKED, None),
        stage::ASKED => s.seat_renew(&seat.seat, stage::DUE, None),
        _ => Ok(()),
    }
}

/// Whether a compaction of the seat's session came because its context was full, in the middle of a turn; `ctx` is
/// how large the context was before it. A turn that is open does not say so by itself: a turn that was interrupted
/// has no end that kfk is told of, so its node counts as in a turn while it only waits, and there Claude Code
/// compacts a conversation that was left alone. A context that was full had grown into the room that a session
/// keeps below the size at which it compacts (`ROOM`). Where neither size is known, the open turn decides.
pub fn full(s: &Store, seat: &Seat, ctx: Option<i64>) -> bool {
    let cap = seat.compacts_at(compact_set(s, seat));
    seat.turn.is_some() && ctx.filter(|c| *c > 0 && cap > 0).is_none_or(|c| c >= cap - ROOM.max(cap * 3 / 10))
}

/// The seat's session was compacted; `ctx` is how large its context was before. In the middle of a turn its
/// context was full (`full`): that is counted against the session, and a node that is given new sessions is told
/// that this one ends with its turn. Otherwise Claude Code compacted a conversation that had been left alone (or
/// its owner did, with /compact): the session goes on from the summary, and the node is told where the rest is.
pub fn compacted(s: &Store, seat: &Seat, ctx: Option<i64>) -> Result<Option<String>> {
    let idle = !full(s, seat, ctx);
    let n = s.seat_compacted(&seat.seat, idle)?;
    let at = ctx.filter(|c| *c > 0).map(|c| format!(", at {}", ktok(c))).unwrap_or_default();
    s.event(None, "compact", &format!("{}: {}{at}", seat.seat, if idle { "between turns" } else { "in the middle of a turn" }));
    if s.cfgi("node_fresh") <= 0 {
        return Ok(None);
    }
    if idle {
        return Ok(Some(format!("kfk: this session was compacted while nothing ran in it, and goes on from the summary. Where the summary leaves something out, kfk has it on record: `kfk status`, `kfk task ls --owner {} --open` and `kfk task show <label>`.", seat.seat)));
    }
    Ok(Some(format!("kfk: this session was compacted ({} by now). kfk replaces a session that was compacted with a new one when its turn ends: the work goes on from what kfk has on record. Bring what you are doing to a point where it can be left, put what matters on its tickets (`kfk task note <label> \"...\"`), write the hand-off for the session that follows you (`kfk handoff \"<what it has to know that no ticket holds>\"`) and end the turn. Start nothing new in this session.", times(n))))
}

/// how much of the end of a transcript is read for the size of the context: the last answer is in it, also after a
/// long result of a tool
pub const TAIL: u64 = 1 << 20;

/// What a hook of a node's Claude Code is answered: `event` is the hook kfk was called for (`node_settings`),
/// `input` what Claude Code says of it. A hook that names no seat kfk knows is answered nothing, and changes
/// nothing.
pub fn hook(s: &Store, name: &str, event: &str, input: &str) -> Result<Option<String>> {
    let d: Value = serde_json::from_str(input).unwrap_or(Value::Null);
    let Some(seat) = s.seat(name)? else { return Ok(None) };
    // the size of the node's context: by the end of its transcript, else as its status line last gave it
    let ctx = || d.get("transcript_path").and_then(Value::as_str).and_then(|path| transcript_end(path, TAIL)).and_then(|x| tail_ctx(&x)).or(seat.ctx);
    let block = |reason: String| serde_json::json!({"decision": "block", "reason": reason}).to_string();
    // (a turn is open from its prompt, or from the first tool call that ends in it, until it ends: `kfk down` stops a
    // node between turns. Written only when it changes: a tool call ends every few seconds.)
    let in_turn = |open: bool| if seat.turn.is_some() == open { Ok(()) } else { s.seat_in_turn(name, open) };
    match event {
        "tool" => {
            // A tool call of an agent the node started is not a step of the node's own turn, and says nothing of
            // one: such an agent may work in the background, past the end of the turn that started it.
            if d.get("agent_id").is_some() {
                return Ok(None);
            }
            in_turn(true)?;
            // a fleet that is being taken down: the node is told so, once, before anything about its session
            if let Some(hold) = s.fleet_hold()?.filter(|hold| seat.wound != Some(hold.since)) {
                s.seat_wound(name, hold.since)?;
                return Ok(Some(block(WOUND.to_string())));
            }
            // (a node that is asked already is not told twice, so its transcript is not read for it)
            if seat.renew != stage::NONE {
                return Ok(None);
            }
            Ok(mid_turn(s, &seat, ctx())?.map(block))
        }
        "stop" => {
            let ctx = ctx();
            let n = |k: &str| d.get(k).and_then(Value::as_array).map_or(0, |a| a.len());
            let said = d.get("last_assistant_message").and_then(Value::as_str).unwrap_or("");
            Ok(match turn_end(s, &seat, ctx, said, (n("background_tasks"), n("session_crons")), now())? {
                Verdict::Go => in_turn(false).map(|_| None)?,
                // (asked for its hand-off: the turn goes on)
                Verdict::Ask(reason) => in_turn(true).map(|_| Some(block(reason)))?,
            })
        }
        "prompt" => {
            in_turn(true)?;
            turn_begins(s, &seat, d.get("prompt").and_then(Value::as_str).unwrap_or("")).map(|_| None)
        }
        // (a turn that an error of the API ended: it is over, and nothing can be asked of the node at its end)
        "failed" => in_turn(false).map(|_| None),
        // (the size before it: the last answer in the transcript was given before the compaction. What Claude Code
        // puts on record with the compaction is written after this hook has run)
        "compact" => compacted(s, &seat, ctx()),
        // (a session whose context was full in a turn is replaced when the turn ends; any other goes on from the
        // summary)
        "precompact" => Ok((s.cfgi("node_fresh") > 0).then(|| if full(s, &seat, ctx()) { SUMMARY } else { SUMMARY_IDLE }.to_string())),
        _ => Ok(None),
    }
}
