//! one small call that says whether an account works, and one that says how full it is for a model
use crate::prelude::*;
use kfk_usage::Said;
use std::sync::atomic::{AtomicI32, AtomicUsize, Ordering};
use std::sync::Mutex;

/// One small call on an account, in a throwaway config dir: 0 ok | 1 auth rejected | 2 other, what it printed, and
/// for 2 why, in one line (empty where that is a refusal of something else than the token: `Parsed::not_the_token`).
/// It gets `limit` to answer, and is stopped then with everything it started, as `probe` is.
pub fn ping(tok: Option<&Token>, limit: Duration) -> (i32, Parsed, String) {
    let d = own_dir();
    let extra: Vec<(&str, String)> = if tok.is_some() { vec![("CLAUDE_CONFIG_DIR", d.to_string_lossy().into_owned())] } else { vec![] };
    let args = ["-p", "Reply with the single word OK.", "--model", "haiku", "--output-format", "stream-json", "--verbose"];
    let got = call(&d, &args, clean_env(tok, &extra), Instant::now() + limit);
    let _ = fs::remove_dir_all(&d);
    let (rc, text) = match got {
        Ok((Some(rc), text)) => (rc, text),
        Ok((None, _)) => return (2, Parsed::default(), format!("no answer in {}s", limit.as_secs())),
        Err(why) => return (2, Parsed::default(), why),
    };
    let p = stream::parse(&text);
    if rc == 0 && p.result && !p.error {
        return (0, p, String::new());
    }
    if p.refused(tok.is_some()) {
        return (1, p, String::new());
    }
    let why = if p.auth { String::new() } else { answer(rc, &text, now(), tok.is_some()).why };
    (2, p, why)
}

/// What an account said when it was asked with one small request on a model (`probe`).
#[derive(Debug, Clone, PartialEq)]
pub struct Answer {
    /// `ok`: the request was served. `full`: it was refused for a usage limit. `auth`: the token was refused.
    /// `failed`: anything else, which says nothing of the account.
    pub state: Said,
    /// Why, in one line: for `failed` what the call printed first, or that it did not answer in time; for `full`
    /// and `auth` what Claude Code said. Empty for `ok`.
    pub why: String,
    /// The usage windows it reported, under the names Claude Code gives them (`Store::record_probe` files those
    /// of one family under that family). A refusal for a limit that named no window has the `blocked` mark here.
    pub wins: Wins,
    /// The question was put. `false`: the time for all the questions together (`probe_many`) was over before its
    /// turn came, so the account was not asked at all; its state is `failed`, and `why` says so.
    pub asked: bool,
    /// what the model takes at most on the account, in tokens, where the answer said it; 0: it did not
    pub window: i64,
}

/// What a small call's exit status and its output say (`probe`, which makes the call). `now` dates the `blocked`
/// mark that stands for a refusal which named no window: as an attempt does, it keeps the account out of the
/// choice for a quarter of an hour (`KEPT_OUT_S`).
///
/// It is `full` when a usage window refused the request, or when Claude Code says in words that a usage limit was
/// hit ("usage limit", "limit reached", "You've hit your ... limit"). An error of the API that says only "rate
/// limit" or 429 (too many requests at once, for one) names no usage window and says nothing of how full the
/// account is: that is `failed`, and the account is not marked full for it.
///
/// It is `auth` when the account's credential was refused. `given`: the call was handed a token. A refusal that
/// is not the token's (`Parsed::refused`: it was never sent, or the session had a key of its own) is `failed`, and
/// says so.
pub fn answer(rc: i32, text: &str, now: f64, given: bool) -> Answer {
    let mut p = stream::parse(text);
    let refused = p.wins.values().any(|w| w.status.as_deref() == Some("rejected"));
    let full = refused || ((p.error || !p.result) && says_a_usage_limit(&p.text));
    let state = if rc == 0 && p.result && !p.error { Said::Ok } else if p.refused(given) { Said::Auth } else if full { Said::Full } else { Said::Failed };
    let mut wins = std::mem::take(&mut p.wins);
    if state == Said::Full && !wins.values().any(|w| w.status.as_deref() == Some("rejected")) {
        wins.insert("blocked".to_string(), Win { util: Some(100.0), status: Some("rejected".into()), reset: Some(now + KEPT_OUT_S) });
    }
    // In words: the result's text, as Claude Code words a refusal; of a call that did not get as far as a result,
    // the first thing it printed that is not a line of the stream (an option it does not know, a crash).
    let said = if p.result { p.text.as_str() } else { text };
    let line = first_words(said);
    let why = match state {
        Said::Ok => String::new(),
        _ if p.result && !p.error => format!("it answered, and ended with status {rc}"),
        Said::Auth if p.result => p.refusal(),
        Said::Failed if p.auth => format!("{} ({})", p.not_the_token(), line.unwrap_or_default()),
        _ => line.unwrap_or_else(|| format!("it ended with status {rc} and gave no answer")),
    };
    Answer { state, why, wins, asked: true, window: p.window }
}

