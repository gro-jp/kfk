//! one task: attempts with escalation
use crate::prelude::*;
use kfk_store::for_agents;

/// how long after an attempt that could not read the token store its runner looks at the store for the first time
pub const LOOK: Duration = Duration::from_secs(2);

/// How long after a look at the store that was in vain the next one follows, `pause` having gone before it: twice as
/// long each time, up to a minute. (On a Mac each look may put up a dialog.)
pub fn next_look(pause: Duration) -> Duration {
    (pause * 2).min(Duration::from_secs(60))
}

/// what a runner waits for whose attempt could not read the token store
struct Locked {
    /// the account whose token was asked for
    slot: i64,
    /// when the store is looked at next
    at: Instant,
    /// what the task says meanwhile
    says: String,
}

/// the runner of one task: attempts with escalation until its check passes or the attempts run out
pub fn run_task(s: &Store, vault: &dyn Vault, tid: i64) -> Result<()> {
    let me = std::process::id() as i64;
    // The task was claimed in this runner's name before it was let through its gate (a runner started by an older
    // kfk finds its task claimed for nobody yet, and takes it). It is this runner's while it is running under this
    // runner's name; once it has been taken away (paused and its agent stopped, dropped, requeued, given to
    // another runner) there is nothing left to do here, and every write below is refused by the store.
    if !s.take_over(tid, me)? {
        return Ok(());
    }
    let last = |status: &str, result: &str| s.finish(tid, me, status, result).map(|_| ());
    let seen = s.last_run()?; // (of the task's attempts, this runner goes by its own: those that begin after this)
    let mut dry: Option<f64> = None; // since when the task has had no account
    let mut spent: Vec<i64> = vec![]; // an account for each attempt there that worked and was refused with no window named
    let mut unmade: Option<Instant> = None; // since when the task's worktree has been there and not finished
    let mut unread = false; // the task says that it waits for the settings file to be put right
    let mut locked: Option<Locked> = None; // the token store could not be read
    let mut pause = LOOK; // how long before it is looked at next
    let mut signed_in: Vec<i64> = vec![]; // the accounts that held no token when an attempt was there, and hold one since
    loop {
        let t = s.task(tid)?;
        let attempt_no = t.attempts + 1;
        if attempt_no > t.max_attempts.unwrap_or_else(|| s.cfgi("max_attempts")) && s.mine(tid, me)? {
            if !s.held(tid)? {
                return last("failed", &format!("check still failing after {} attempts", t.attempts));
            }
            s.waiting(tid, me, "waiting: to be resumed; it has no attempt left")?; // (nothing is decided on it before)
            std::thread::sleep(Duration::from_millis(1500));
            continue;
        }
        // A worktree that is not whole is not worked in. The git of an earlier attempt's runner may still be making
        // it (the task was stopped and resumed meanwhile, or that runner died): it is waited for, before a place
        // among the agents is asked for, and the task says what it waits for. One that stays so is given up on: the
        // task is set aside, and told what to do. Nothing is decided while the task is held or an earlier attempt
        // of it is at work (whatever state its worktree is in), and the time does not run; nor does it while the
        // machine sleeps. A task that was taken away is left. One that is given another worktree goes on in that.
        if let Some(NotWhole(why)) = worktree_unfinished(s, &t, unmade.is_some()) {
            if !s.mine(tid, me)? {
                return Ok(());
            }
            let busy = s.runs_of(tid)?.iter().any(|r| r.status == "running");
            let held = busy || s.held(tid)?;
            let since = *if held { unmade.insert(Instant::now()) } else { unmade.get_or_insert_with(Instant::now) };
            let over = !held && since.elapsed().as_secs_f64() >= s.cfgi("worktree_wait_s") as f64;
            // (looked at once more, now that nobody was seen at work on it: they may have left it whole since)
            if let Some(NotWhole(why)) = over.then(|| worktree_unfinished(s, &t, true)).flatten() {
                return last("blocked", &format!("kfk could not run it: {why}. {}", another(&t)));
            }
            if busy {
                let _ = recover(s);
            }
            s.waiting(tid, me, &if busy { BUSY.to_string() } else { format!("waiting: {why}") })?;
            std::thread::sleep(Duration::from_millis(1500));
            continue;
        }
        // (the wait is over: what the task was waiting for is not left on it)
        if unmade.take().is_some() {
            s.runs_again(tid, me)?;
        }
        // No attempt begins while the settings file cannot be read: the kfk that would be its process stops on the
        // file, as every kfk does that starts then, and the runner would begin one attempt after another over a file
        // that is broken for a moment (an editor that writes in place, a slip of the hand), each given its place and
        // ended as an error that is not counted (below). The runner waits for it to be put right instead, and the
        // task says what it waits for; then it goes on by itself. A task that was taken away meanwhile is left.
        if let Err(e) = kfk_store::settings::read(&s.kh) {
            if !s.mine(tid, me)? {
                return Ok(());
            }
            unread = true;
            s.waiting(tid, me, &format!("waiting: {e}"))?;
            std::thread::sleep(Duration::from_millis(1500));
            continue;
        }
        // (that wait is over too: also where no attempt begins yet, because the task is paused or no place is free)
        if std::mem::take(&mut unread) {
            s.runs_again(tid, me)?;
        }
        // Nor does one while the token store cannot be read, once an attempt found it so (below). The runner waits,
        // holding no agent's place, and the task says for what. The account whose token it was is asked first, and
        // another only where that one holds none or is off by now. With no account on, no token is needed.
        if let Some(l) = &mut locked {
            if !s.mine(tid, me)? {
                return Ok(());
            }
            let mut on: Vec<i64> = s.pool()?.iter().filter(|a| !a.off).map(|a| a.slot).collect();
            on.sort_by_key(|slot| *slot != l.slot);
            if !on.is_empty() && Instant::now() < l.at {
                s.waiting(tid, me, &l.says)?; // (again, where another wait above had its own word meanwhile)
                std::thread::sleep(Duration::from_millis(500));
                continue;
            }
            if let Some(e) = kfk_token::unread(vault, &on) {
                (l.at, l.says) = (Instant::now() + pause, format!("waiting: {UNREAD} ({e})"));
                pause = next_look(pause);
                continue;
            }
            locked = None;
            s.runs_again(tid, me)?;
        }
        // (asked again after every wait below, with the task and its worktree looked at anew: a wait can be long)
        let (model, effort) = route::route(&s.cfg(&format!("ladder_{}", t.class)), attempt_no, &t.model, &t.effort);
        // An account that refused an attempt of this runner for a limit is left alone, and tried again when the
        // refusal is over (`kept_from` says which runner goes back, and when). What the task met before this
        // runner had it does not count: a runner that is started by hand tries at once, as its owner means it to.
        let never = given_up(&spent);
        let kept = still_kept(vault, kept_from(s, tid, seen, &model, dry.is_some(), &never)?, &mut signed_in);
        // (Those whose refusal is over, among the ones that it leaves alone all the same: it goes back to them before the
        // task costs money by use on an API key, or waits for a place there.)
        let rested: Vec<i64> = kept.iter().filter(|k| k.again && k.until <= now()).map(|k| k.slot).collect();
        let rid = match s.begin_run_or(tid, me, attempt_no, &model, &effort, &kept.iter().map(|k| k.slot).collect::<Vec<_>>(), &rested)? {
            Gate::Started { run, .. } => run,
            Gate::Spoken(slot) => {
                // (as at the gate below: what the amount is set aside for may be the attempt of a dead runner)
                let _ = recover(s);
                s.waiting(tid, me, &kfk_store::spoken(slot))?;
                std::thread::sleep(Duration::from_millis(1000));
                continue;
            }
            Gate::Full => {
                // (A place may be held by the attempt of a dead runner that nobody has ended yet. If the
                // recovery fails, this runner goes on waiting: it does not give up its task over that.)
                let _ = recover(s);
                s.runs_again(tid, me)?; // (what it waited for before is not what it waits for now)
                std::thread::sleep(Duration::from_millis(1000));
                continue;
            }
            Gate::Held => {
                std::thread::sleep(Duration::from_millis(1500)); // paused: wait here to be resumed
                continue;
            }
            Gate::Busy => {
                // Another attempt is still at work in this worktree (the task was put back by hand while its
                // agent worked). If its runner is dead, that is found out here; if not, it is waited for, and
                // the task says what it waits for.
                let _ = recover(s);
                s.waiting(tid, me, BUSY)?;
                std::thread::sleep(Duration::from_millis(1500));
                continue;
            }
            Gate::Lost => return Ok(()), // taken away, before the first attempt or while this runner waited
            Gate::NoAccount => {
                // (the moment the wait began is fixed before it is measured: at `capacity_wait_s` 0 the task is
                // set aside at this look, and not at the next one, by which time it would count as waiting)
                let since = *dry.get_or_insert_with(now);
                // (nor is there a wait where this runner goes back to none of the accounts there are)
                if now() - since >= s.cfgi("capacity_wait_s") as f64 || in_vain(s, &never)? {
                    return last("blocked", &no_account(s, &model, &kept, false)?);
                }
                s.waiting(tid, me, &format!("waiting: {}", no_account(s, &model, &kept, true)?))?;
                std::thread::sleep(Duration::from_millis(2000));
                continue;
            }
        };
        // (the wait for an account is over, unless this attempt is refused for a limit as well: below)
        let waited = dry.take();
        let _ = s.runs_again(tid, me); // (a text that is tidied: the attempt goes on without it)
        // Where the attempt works is decided here, and its worktree made, before the attempt's process is there
        // (`place`): a stop reaches that process and all it has started; it does not reach this runner.
        //
        // The attempt is a process of its own (`kfk _attempt`). It gives its verdict itself, and what became of it
        // is read from the store when it has ended.
        let started = place(s, rid).and_then(|_| start_attempt(s, rid)).map(|mut p| p.wait());
        let run = s.run(rid)?;
        // (a look that found the store readable does not begin the pauses anew: only an attempt does that was not
        // kept from its token)
        if !run.note.starts_with(UNREAD) {
            pause = LOOK;
        }
        match (started, run.status.as_str()) {
            (Ok(_), "pass") => return Ok(()),
            (Ok(_), "fail") => {}
            // Refused for a limit: not counted, and this runner leaves the account alone for a while (above). An
            // attempt that was refused before it did anything has not ended the task's wait for an account: the
            // time waited goes on, so that `capacity_wait_s` bounds the whole of it. One that worked first has
            // ended it: hours of work between two limits are no time spent waiting.
            //
            // But where it worked and the server named no window, kfk cannot tell a refusal from an agent whose
            // output only reads like one (it was cut off at its time limit, or wrote such words itself). A runner
            // that waits goes back to that account once, when the quarter of an hour is over, and after a second
            // such attempt there no more (`given_up`): attempts of that kind, which are not counted, stay at two
            // for each account, and at one where the runner does not wait and no attempt was judged in between.
            (Ok(_), "limit") => {
                s.unattempt(tid, me)?;
                signed_in.retain(|slot| *slot != run.slot); // (what it held then, it does not hold now)
                if run.weighted() == 0 {
                    dry = waited;
                    // The time waited is looked at here too. Where the accounts refuse in turn, and each only
                    // after a while, the refusal of the one before is over by then: an account is free at every
                    // look, and the look without one, which ends the wait, would never come again.
                    if dry.is_some_and(|since| now() - since >= s.cfgi("capacity_wait_s") as f64) {
                        // (of all that refused, and not only those it would leave alone now: one whose refusal is
                        // over has room, and the task says so)
                        let refused = refusals(s, tid, seen, &model, &never)?.into_iter().map(|(k, _)| k).collect();
                        return last("blocked", &no_account(s, &model, &still_kept(vault, refused, &mut signed_in), false)?);
                    }
                } else if unexplained(s, &run)? {
                    spent.push(run.slot);
                }
            }
            // It started no agent, as the token store could not be read: not counted, and waited for (above).
            (Ok(_), "error") if run.note.starts_with(UNREAD) => {
                s.unattempt(tid, me)?;
                locked = Some(Locked { slot: run.slot, at: Instant::now() + pause, says: format!("waiting: {}", run.note) });
                pause = next_look(pause);
            }
            // It started no agent, as the yes to its key was given anew meanwhile: not counted, and the next one, which
            // that yes covers, begins at once.
            (Ok(_), "error") if run.note == crate::paid::RENEWED => {
                s.unattempt(tid, me)?;
                dry = waited;
            }
            // It never had a process: there was no place for it to work, or kfk could not be started. It is not
            // counted. A worktree that turned out not to be whole is waited for, above; for anything else the task
            // is set aside, if it is not paused: then its place is decided again when it is resumed.
            (Err(e), "running") => {
                s.never_ran(rid, tid, me, &e.to_string())?;
                if e.is::<NotWhole>() {
                    unmade.get_or_insert_with(Instant::now);
                } else if !s.held(tid)? {
                    return last("blocked", &format!("kfk could not run it: {e}"));
                }
                std::thread::sleep(Duration::from_millis(1500));
            }
            // Ended from outside while it ran: its ticket was paused and its agent stopped, or this runner was
            // taken for dead. This runner has no word of its own on it. What the agent had spent is put on record
            // (once more, if the attempt's own process got to it before it was made to stop).
            (_, "paused" | "lost") => return account_late(s, &run),
            // Its process ended and never put itself on record: the kfk that was started for it could not begin (one
            // that starts while the settings file cannot be read stops there, with the reason: the file broke after
            // this runner looked at it, above, while the attempt was given its place, which on a first attempt is a
            // whole `git worktree add`). No agent was started, so nothing is left at work and nothing was spent. It
            // is not counted, like one that never had a process: the rung of the ladder it was on is the next
            // attempt's. While the file still cannot be read, the task is not set aside over it: the wait above has
            // it, says what is wrong, and goes on when the file is right (or leaves a task that was taken away).
            // Otherwise (the file is right again by now, or the process ended for another reason) the task is set
            // aside with what that process said.
            (Ok(_), "running") if run.pid.is_none() => {
                let why = said_before_it_began(s, rid);
                s.never_ran(rid, tid, me, &why)?;
                if kfk_store::settings::read(&s.kh).is_err() {
                    continue;
                }
                return last("blocked", &format!("kfk could not run it: {why}"));
            }
            // It could not do its work, or ended without a verdict (it was killed). What it may have left at work
            // is stopped: this runner started it a moment ago and vouches for it.
            _ => {
                stop_groups(&[kfk_store::Left { run: rid, pid: run.pid.unwrap_or(0), start: run.pid_start, runner: Some(me), runner_start: kfk_util::started(me), work: run.work }], ORPHAN_GRACE);
                let why = if run.status == "error" { run.note.clone() } else { format!("its process ended without a verdict; what it said is in {}/runs/{rid}/kfk.log", s.kh) };
                s.run_end(rid, "error", None, &why)?;
                last("blocked", &format!("kfk could not run it: {why}"))?;
                return account_late(s, &run);
            }
        }
    }
}

