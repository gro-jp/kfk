mod common;
use common::*;
use kfk_usage::{pick_node, Need, NodeCand, Said, Tier};

// What Claude Code 2.1.337 printed for the small call (`kfk_engine::probe`), measured on 2026-12-06; of each
// answer, the line that reports the windows.
/// a request on fable, on an account with room
const FABLE_ROOM: &str = r#"{"type":"rate_limit_event","rate_limit_info":{"status":"allowed","resetsAt":1796990400,"rateLimitType":"seven_day","overageStatus":"rejected","overageDisabledReason":"org_level_disabled","isUsingOverage":false,"unifiedWindows":{"seven_day":{"utilization":0.29,"resetsAt":1796990400,"status":"allowed"},"seven_day_overage_included":{"utilization":0.32,"resetsAt":1796990400,"status":"allowed"}}}}"#;
/// a request on fable, on an account whose window for fable is full
const FABLE_FULL: &str = r#"{"type":"rate_limit_event","rate_limit_info":{"status":"rejected","resetsAt":1797066000,"rateLimitType":"seven_day_overage_included","overageStatus":"rejected","overageDisabledReason":"org_level_disabled","isUsingOverage":false,"unifiedWindows":{"seven_day":{"utilization":0.62,"resetsAt":1797066000,"status":"allowed"},"seven_day_overage_included":{"utilization":1,"resetsAt":1797066000,"status":"rejected","surpassedThreshold":1}}}}"#;
/// a request on opus, on that same account: fable's window is not reported, and does not bind it
const OPUS_ROOM: &str = r#"{"type":"rate_limit_event","rate_limit_info":{"status":"allowed_warning","resetsAt":1797066000,"rateLimitType":"seven_day","utilization":0.62,"overageStatus":"rejected","overageDisabledReason":"org_level_disabled","isUsingOverage":false,"unifiedWindows":{"seven_day":{"utilization":0.62,"resetsAt":1797066000,"status":"allowed"}}}}"#;

fn reported(line: &str) -> Wins {
    kfk_stream::parse(line).wins
}
fn one(name: &str, util: f64, status: Option<&str>) -> Wins {
    [(name.to_string(), Win { util: Some(util), reset: None, status: status.map(String::from) })].into_iter().collect()
}
/// the windows on record, as (name, per cent, the window refused a request)
fn on_record(s: &Store, slot: i64) -> Vec<(String, f64, bool)> {
    s.account(slot).unwrap().unwrap().wins.into_iter().map(|(k, w)| (k, w.util.unwrap(), w.status.as_deref() == Some("rejected"))).collect()
}
fn row(name: &str, util: f64, full: bool) -> (String, f64, bool) {
    (name.to_string(), util, full)
}