/// the first line of a text that is not one of the stream, no longer than a line of kfk's own
pub(crate) fn first_words(text: &str) -> Option<String> {
    text.lines().map(str::trim).find(|l| !l.is_empty() && !l.starts_with('{')).map(|l| l.chars().take(200).collect())
}

/// Claude Code's words for a usage limit that was hit: "Claude usage limit reached", "5-hour limit reached",
/// "You've hit your limit", "You've hit your Fable limit", "You've hit your weekly limit"
fn says_a_usage_limit(text: &str) -> bool {
    let t = text.to_lowercase();
    t.contains("usage limit") || t.contains("limit reached") || t.split("hit your ").skip(1).any(|rest| rest.split_whitespace().take(2).any(|w| w.starts_with("limit")))
}

/// The process groups of the questions that are being asked now (0: a free place), so that they can be stopped
/// when kfk itself is (`stop_questions`). Each question leads a group of its own, which a Ctrl-C at the terminal
/// does not reach.
static ASKING: [AtomicI32; 64] = [const { AtomicI32::new(0) }; 64];

/// Stop every question that is being asked now: each one's process group is killed. For a kfk that is being
/// stopped itself (a Ctrl-C, `kfk diwan stop`): its questions would go on without it. This does only what a signal
/// handler may do: it reads the list of groups and sends each a signal. What the questions were given to write in
/// is left behind.
pub fn stop_questions() {
    for g in &ASKING {
        let g = g.load(Ordering::SeqCst);
        if g > 0 {
            unsafe { libc::killpg(g, libc::SIGKILL) };
        }
    }
}

/// Ask an account how it stands for `model`: one small request (about 400 input tokens), and what came back.
/// Requests on fable report a window of fable's own beside the general ones; what a node's status line and the
/// call of `ping` (on haiku) never show.
///
/// The call gets `limit` to answer. After that it is stopped, with everything it started, and the answer is
/// `failed`: this never waits longer than the limit and the few seconds the stopping takes. A `claude` that
/// cannot be started, or that does not know the options of the call (an older Claude Code), is `failed` too, with
/// what it said.
pub fn probe(tok: Option<&Token>, model: &str, limit: Duration) -> Answer {
    ask(tok, model, Instant::now() + limit, &format!("no answer in {}s", limit.as_secs()))
}

/// a directory of its own for one call: it runs there, and what it prints is kept there while it runs
pub(crate) fn own_dir() -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("kfk-ask-{}", uuid::Uuid::new_v4()));
    let _ = fs::create_dir_all(&d);
    d
}

/// the arguments of the small request, on `model`
pub(crate) fn small(model: &str) -> [&str; 12] {
    ["-p", "Reply with the single word OK.", "--model", model, "--output-format", "stream-json", "--verbose", "--system-prompt", "Reply with one word.", "--tools", "", "--no-session-persistence"]
}