/// Why an attempt's process ended before it was the attempt, as that process said it: the last lines of its log
/// that are not blank (kfk's own word on why it stops is its last line; another program's may be several), no
/// more of them than a result can carry, and where the log is.
fn said_before_it_began(s: &Store, rid: i64) -> String {
    let log = format!("{}/runs/{rid}/kfk.log", s.kh);
    let all = String::from_utf8_lossy(&fs::read(&log).unwrap_or_default()).into_owned();
    let said = tail_lines(&all.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n"), 5, 600);
    match said.is_empty() {
        false => format!("its process ended before it started an agent, and said: {} (all it said is in {log})", said.strip_prefix("kfk: ").unwrap_or(&said)),
        true => format!("its process ended before it started an agent, and said nothing (its log is {log})"),
    }
}

/// How long an account is left alone after it refused a request for a limit and named no window, in seconds: by
/// every choice, where the refusal is on record as the `blocked` mark (an attempt's, or that of a question: see
/// `answer`); and by the runner of the task whose attempt was refused, where it waits for an account, whatever is
/// on record. (A runner that does not wait may keep away for longer: `kept_from`.)
pub const KEPT_OUT_S: f64 = 900.0;

/// How long an account is left alone after the server would not sign an attempt in there, in seconds. A credential
/// does not mend itself as a limit does: this is how often one that stays refused is tried.
pub const SIGN_IN_OUT_S: f64 = 3600.0;

/// An account that a runner leaves alone, because it refused an attempt of the runner's task for a limit.
#[derive(Debug, Clone, PartialEq)]
pub struct Kept {
    pub slot: i64,
    /// When the refusal is over. (Past, where the runner leaves the account alone all the same.)
    pub until: f64,
    /// what is known of the refusal where it was one of the account's sign-in (it may be nothing); `None`: the account
    /// refused for a limit
    pub sign_in: Option<String>,
    /// Whether the runner goes back to it when the refusal is over: if it waits for an account, or once another attempt
    /// of the task has been judged since.
    pub again: bool,
}

/// The windows that stand refused on an account's record, bind `model` and do not end before `ended` (when the
/// attempt ended that met the refusal: a window that was over by then is not the one it met). Of each: whether it
/// is kfk's own mark for a refusal that named no window (`blocked`), and when it ends.
fn refused<'a>(wins: &'a Wins, model: &'a str, ended: f64) -> impl Iterator<Item = (bool, f64)> + 'a {
    let stands = wins.iter().filter(move |(k, w)| kfk_usage::binds(k, model) && w.status.as_deref() == Some("rejected"));
    stands.filter_map(|(k, w)| Some((k.starts_with("blocked"), w.reset?))).filter(move |(_, end)| *end >= ended)
}

/// Whether an attempt that worked and was then refused counts towards giving up its account (`given_up`). On a
/// subscription: where the server named no window, as the account's record has it just after. (The record is written by
/// others too: where the status line of a node, or another attempt that ended meanwhile, has replaced the window by then,
/// the refusal counts as one that named none.) On an API key, which has no windows: where the key is left alone for it, by
/// kfk's mark. Not where Claude Code ended the attempt at the last of the amount, or where the key was turned off: the
/// amount bounds those, and only its owner gives another.
fn unexplained(s: &Store, run: &kfk_store::Run) -> Result<bool> {
    let wins = s.account(run.slot)?.map(|a| a.wins).unwrap_or_default();
    let marks: Vec<bool> = refused(&wins, &run.model, run.ended.unwrap_or_default()).map(|(mark, _)| mark).collect();
    Ok(if run.on_key() { marks.contains(&true) } else { !marks.contains(&false) })
}

/// The accounts whose last word to the task was a refusal for a limit, since its runner took it (the attempts that began
/// after run `after`), each with whether an attempt of the task has been judged since: also those that the runner may go
/// back to by now (`kept_from`). An account that has served an attempt of the task since it refused one is not among
/// them (`Store::limited_after`). Nor is an API key, unless the runner has given it up: what kept the task off one is on
/// record for every task alike, as a mark on the account or as a yes that is over, and its owner may have seen to it since.
fn refusals(s: &Store, tid: i64, after: i64, model: &str, never: &[i64]) -> Result<Vec<(Kept, bool)>> {
    let mut all = vec![];
    for (slot, ended, note, judged) in s.limited_after(tid, after)? {
        let account = s.account(slot)?;
        if account.as_ref().is_some_and(|a| a.is_key()) && !never.contains(&slot) {
            continue;
        }
        let wins = account.map(|a| a.wins).unwrap_or_default();
        let until = refused(&wins, model, ended).map(|(_, end)| end).reduce(f64::max).unwrap_or(ended + KEPT_OUT_S);
        all.push((Kept { slot, until, sign_in: was_rejected(&note).map(String::from), again: !never.contains(&slot) }, judged));
    }
    Ok(all)
}

/// Of the accounts that refused an attempt of the task (`refusals`), those that its runner leaves alone.
///
/// Each until the refusal is over, as it is on record with its end: a window that binds `model` and stands refused
/// on the account (the one the server named; or the `blocked` mark, which stands for a refusal that named none).
/// Where nothing of the refusal is on record any more, or no end of it is known: for `KEPT_OUT_S` after the attempt
/// ended. Then the account is tried again, by a runner that waits for an account (`waits`: the task has been
/// without one since its last attempt), and by one whose task has had an attempt judged since: that one was counted,
/// and `max_attempts` bounds those. Any other runner leaves it alone whatever the time: it goes round the accounts
/// once and then waits or gives up, and does not go round them a second time on the heels of the first. (Where each
/// attempt is refused only after a long time, the refusal of the account before is over by then: attempt would follow
/// attempt, none of them counted, with no end.) And no runner goes back to an account in `never` (`given_up`). (Where the
/// task would go to an API key next, or wait for a place there, any runner goes back to one of the others first whose
/// refusal is over: `Store::begin_run_or`.)
///
/// That is all the record says to a runner about the login Claude Code has saved, which no reading of kfk's keeps
/// work from (`kfk_usage::pick`): the server refused this task there, and said until when.
pub fn kept_from(s: &Store, tid: i64, after: i64, model: &str, waits: bool, never: &[i64]) -> Result<Vec<Kept>> {
    let all = refusals(s, tid, after, model, never)?;
    Ok(all.into_iter().filter(|(k, judged)| k.until > now() || !k.again || !(waits || *judged)).map(|(k, _)| k).collect())
}

/// whether an attempt that was refused found no token on its account, by what it said of the refusal
fn without_token(said: Option<&str>) -> bool {
    matches!(said, Some(NO_TOKEN | A_KEY))
}

/// Of the accounts to leave alone (`kept_from`), those that are to be left alone still. One that held no token is not
/// among them once it holds one, or once that cannot be told: its owner has signed it in, and the task goes on there at
/// once. `signed_in` keeps it, so that it is asked no more after that: on a Mac each question may put up a dialog.
fn still_kept(vault: &dyn Vault, mut kept: Vec<Kept>, signed_in: &mut Vec<i64>) -> Vec<Kept> {
    for k in kept.iter().filter(|k| without_token(k.sign_in.as_deref())) {
        if !signed_in.contains(&k.slot) && !matches!(token_of(vault, k.slot), Ok(None)) {
            signed_in.push(k.slot);
        }
    }
    kept.retain(|k| !without_token(k.sign_in.as_deref()) || !signed_in.contains(&k.slot));
    kept
}

/// The accounts that a runner goes back to no more: those where two of its attempts worked and were then refused
/// with no window named (`spent` names an account once for each such attempt).
fn given_up(spent: &[i64]) -> Vec<i64> {
    spent.iter().copied().filter(|slot| spent.iter().filter(|other| *other == slot).count() >= 2).collect()
}

/// Whether a wait for an account would be for nothing: this runner goes back to none of the accounts that agents run on
/// (`for_agents`), nor to the saved login where no subscription is on.
fn in_vain(s: &Store, never: &[i64]) -> Result<bool> {
    let all = for_agents(s.pool()?);
    let login = all.iter().all(|a| a.off);
    Ok(all.iter().all(|a| never.contains(&a.slot)) && (!login || never.contains(&LOGIN)))
}

/// Of these accounts, those that wait for their owner: the mark of a refusal stands on them, whichever family of models it
/// was for, and what refused last there, whichever task it was, was the sign-in, no longer ago than its mark stands (a
/// mark can be that of a limit since, for days: `kfk_diwan::mark_full`). (A new sign-in takes the mark off.)
pub fn refused_at_sign_in(s: &Store, on: &[kfk_store::Account]) -> Result<Vec<i64>> {
    let marked = |wins: &Wins| wins.iter().any(|(k, w)| k.starts_with("blocked") && w.status.as_deref() == Some("rejected") && w.reset.is_some_and(|end| end > now()));
    let mut unmended = vec![];
    for a in on.iter().filter(|a| marked(&a.wins)) {
        if s.last_limit(a.slot, now() - SIGN_IN_OUT_S)?.as_deref().and_then(was_rejected).is_some() {
            unmended.push(a.slot);
        }
    }
    Ok(unmended)
}

/// Why a task was given no account, as the task says it. Every account that is on is at its limit for the model,
/// by what is on record. Or one would take the task, and its runner leaves it alone because it refused the task's
/// last attempt there (`kept_from`): then that account is named, and when its refusal is over; the first of
/// several. The saved login is such an account whenever no account is on.
///
/// `waits`: for a task that waits, whose runner tries again at that time. So it names no account that its runner
/// has given up (the task then says that no account has headroom, as it always did where its runner had tried
/// them all). A task that is set aside is tried again by nobody, and says so: the time is from when it is worth
/// running again, and none where that is now.
///
/// A refused sign-in is not mended by waiting, and it is its owner who mends it. The saved login is always free to
/// take the task, so the task says that of it for as long as it refused the last attempt, with what Claude Code
/// said, which names what to do. Of an account of the pool it says so while the mark of that refusal stands on its
/// record: also beside "no account has headroom", as the mark keeps it out for want of room, like a full one. Once
/// the mark is gone the hour is over, or its owner has signed it in, and it is only tried again.
///
/// An account that holds no token carries no mark, and only the task whose attempt found it so says it: of that
/// account alone where no other is on, and else beside what the others say, as one of them may take the task sooner.
///
/// An API key that kfk turned off is said beside all that, with why: it is where the task would have gone next. One that is
/// on and left alone for a while may take the task before the saved login does: then its time is the one that is said.
///
/// It names no command of kfk's: an orchestrator runs a command that a blocked task names, at once.
fn no_account(s: &Store, model: &str, kept: &[Kept], waits: bool) -> Result<String> {
    let pool = s.pool()?;
    let unpaid: String = pool.iter().filter(|a| !a.unpaid.is_empty()).map(|a| format!("; the API key in slot {} was turned off ({}), which its owner mends", a.slot, a.unpaid)).collect();
    let on = for_agents(pool);
    let limit = s.cfgi("agent_max_util") as f64;
    let has_room = |slot: i64| match slot {
        LOGIN => on.iter().all(|a| a.off),
        _ => on.iter().any(|a| a.slot == slot && kfk_usage::util(&a.wins, model, now()).0.is_none_or(|u| u < limit)),
    };
    let unmended = refused_at_sign_in(s, &on)?;
    let tokenless = |slot: i64| kept.iter().any(|k| k.slot == slot && without_token(k.sign_in.as_deref()));
    // (one that this runner has given up takes the task no sooner)
    let for_good = |slot: i64| waits && kept.iter().any(|k| k.slot == slot && !k.again);
    let others = on.iter().any(|a| !tokenless(a.slot) && !for_good(a.slot));
    let key_at = on.iter().filter(|a| a.is_key() && !for_good(a.slot)).filter_map(|a| kfk_usage::util(&a.wins, model, now()).1).reduce(f64::min);
    let sooner = |k: &Kept| k.slot == LOGIN && key_at.is_some_and(|at| at < k.until);
    let said = match kept.iter().filter(|k| has_room(k.slot) && (!waits || k.again) && !(others && tokenless(k.slot))).min_by(|a, b| a.until.total_cmp(&b.until)) {
        Some(k) => {
            let who = if k.slot == LOGIN { "the saved login".to_string() } else { format!("slot {}", k.slot) };
            // (the attempt's note says `usage limit` of every refusal that is no refused sign-in: of too many
            // requests at once as well, so the task's words claim no more than "a limit")
            let why = match k.sign_in.as_deref() {
                None => "for a limit".to_string(),
                Some("") => "at sign-in".to_string(),
                Some(said) => format!("at sign-in ({said})"),
            };
            let mend = match k.sign_in.as_deref().filter(|what| k.slot == LOGIN || without_token(Some(what)) || unmended.contains(&k.slot)) {
                None => None,
                Some(NO_TOKEN | A_KEY) => Some("its owner signs it in again"),
                Some(what) if what.starts_with(kfk_usage::NOT_ALLOWED) => Some("its owner puts another account in its place"),
                Some(what) if what.starts_with(kfk_usage::OWN_KEY) => Some("its owner mends that key"),
                Some(_) if k.slot == LOGIN => Some("its owner signs in (claude, then /login)"),
                Some(_) => Some("its owner signs it in again"),
            };
            let at = until(if sooner(k) { key_at } else { Some(k.until) });
            let then = match (mend, waits) {
                (Some(mend), true) => format!("{mend}; earliest retry {at}"),
                (Some(mend), false) => format!("{mend}, then run it again"),
                (None, true) => format!("earliest retry {at}"),
                (None, false) if k.until > now() && k.sign_in.is_none() => format!("run it again from {at}"),
                (None, false) => "run it again".to_string(),
            };
            format!("{who} refused its last attempt {why}; {then}")
        }
        None => {
            let reset = on.iter().filter(|a| !(others && tokenless(a.slot))).filter_map(|a| kfk_usage::util(&a.wins, model, now()).1).fold(None, |m: Option<f64>, r| Some(m.map_or(r, |m| m.min(r))));
            let mut out: Vec<String> = unmended.iter().map(|slot| format!("; slot {slot} was refused at sign-in, which its owner mends")).collect();
            out.extend(on.iter().filter(|a| tokenless(a.slot) && !unmended.contains(&a.slot)).map(|a| format!("; slot {} holds no token, which its owner mends", a.slot)));
            format!("no account has headroom for {model}; earliest reset {}{}", until(reset), out.concat())
        }
    };
    Ok(said + &unpaid)
}

/// what a task waits for whose earlier attempt is still at work
const BUSY: &str = "waiting: an earlier attempt of this task is still running (kfk task pause --stop ends it)";