#[test]
fn an_answer_takes_the_place_of_what_was_known_for_its_family() {
    let s = temp();
    s.put_account(2, "a@example.com", "2026-12-06").unwrap();
    // from before: the general windows as a node's status line gave them, a window of fable's that refused a
    // request, the mark of a refusal that named no window, and a window of opus's
    s.record_windows(2, &one("seven_day", 50.0, None), "fable").unwrap();
    s.record_windows(2, &one("five_hour", 10.0, None), "fable").unwrap();
    s.record_windows(2, &one("seven_day_overage_included", 100.0, Some("rejected")), "fable").unwrap();
    s.record_windows(2, &one("blocked", 100.0, Some("rejected")), "fable").unwrap();
    s.record_windows(2, &one("seven_day_of_its_own", 7.0, None), "opus").unwrap();
    assert!(s.account(2).unwrap().unwrap().probed.is_empty());
    // fable is served: its windows are the ones it reported now, and the mark is gone; the general window it
    // reported is the newer one; the five hours, which it did not report, and what is opus's stay
    let before = kfk_util::now();
    s.record_probe(2, "claude-fable-5-2", Said::Ok, &reported(FABLE_ROOM)).unwrap();
    assert_eq!(on_record(&s, 2), [row("five_hour", 10.0, false), row("seven_day", 29.0, false), row("seven_day_of_its_own@opus", 7.0, false), row("seven_day_overage_included@fable", 32.0, false)]);
    let a = s.account(2).unwrap().unwrap();
    let asked = a.probed["fable"];
    assert_eq!((a.probed.len(), asked.state, a.asof, a.wins["seven_day"].reset), (1, Said::Ok, Some(asked.at), Some(1796990400.0)));
    assert!(asked.at >= before && asked.at <= kfk_util::now());
    assert_eq!(kfk_usage::util(&a.wins, "fable", 0.0), (Some(32.0), Some(1796990400.0)));
    // fable is refused: its window says so, with when it resets
    s.record_probe(2, "fable", Said::Full, &reported(FABLE_FULL)).unwrap();
    assert_eq!(on_record(&s, 2), [row("five_hour", 10.0, false), row("seven_day", 62.0, false), row("seven_day_of_its_own@opus", 7.0, false), row("seven_day_overage_included@fable", 100.0, true)]);
    let a = s.account(2).unwrap().unwrap();
    assert_eq!((a.probed["fable"].state, kfk_usage::util(&a.wins, "fable", 0.0)), (Said::Full, (Some(100.0), Some(1797066000.0))));
    // opus is served on the same account: each family has its own answer, and fable's window stays full
    s.record_probe(2, "opus", Said::Ok, &reported(OPUS_ROOM)).unwrap();
    assert_eq!(on_record(&s, 2), [row("five_hour", 10.0, false), row("seven_day", 62.0, false), row("seven_day_overage_included@fable", 100.0, true)]);
    let a = s.account(2).unwrap().unwrap();
    assert_eq!(a.probed.iter().map(|(fam, p)| (fam.as_str(), p.state)).collect::<Vec<_>>(), [("fable", Said::Full), ("opus", Said::Ok)]);
    // (asked for by the model a node runs on, whatever its full name)
    assert_eq!((a.probed_for("claude-opus-5-5").map(|p| p.state), a.probed_for("fable").map(|p| p.state), a.probed_for("haiku")), (Some(Said::Ok), Some(Said::Full), None));
    assert_eq!((kfk_usage::util(&a.wins, "opus", 0.0).0, kfk_usage::util(&a.wins, "fable", 0.0).0), (Some(62.0), Some(100.0)));
    // an answer that reports no window at all still says that the family is served
    s.record_probe(2, "fable", Said::Ok, &Wins::new()).unwrap();
    assert_eq!(on_record(&s, 2), [row("five_hour", 10.0, false), row("seven_day", 62.0, false)]);
    assert_eq!(s.account(2).unwrap().unwrap().probed["fable"].state, Said::Ok);
}

#[test]
fn how_full_an_account_was_when_it_answered_is_kept_beside_the_answer() {
    let s = temp();
    s.put_account(0, "a@example.com", "").unwrap();
    s.record_windows(0, &one("five_hour", 10.0, None), "fable").unwrap();
    let util = || s.account(0).unwrap().unwrap().probed["fable"].util;
    // served: the fullest window that binds the model, as the record stands with what it reported
    s.record_probe(0, "fable", Said::Ok, &one("seven_day", 40.0, None)).unwrap();
    assert_eq!(util(), Some(40.0));
    // a node's status line that comes after it changes the windows, and not what the answer said
    s.record_windows(0, &one("seven_day", 99.0, None), "fable").unwrap();
    assert_eq!((util(), kfk_usage::util(&s.account(0).unwrap().unwrap().wins, "fable", 0.0).0), (Some(40.0), Some(99.0)));
    // refused for a limit: the window that refused it is full; a token that was refused, or no answer, says nothing
    s.record_probe(0, "fable", Said::Full, &one("seven_day_overage_included", 100.0, Some("rejected"))).unwrap();
    assert_eq!(util(), Some(100.0));
    for said in [Said::Auth, Said::Failed] {
        s.record_probe(0, "fable", said, &one("seven_day", 1.0, None)).unwrap();
        assert_eq!(util(), None);
    }
}