/// One call of Claude Code in the directory `d`, with nothing in its environment but `env`: its exit status (`None`: it
/// was stopped at `end`, with everything it started) and all that it printed. The error says why none was started.
pub(crate) fn call(d: &std::path::Path, args: &[&str], env: Vec<(String, String)>, end: Instant) -> Result<(Option<i32>, String), String> {
    // What it prints goes into a file: nothing has to read a pipe while it runs, so a call that prints much is not
    // held up, and one that leaves something behind which keeps its output open does not hold this up. It leads a
    // process group of its own, by which all of it is stopped when its time is over.
    let said = d.join("kfk-answer");
    let started = File::create(&said).map_err(|e| std::io::Error::new(e.kind(), format!("{} cannot be written: {e}", said.display()))).and_then(|out| {
        Command::new(claude_bin()).args(args).current_dir(d).env_clear().envs(env).stdin(Stdio::null()).stdout(out.try_clone()?).stderr(out).process_group(0).spawn()
    });
    let mut p = started.map_err(|e| format!("cannot start {}: {e}", claude_bin()))?;
    // (on the list of questions being asked while it runs; when the list is full, it is not on it)
    let pid = p.id() as i32;
    let listed = ASKING.iter().position(|x| x.compare_exchange(0, pid, Ordering::SeqCst, Ordering::SeqCst).is_ok());
    let rc = loop {
        if let Ok(Some(st)) = p.try_wait() {
            break Some(st.code().unwrap_or(-1));
        }
        if Instant::now() >= end {
            kill_group(&mut p, 2);
            break None;
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    // (off the list again; one that was not on it, as the list was full, has nothing to take off)
    if let Some(i) = listed { ASKING[i].store(0, Ordering::SeqCst) }
    Ok((rc, String::from_utf8_lossy(&fs::read(&said).unwrap_or_default()).into_owned()))
}

/// the call of `probe`, until `end`; `late` is what to say of one that was stopped then
fn ask(tok: Option<&Token>, model: &str, end: Instant, late: &str) -> Answer {
    let d = own_dir();
    let extra: Vec<(&str, String)> = if tok.is_some() { vec![("CLAUDE_CONFIG_DIR", d.to_string_lossy().into_owned())] } else { vec![] };
    let none = |why: String| Answer { state: Said::Failed, why, wins: Wins::new(), asked: true, window: 0 };
    let got = match call(&d, &small(model), clean_env(tok, &extra), end) {
        Ok((Some(rc), text)) => answer(rc, &text, now(), tok.is_some()),
        Ok((None, _)) => none(late.to_string()),
        Err(why) => none(why),
    };
    let _ = fs::remove_dir_all(&d);
    got
}

/// one question of `probe_many`: the account in a slot, by its token (`None`: the saved login), and the model
#[derive(Debug, Clone)]
pub struct Question {
    pub slot: i64,
    pub tok: Option<Token>,
    pub model: String,
}

/// Ask many accounts at once: at most `at_once` calls at the same time, each with `each` to answer, and all of
/// them together with `all`. The answers are in the order of the questions, one for each.
///
/// What the time for all of them cuts off is `failed`, and says so: a call that was still running then, and every
/// question that had not been asked yet (which is not `asked`: nothing is known of that account, not even that it
/// gave no answer). So this returns after `all` and the few seconds the stopping takes, however many questions
/// there are. Nothing is read or written here but what the calls print: the store is not
/// touched, and the caller records the answers.
pub fn probe_many(asks: &[Question], at_once: usize, each: Duration, all: Duration) -> Vec<Answer> {
    let (end, next, over) = (Instant::now() + all, AtomicUsize::new(0), format!("the {}s for all the questions together were over", all.as_secs()));
    let got: Mutex<Vec<Option<Answer>>> = Mutex::new(vec![None; asks.len()]);
    std::thread::scope(|sc| {
        for _ in 0..at_once.clamp(1, asks.len().max(1)) {
            sc.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::SeqCst);
                let Some(q) = asks.get(i) else { break };
                let left = end.saturating_duration_since(Instant::now());
                let a = if left.is_zero() {
                    Answer { state: Said::Failed, why: format!("not asked: {over}"), wins: Wins::new(), asked: false, window: 0 }
                } else if left < each {
                    ask(q.tok.as_ref(), &q.model, end, &format!("no answer before {over}"))
                } else {
                    probe(q.tok.as_ref(), &q.model, each)
                };
                got.lock().unwrap()[i] = Some(a);
            });
        }
    });
    got.into_inner().unwrap().into_iter().map(|a| a.expect("every question has an answer")).collect()
}