#[test]
fn a_question_that_got_no_answer_leaves_the_windows_as_they_are() {
    let s = temp();
    s.put_account(0, "a@example.com", "").unwrap();
    s.put_account(1, "b@example.com", "").unwrap();
    s.record_probe(0, "fable", Said::Full, &reported(FABLE_FULL)).unwrap();
    let before = s.account(0).unwrap().unwrap();
    // a token that was refused, and a call that said nothing: when and what is on record, and nothing else changes,
    // whatever windows come with it
    for said in [Said::Auth, Said::Failed] {
        s.record_probe(0, "fable", said, &reported(FABLE_ROOM)).unwrap();
        let a = s.account(0).unwrap().unwrap();
        assert_eq!((a.wins.clone(), a.asof, a.probed["fable"].state), (before.wins.clone(), before.asof, said));
        assert!(a.probed["fable"].at >= before.probed["fable"].at);
    }
    // an account that nothing is known of: only that it was asked
    s.record_probe(1, "opus", Said::Failed, &Wins::new()).unwrap();
    let b = s.account(1).unwrap().unwrap();
    assert_eq!((b.wins.len(), b.asof, b.probed["opus"].state), (0, None, Said::Failed));
    // a slot that holds no account is not written, and no account is made for it
    s.record_probe(7, "fable", Said::Ok, &reported(FABLE_ROOM)).unwrap();
    assert!(s.account(7).unwrap().is_none());
    assert_eq!(s.pool().unwrap().len(), 2);
    // a new sign-in is another account, as far as anyone knows: what the one before said is forgotten
    s.put_account(0, "c@example.com", "2026-12-06").unwrap();
    let a = s.account(0).unwrap().unwrap();
    assert!(a.probed.is_empty() && a.wins.is_empty());
    assert_eq!(s.account(1).unwrap().unwrap().probed.len(), 1);
    // another label is not a new sign-in
    s.record_probe(0, "fable", Said::Ok, &reported(FABLE_ROOM)).unwrap();
    assert!(s.set_label(0, "d@example.com").unwrap() && s.set_off(0, true).unwrap());
    assert_eq!(s.account(0).unwrap().unwrap().probed["fable"].state, Said::Ok);
}

#[test]
fn how_often_accounts_are_asked_is_a_setting() {
    let s = temp();
    assert_eq!((s.cfgi("probe_fresh_s"), s.cfgi("probe_every_s")), (600, 1800));
    s.set_cfg("probe_every_s", "0").unwrap();
    s.set_cfg("probe_fresh_s", "90").unwrap();
    assert_eq!((s.cfgi("probe_fresh_s"), s.cfgi("probe_every_s")), (90, 0));
    assert!(s.set_cfg("probe_every_s", "often").is_err());
}

/// the accounts of the pool as places for a seat, as whoever places a node gives them to the choice
fn places(s: &Store, seat: &Seat) -> Vec<NodeCand> {
    let seats = s.seats().unwrap();
    s.pool().unwrap().into_iter().map(|a| NodeCand { slot: a.slot, probed: a.probed_for(&seat.model), others: seats.iter().filter(|x| x.seat != seat.seat && x.state == "up" && x.slot == Some(a.slot)).count(), wins: a.wins }).collect()
}

#[test]
fn a_database_of_the_released_version_opens_and_its_seats_stay_where_they_were() {
    let d = std::env::temp_dir().join(format!("kfk-released-{}", uuid::Uuid::new_v4().simple()));
    std::fs::create_dir_all(&d).unwrap();
    let old = rusqlite::Connection::open(d.join("kfk.db")).unwrap();
    // the two tables as v0.0.15 makes them, and rows as it writes them
    old.execute_batch(
        r#"create table accounts(slot integer primary key, label text, minted text, off integer default 0, windows text default '{}', asof real);
        create table seats(seat text primary key, role text, slot integer, sid text, pid integer, since real, ctx integer, model text default '', effort text default '', state text default 'stopped', restarts text default '[]', idle_since real, note text default '');
        insert into accounts(slot,label,minted) values(0,'a@example.com','2026-11-22'),(1,'b@example.com','2026-11-22');
        update accounts set windows='{"seven_day":{"util":62.0,"reset":1797066000.0,"status":null}}', asof=1796990000.5 where slot=0;
        insert into seats(seat,role,model,effort) values('cos','cos','fable','high'),('o1','orch','opus','high');
        update seats set slot=0, since=1796990000.0, sid='sid-cos', state='up' where seat='cos';
        update seats set slot=1 where seat='o1';"#,
    )
    .unwrap();
    let s = Store::open(d.to_str().unwrap()).unwrap();
    // what it knew is as it was; no account has been asked anything, and no seat is pinned
    let a = s.account(0).unwrap().unwrap();
    assert_eq!((a.label.as_str(), a.wins["seven_day"].util, a.asof, a.probed.len()), ("a@example.com", Some(62.0), Some(1796990000.5), 0));
    let (cos, o1) = (s.seat("cos").unwrap().unwrap(), s.seat("o1").unwrap().unwrap());
    assert_eq!((cos.slot, cos.sid.as_deref(), cos.state.as_str(), cos.pinned, cos.stuck), (Some(0), Some("sid-cos"), "up", false, None));
    assert_eq!((o1.slot, o1.pinned, o1.stuck), (Some(1), false, None));
    // until an account answers, each seat is left on the slot it was on
    let need = |seat: &Seat, t: f64| Need { model: "", cur: seat.slot, pinned: seat.pinned, lim: 95.0, known_since: t - 720.0, now: t, away: false, worst: None };
    let t = kfk_util::now();
    for seat in [&cos, &o1] {
        let c = pick_node(&places(&s, seat), &Need { model: &seat.model, ..need(seat, t) }).unwrap();
        assert_eq!((Some(c.slot), c.kept, c.known, c.tier), (seat.slot, true, false, Tier::Unread));
    }
    // then cos, on fable, leaves the account that is full for fable; the orchestrator, on opus, has no reason to.
    // (The answers are the ones that were measured, with the time their windows reset at put three days from now:
    // a window whose reset has passed is full no longer, whatever it said.)
    let resets = kfk_util::now() as i64 + 3 * 86400;
    let later = |line: &str| reported(&line.replace("1797066000", &resets.to_string()).replace("1796990400", &resets.to_string()));
    s.record_probe(0, "fable", Said::Full, &later(FABLE_FULL)).unwrap();
    s.record_probe(1, "fable", Said::Ok, &later(FABLE_ROOM)).unwrap();
    s.record_probe(0, "opus", Said::Ok, &later(OPUS_ROOM)).unwrap();
    s.record_probe(1, "opus", Said::Ok, &Wins::new()).unwrap();
    let t = kfk_util::now();
    let c = pick_node(&places(&s, &cos), &Need { model: &cos.model, ..need(&cos, t) }).unwrap();
    assert_eq!((c.slot, c.kept, c.tier, c.was.map(|w| (w.tier, w.reset))), (1, false, Tier::Own, Some((Tier::Full, Some(resets as f64)))));
    let c = pick_node(&places(&s, &o1), &Need { model: &o1.model, ..need(&o1, t) }).unwrap();
    assert_eq!((c.slot, c.kept, c.tier), (1, true, Tier::Own));
    // A kfk of the released version that is still running goes on reading and writing: it finds its columns by
    // name, and names the ones it writes. Its statements, as it has them:
    let read = |slot: i64| old.query_row("select * from accounts where slot=?1", [slot], |r| Ok((r.get::<_, String>("label")?, r.get::<_, String>("windows")?, r.get::<_, Option<f64>>("asof")?))).unwrap();
    assert_eq!(read(1).0, "b@example.com");
    old.execute("insert into accounts(slot,label,minted) values(?1,?2,?3) on conflict(slot) do update set label=excluded.label, minted=excluded.minted, windows='{}'", rusqlite::params![2, "c@example.com", "2026-12-06"]).unwrap();
    old.execute("update accounts set windows=?1, asof=?2 where slot=?3", rusqlite::params![r#"{"seven_day":{"util":5.0,"reset":null,"status":null}}"#, 1797000000.0, 2]).unwrap();
    old.execute("insert into seats(seat,role,model,effort) values(?1,?2,?3,?4) on conflict(seat) do update set model=excluded.model, effort=excluded.effort", ["o2", "orch", "opus", "high"]).unwrap();
    old.execute("update seats set slot=?1, since=?2 where seat=?3", rusqlite::params![2, 1797000000.0, "o2"]).unwrap();
    assert_eq!(old.query_row("select slot, state from seats where seat='o2'", [], |r| Ok((r.get::<_, i64>("slot")?, r.get::<_, String>("state")?))).unwrap(), (2, "stopped".to_string()));
    // and what it wrote reads as an account that was never asked, and a seat that is not pinned, nor stuck
    let (c, o2) = (s.account(2).unwrap().unwrap(), s.seat("o2").unwrap().unwrap());
    assert_eq!((c.wins["seven_day"].util, c.probed.len(), o2.slot, o2.pinned, o2.stuck), (Some(5.0), 0, Some(2), false, None));
    // a seat that this kfk marked as stuck is read by it as it was; and the slot it puts on record is the one read
    s.seat_stuck("cos", Some(1797000000.0)).unwrap();
    old.execute("update seats set slot=?1, since=?2 where seat=?3", rusqlite::params![1, 1797000001.0, "cos"]).unwrap();
    assert_eq!(old.query_row("select * from seats where seat='cos'", [], |r| r.get::<_, i64>("slot")).unwrap(), 1);
    // the next open finds the columns there
    drop(s);
    let again = Store::open(d.to_str().unwrap()).unwrap();
    assert_eq!(again.account(0).unwrap().unwrap().probed["fable"].state, Said::Full);
    assert_eq!(again.seats().unwrap().len(), 3);
    assert_eq!(again.seat("cos").unwrap().unwrap().stuck, Some(1797000000.0));
}
