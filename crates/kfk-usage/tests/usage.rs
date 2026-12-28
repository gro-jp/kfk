use std::collections::HashMap;
use kfk_usage::*;


fn w(util: Option<f64>, reset: Option<f64>, status: Option<&str>) -> Win {
    Win { util, reset, status: status.map(String::from) }
}
fn wins(v: &[(&str, Win)]) -> Wins {
    v.iter().map(|(k, x)| (k.to_string(), x.clone())).collect()
}

#[test]
fn family() {
    assert_eq!(fam("claude-fable-5-2"), "fable");
    assert_eq!(fam("opus"), "opus");
    assert_eq!(fam("mystery"), "mystery");
}

#[test]
fn merge_scopes_model_windows() {
    let mut cur = Wins::new();
    merge(&mut cur, &wins(&[("seven_day", w(Some(10.0), None, None)), ("seven_day_oi", w(Some(90.0), None, None)), ("x@opus", w(Some(1.0), None, None))]), "claude-fable-5-2");
    assert!(cur.contains_key("seven_day") && cur.contains_key("seven_day_oi@fable") && cur.contains_key("x@opus"));
}

/// kfk's own mark for a family: of two, the one that ends later stands; a window that the server named is the newest
#[test]
fn of_two_marks_for_a_family_the_later_end_stands() {
    let mut cur = Wins::new();
    let end = |cur: &Wins, k: &str| cur[k].reset;
    for (seen, stands) in [(5000.0, 5000.0), (900.0, 5000.0), (6000.0, 6000.0)] {
        merge(&mut cur, &wins(&[("blocked", w(Some(100.0), Some(seen), Some("rejected"))), ("seven_day_oi", w(Some(100.0), Some(seen), Some("rejected")))]), "fable");
        assert_eq!((end(&cur, "blocked@fable"), end(&cur, "seven_day_oi@fable")), (Some(stands), Some(seen)));
    }
    merge(&mut cur, &wins(&[("blocked", w(Some(100.0), Some(900.0), Some("rejected")))]), "opus");
    assert_eq!((end(&cur, "blocked@fable"), end(&cur, "blocked@opus")), (Some(6000.0), Some(900.0)));
}

#[test]
fn util_picks_worst_live_window_in_scope() {
    let ws = wins(&[
        ("seven_day", w(Some(40.0), Some(2000.0), None)),
        ("five_hour", w(Some(99.0), Some(500.0), None)),        // expired
        ("seven_day_oi@fable", w(Some(80.0), Some(3000.0), None)),
        ("blocked@opus", w(Some(5.0), Some(3000.0), Some("rejected"))),
        ("odd", w(None, None, None)),
    ]);
    assert_eq!(util(&ws, "fable", 1000.0), (Some(80.0), Some(3000.0)));
    assert_eq!(util(&ws, "opus", 1000.0), (Some(100.0), Some(3000.0)));
    assert_eq!(util(&ws, "sonnet", 1000.0), (Some(40.0), Some(2000.0)));
    assert_eq!(util(&Wins::new(), "sonnet", 1000.0), (None, None));
}

#[test]
fn of_two_windows_that_are_as_full_the_one_that_resets_later_says_when_the_account_is_free() {
    // the five hours at 100% end in two hours; the week, which refused the request, in six days. The name that
    // comes first does not decide it.
    let (now, hours2, days6) = (1000.0, 1000.0 + 2.0 * 3600.0, 1000.0 + 6.0 * 86400.0);
    let ws = wins(&[("five_hour", w(Some(100.0), Some(hours2), None)), ("seven_day", w(Some(62.0), Some(days6), Some("rejected"))), ("seven_day_overage_included@fable", w(Some(2.0), Some(days6), None))]);
    assert_eq!(util(&ws, "fable", now), (Some(100.0), Some(days6)));
    let ws = wins(&[("five_hour", w(Some(100.0), Some(days6), None)), ("seven_day", w(Some(100.0), Some(hours2), None))]);
    assert_eq!(util(&ws, "opus", now), (Some(100.0), Some(days6)));
    // one whose reset is not known counts as the later
    let ws = wins(&[("five_hour", w(Some(100.0), Some(hours2), None)), ("seven_day", w(Some(100.0), None, None))]);
    assert_eq!(util(&ws, "opus", now), (Some(100.0), None));
    let ws = wins(&[("five_hour", w(Some(100.0), None, None)), ("seven_day", w(Some(100.0), Some(hours2), None))]);
    assert_eq!(util(&ws, "opus", now), (Some(100.0), None));
}

#[test]
fn every_account_full_the_seat_is_on_the_one_that_is_free_first() {
    // Slot 0: its five hours (a node's status line) end in two hours, but its week refused fable in six days.
    // Slot 1: full for fable, for three days. The seat is on slot 1, and stays: slot 0 is free later.
    let (hours2, days3, days6) = (2000.0 + 2.0 * 3600.0, 2000.0 + 3.0 * 86400.0, 2000.0 + 6.0 * 86400.0);
    let full = Some(Probed { at: 1500.0, state: Said::Full, util: None });
    let zero = NodeCand { slot: 0, wins: wins(&[("five_hour", w(Some(100.0), Some(hours2), None)), ("seven_day", w(Some(100.0), Some(days6), Some("rejected"))), ("seven_day_overage_included@fable", w(Some(2.0), Some(days6), None))]), probed: full, others: 0 };
    let one = NodeCand { slot: 1, wins: wins(&[("seven_day", w(Some(62.0), Some(days3), None)), ("seven_day_overage_included@fable", w(Some(100.0), Some(days3), Some("rejected")))]), probed: full, others: 0 };
    let c = pick_node(&[zero.clone(), one.clone()], &need(Some(1), false)).unwrap();
    assert_eq!((c.slot, c.kept, c.tier, c.reset), (1, true, Tier::Full, Some(days3)));
    assert_eq!(standing(&zero, &need(None, false)).reset, Some(days6));
    // and one that is on slot 0 goes there
    assert_eq!(chosen(&[zero, one], &need(Some(0), true)), Some((1, false)));
}

#[test]
fn pick_prefers_headroom_then_load() {
    let c = |slot, u: f64, off| Cand { slot, off, wins: wins(&[("seven_day", w(Some(u), None, None))]) };
    let none = HashMap::new();
    assert_eq!(pick(&[], "opus", &[], 97.0, &none, 0.0), Some(LOGIN));
    assert_eq!(pick(&[c(0, 50.0, true)], "opus", &[], 97.0, &none, 0.0), Some(LOGIN));
    // the saved login can be left out by whoever asks, as an account can: then there is none
    assert_eq!((pick(&[], "opus", &[LOGIN], 97.0, &none, 0.0), pick(&[c(0, 50.0, true)], "opus", &[0, LOGIN], 97.0, &none, 0.0)), (None, None));
    assert_eq!(pick(&[c(0, 50.0, true)], "opus", &[0], 97.0, &none, 0.0), Some(LOGIN));
    let pool = [c(0, 60.0, false), c(1, 20.0, false), c(2, 5.0, true), c(3, 98.0, false)];
    assert_eq!(pick(&pool, "opus", &[], 97.0, &none, 0.0), Some(1));
    assert_eq!(pick(&pool, "opus", &[1], 97.0, &none, 0.0), Some(0));
    assert_eq!(pick(&pool, "opus", &[0, 1], 97.0, &none, 0.0), None);
    let load: HashMap<i64, f64> = [(1, 50.0)].into_iter().collect();
    assert_eq!(pick(&pool, "opus", &[], 97.0, &load, 0.0), Some(0));
    let unknown = [Cand { slot: 7, off: false, wins: Wins::new() }, c(8, 40.0, false)];
    assert_eq!(pick(&unknown, "opus", &[], 97.0, &none, 0.0), Some(7));
}

#[test]
fn formats() {
    assert_eq!(fmt(&Wins::new(), 0.0), "-");
    let ws = wins(&[("seven_day", w(Some(41.6), None, None)), ("five_hour", w(None, None, None)), ("b@opus", w(None, None, Some("rejected"))), ("old", w(Some(1.0), Some(1.0), None))]);
    assert_eq!(fmt(&ws, 10.0), "b@opus FULL, 5h ?, wk 41%");
    assert_eq!(parse("not json"), Wins::new());
    assert_eq!(parse(r#"{"a":{"util":1.0,"reset":null,"status":null}}"#).len(), 1);
}

#[test]
fn a_window_has_a_short_name() {
    assert_eq!(win_parts("seven_day"), Some((Span::Week, "")));
    assert_eq!(win_parts("five_hour"), Some((Span::FiveHours, "")));
    // what Claude Code calls the window of one family is not looked at: the family says what it binds
    assert_eq!(win_parts("seven_day_overage_included@fable"), Some((Span::Week, "fable")));
    assert_eq!(win_parts("five_hour_anything@opus"), Some((Span::FiveHours, "opus")));
    for other in ["blocked@opus", "seven_day_overage_included", "seven_day_x@", "seven_dayx@fable", "seven_day@fable", "odd", ""] {
        assert_eq!(win_parts(other), None, "{other}");
        assert_eq!(win_name(other), other);
    }
    assert_eq!([win_name("seven_day"), win_name("five_hour"), win_name("seven_day_overage_included@fable"), win_name("five_hour_x@opus")], ["wk", "5h", "wk fable", "5h opus"]);
    // as an account's windows are shown: what a request on fable reported (the general window, and fable's own)
    let ws = wins(&[("seven_day", w(Some(29.0), Some(1796990400.0), Some("allowed"))), ("seven_day_overage_included@fable", w(Some(32.0), Some(1796990400.0), Some("allowed"))), ("five_hour", w(Some(12.5), None, None))]);
    assert_eq!(fmt(&ws, 0.0), "5h 12%, wk 29%, wk fable 32%");
    let full = wins(&[("seven_day", w(Some(62.0), None, Some("allowed"))), ("seven_day_overage_included@fable", w(Some(100.0), None, Some("rejected")))]);
    assert_eq!(fmt(&full, 0.0), "wk 62%, wk fable FULL");
}

#[test]
fn the_windows_that_bind_a_model_are_the_general_ones_and_those_of_its_family() {
    assert!(binds("seven_day", "fable") && binds("five_hour", "claude-opus-5-5") && binds("odd", "haiku"));
    assert!(binds("seven_day_overage_included@fable", "claude-fable-5-2") && binds("blocked@opus", "opus"));
    assert!(!binds("seven_day_overage_included@fable", "opus") && !binds("blocked@opus", "fable"));
    // a model named by nothing is bound by every window
    assert!(binds("seven_day_overage_included@fable", "") && binds("blocked@opus", ""));
    // shown for one model: the windows of other families are left out
    let ws = wins(&[("seven_day", w(Some(20.0), None, None)), ("seven_day_overage_included@fable", w(Some(5.0), None, None)), ("seven_day_x@opus", w(Some(70.0), None, None)), ("blocked@opus", w(Some(100.0), None, Some("rejected")))]);
    assert_eq!(fmt_for(&ws, "fable", 0.0), "wk 20%, wk fable 5%");
    assert_eq!(fmt_for(&ws, "claude-opus-5-5", 0.0), "blocked@opus FULL, wk 20%, wk opus 70%");
    assert_eq!(fmt_for(&ws, "haiku", 0.0), "wk 20%");
    assert_eq!(fmt_for(&wins(&[("seven_day_x@opus", w(Some(70.0), None, None))]), "fable", 0.0), "-");
}

/// A refused credential is put right by a new token in a slot of the pool, and by Claude Code's own sign-in for the
/// login it has: `kfk auth` has no slot for that one.
#[test]
fn what_puts_a_refused_credential_right_goes_by_whose_it_is() {
    assert_eq!(refused(2, "Failed to authenticate. API Error: 401"), "REJECTED (mint again: kfk auth 2)");
    // the login Claude Code has is not kfk's to mend: what Claude Code said of it names what to do
    assert_eq!(refused(LOGIN, "Not logged in · Please run /login"), "REJECTED (Not logged in · Please run /login)");
    assert_eq!(refused(LOGIN, "Invalid API key · Fix external API key"), "REJECTED (Invalid API key · Fix external API key)");
    assert_eq!(refused(LOGIN, ""), "REJECTED (sign in: run claude, then /login)");
    // no new sign-in is asked for where the account may not sign in this way at all
    for slot in [2, LOGIN] {
        assert_eq!(refused(slot, &format!("{NOT_ALLOWED}: no access")), "REJECTED (its plan or organization does not allow this sign-in: no access)");
    }
}

#[test]
fn what_an_account_said_is_kept_as_a_word() {
    let p: Probes = [("fable".to_string(), Probed { at: 1796990400.5, state: Said::Full, util: Some(100.0) }), ("opus".to_string(), Probed { at: 2.0, state: Said::Ok, util: None })].into_iter().collect();
    let json = serde_json::to_string(&p).unwrap();
    // (how full it was is kept beside an answer; one without it, as a kfk from before wrote it, reads as not known)
    assert_eq!(json, r#"{"fable":{"at":1796990400.5,"state":"full","util":100.0},"opus":{"at":2.0,"state":"ok"}}"#);
    assert_eq!(probes(&json), p);
    assert_eq!([Said::Ok, Said::Full, Said::Auth, Said::Failed].map(Said::as_str), ["ok", "full", "auth", "failed"]);
    assert_eq!([Said::Ok, Said::Full, Said::Auth, Said::Failed].map(Said::answered), [true, true, false, false]);
    for said in [Said::Ok, Said::Full, Said::Auth, Said::Failed] {
        assert_eq!(probes(&format!(r#"{{"x":{{"at":1,"state":"{}"}}}}"#, said.as_str()))["x"].state, said);
    }
    // a word that a later kfk wrote says nothing to this one; what is no map at all is no answer on record
    assert_eq!(probes(r#"{"fable":{"at":1,"state":"something new"}}"#)["fable"], Probed { at: 1.0, state: Said::Failed, util: None });
    assert!(probes("").is_empty() && probes("not json").is_empty() && probes("{}").is_empty());
}

/// an account for a node on fable: its fullest window, what it last said and when, and the other nodes on it
fn cand(slot: i64, util: Option<f64>, reset: Option<f64>, said: Option<(Said, f64)>, others: usize) -> NodeCand {
    let wins = util.map(|u| wins(&[("seven_day", w(Some(u), reset, None))])).unwrap_or_default();
    NodeCand { slot, wins, probed: said.map(|(state, at)| Probed { at, state, util: None }), others }
}
/// one that answered just now
fn known(slot: i64, util: f64, others: usize) -> NodeCand {
    cand(slot, Some(util), None, Some((Said::Ok, 1500.0)), others)
}
/// one that was not asked, or did not answer; what is known of it from before
fn unread(slot: i64, util: Option<f64>, others: usize) -> NodeCand {
    cand(slot, util, None, None, others)
}
fn sign_in(slot: i64) -> NodeCand {
    cand(slot, Some(10.0), None, Some((Said::Auth, 1500.0)), 0)
}
/// a node on fable, with the limit for nodes at 95; answers from 1000 on are fresh, and it is 2000 now
fn need(cur: Option<i64>, pinned: bool) -> Need<'static> {
    Need { model: "fable", cur, pinned, lim: 95.0, known_since: 1000.0, now: 2000.0, away: false, worst: None }
}
fn tier(c: &NodeCand) -> Tier {
    standing(c, &need(None, false)).tier
}
/// the accounts in the order they are taken for a seat that is on none
fn ranking(cands: &[NodeCand]) -> Vec<i64> {
    let (mut left, mut order) = (cands.to_vec(), vec![]);
    while let Some(c) = pick_node(&left, &need(None, false)) {
        assert!(!c.kept && c.was.is_none());
        order.push(c.slot);
        left.retain(|x| x.slot != c.slot);
    }
    order
}
/// (the slot, whether the seat stays where it was)
fn chosen(cands: &[NodeCand], need: &Need) -> Option<(i64, bool)> {
    pick_node(cands, need).map(|c| (c.slot, c.kept))
}

#[test]
fn an_account_is_known_by_an_answer_that_is_not_too_old() {
    // (R2) served or refused for a limit, at or after the moment that counts
    for said in [Said::Ok, Said::Full] {
        assert_eq!(tier(&cand(0, Some(10.0), None, Some((said, 1000.0)), 0)), Tier::Own);
        assert_eq!(tier(&cand(0, Some(10.0), None, Some((said, 999.9)), 0)), Tier::Unread);
    }
    // a token that was refused then needs a sign-in; one that was refused long ago may have been signed in since
    assert_eq!(tier(&cand(0, Some(10.0), None, Some((Said::Auth, 1000.0)), 0)), Tier::SignIn);
    assert_eq!(tier(&cand(0, Some(10.0), None, Some((Said::Auth, 999.9)), 0)), Tier::Unread);
    // no answer, and never asked
    assert_eq!(tier(&cand(0, Some(10.0), None, Some((Said::Failed, 1999.0)), 0)), Tier::Unread);
    assert_eq!(tier(&unread(0, Some(10.0), 0)), Tier::Unread);
    assert_eq!([Tier::Own, Tier::Shared, Tier::Tight, Tier::Unread, Tier::Full, Tier::SignIn].map(Tier::n), [1, 2, 3, 4, 5, 6]);
    assert_eq!([Tier::Own, Tier::Shared, Tier::Tight, Tier::Unread, Tier::Full, Tier::SignIn].map(Tier::known), [true, true, true, false, true, false]);
    assert_eq!([Tier::Own, Tier::Shared, Tier::Tight, Tier::Unread, Tier::Full, Tier::SignIn].map(Tier::has_room), [true, true, true, false, false, false]);
}

#[test]
fn how_much_is_free_is_told_from_the_windows_that_bind_the_model() {
    // (R3) what a request on fable reported: the general window at 29%, fable's own at 32%
    let at = Some(Probed { at: 1500.0, state: Said::Ok, util: None });
    let both = NodeCand { slot: 0, wins: wins(&[("seven_day", w(Some(29.0), Some(3000.0), Some("allowed"))), ("seven_day_overage_included@fable", w(Some(32.0), Some(4000.0), Some("allowed")))]), probed: at, others: 0 };
    assert_eq!(standing(&both, &need(None, false)), Standing { tier: Tier::Own, free: Some(68.0), reset: Some(4000.0) });
    // fable's window does not bind a node on opus
    assert_eq!(standing(&both, &Need { model: "opus", ..need(None, false) }), Standing { tier: Tier::Own, free: Some(71.0), reset: Some(3000.0) });
    // a window that refused a request counts as full, whatever it says of itself
    let refused = NodeCand { wins: wins(&[("seven_day", w(Some(62.0), Some(3000.0), Some("allowed"))), ("seven_day_overage_included@fable", w(Some(2.0), Some(4000.0), Some("rejected")))]), ..both.clone() };
    assert_eq!(standing(&refused, &need(None, false)), Standing { tier: Tier::Full, free: Some(0.0), reset: Some(4000.0) });
    assert_eq!(standing(&refused, &Need { model: "opus", ..need(None, false) }).tier, Tier::Own);
    // a window whose reset has passed does not count; an account that answered and has no window is empty
    let over = NodeCand { wins: wins(&[("seven_day", w(Some(100.0), Some(1999.0), Some("rejected")))]), ..both.clone() };
    assert_eq!(standing(&over, &need(None, false)), Standing { tier: Tier::Own, free: Some(100.0), reset: None });
    assert_eq!(standing(&NodeCand { wins: Wins::new(), ..both.clone() }, &need(None, false)), Standing { tier: Tier::Own, free: Some(100.0), reset: None });
    // of an account that did not answer: what was known before, or nothing
    assert_eq!(standing(&unread(0, Some(40.0), 0), &need(None, false)), Standing { tier: Tier::Unread, free: Some(60.0), reset: None });
    assert_eq!(standing(&unread(0, None, 0), &need(None, false)), Standing { tier: Tier::Unread, free: None, reset: None });
}

#[test]
fn an_account_that_answered_is_own_shared_tight_or_full() {
    // (R4) the limit for nodes is 95: tight from 80
    assert_eq!([tier(&known(0, 0.0, 0)), tier(&known(0, 79.9, 0)), tier(&known(0, 79.9, 1)), tier(&known(0, 0.0, 3))], [Tier::Own, Tier::Own, Tier::Shared, Tier::Shared]);
    assert_eq!([tier(&known(0, 80.0, 0)), tier(&known(0, 94.9, 0)), tier(&known(0, 80.0, 2))], [Tier::Tight; 3]);
    assert_eq!([tier(&known(0, 95.0, 0)), tier(&known(0, 100.0, 4))], [Tier::Full; 2]);
    // a limit of 15 or less: tight from 1
    let low = |u: f64| standing(&known(0, u, 0), &Need { lim: 10.0, ..need(None, false) }).tier;
    assert_eq!([low(0.9), low(1.0), low(9.9), low(10.0)], [Tier::Own, Tier::Tight, Tier::Tight, Tier::Full]);
}

#[test]
fn the_best_account_of_the_best_tier_is_taken() {
    // (R4) the tiers, best first: own, shared, tight, unread, full, needs a sign-in
    let one_of_each = [sign_in(0), known(1, 99.0, 0), unread(2, None, 0), known(3, 85.0, 0), known(4, 5.0, 1), known(5, 70.0, 0)];
    assert_eq!(ranking(&one_of_each), [5, 4, 3, 2, 1, 0]);
    // (R5) with room: fewer other nodes, then more free, then the sooner reset (one that is not known is last),
    // then the lower slot
    let reset = |slot, util, at: Option<f64>| cand(slot, Some(util), at, Some((Said::Ok, 1500.0)), 0);
    assert_eq!(ranking(&[known(0, 30.0, 0), known(1, 10.0, 0), known(2, 20.0, 0)]), [1, 2, 0]);
    assert_eq!(ranking(&[reset(0, 20.0, None), reset(1, 20.0, Some(9000.0)), reset(2, 20.0, Some(5000.0)), reset(3, 20.0, Some(5000.0))]), [2, 3, 1, 0]);
    assert_eq!(ranking(&[known(0, 5.0, 3), known(1, 60.0, 1), known(2, 40.0, 2), known(3, 30.0, 2)]), [1, 3, 2, 0]);
    assert_eq!(ranking(&[known(0, 81.0, 1), known(1, 94.0, 0), known(2, 90.0, 0), known(3, 90.0, 0)]), [2, 3, 1, 0]);
    // not answered: what is known from before, an account that nothing is known of counting 30 and each node on
    // it 5; then the lower slot
    assert_eq!(ranking(&[unread(0, Some(31.0), 0), unread(1, None, 0), unread(2, Some(29.0), 0), unread(3, None, 0)]), [2, 1, 3, 0]);
    assert_eq!(ranking(&[unread(0, None, 1), unread(1, Some(34.0), 0), unread(2, Some(20.0), 3), unread(3, Some(99.0), 0)]), [1, 0, 2, 3]);
    // full: the first to reset (one that is not known is last), then the lower slot
    let full = |slot, at: Option<f64>| cand(slot, Some(100.0), at, Some((Said::Full, 1500.0)), 0);
    assert_eq!(ranking(&[full(0, None), full(1, Some(9000.0)), full(2, Some(5000.0)), full(3, Some(5000.0))]), [2, 3, 1, 0]);
    // needs a sign-in: the lower slot
    assert_eq!(ranking(&[sign_in(4), sign_in(2), sign_in(3)]), [2, 3, 4]);
    // what the choice says of the account it took
    let c = pick_node(&[reset(0, 20.0, Some(9000.0)), unread(1, None, 0)], &need(None, false)).unwrap();
    assert_eq!(c, Choice { slot: 0, tier: Tier::Own, free: Some(80.0), reset: Some(9000.0), kept: false, was: None, known: true });
}

#[test]
fn a_pinned_seat_stays_while_its_account_is_not_full() {
    // (R6a) on an account that is tight, or that did not answer, with a better one beside it
    for cur in [known(0, 90.0, 2), known(0, 50.0, 3), unread(0, None, 0), unread(0, Some(99.0), 0)] {
        let pool = [cur, known(1, 1.0, 0)];
        assert_eq!(chosen(&pool, &need(Some(0), true)), Some((0, true)));
        assert_eq!(chosen(&pool, &need(Some(0), false)), Some((1, false))); // not pinned, it would go
    }
    // full, or in need of a sign-in: it has to leave
    for cur in [known(0, 95.0, 0), cand(0, Some(100.0), Some(9000.0), Some((Said::Full, 1500.0)), 0), sign_in(0)] {
        let c = pick_node(&[cur.clone(), known(1, 90.0, 0)], &need(Some(0), true)).unwrap();
        assert_eq!((c.slot, c.kept, c.tier, c.was.map(|w| w.tier)), (1, false, Tier::Tight, Some(tier(&cur))));
    }
    // Where every account is full, it goes to the first to reset, as a seat that is not pinned does; one that
    // resets as soon is as good, and it stays.
    let full = |slot, at: Option<f64>| cand(slot, Some(100.0), at, Some((Said::Full, 1500.0)), 0);
    for pinned in [true, false] {
        assert_eq!(chosen(&[known(0, 100.0, 0), full(1, Some(5000.0))], &need(Some(0), pinned)), Some((1, false)));
        assert_eq!(chosen(&[full(0, Some(9000.0)), full(1, Some(5000.0))], &need(Some(0), pinned)), Some((1, false)));
        assert_eq!(chosen(&[full(0, Some(5000.0)), full(1, Some(9000.0))], &need(Some(0), pinned)), Some((0, true)));
        assert_eq!(chosen(&[full(1, Some(5000.0)), full(3, Some(5000.0))], &need(Some(3), pinned)), Some((3, true)));
        assert_eq!(chosen(&[full(1, None), full(3, None)], &need(Some(3), pinned)), Some((3, true)));
    }
}

#[test]
fn a_seat_stays_unless_another_account_is_much_better() {
    // (R6b) in the best tier there is: kept while the best has less than 10 points more free
    assert_eq!(chosen(&[known(0, 40.0, 0), known(1, 31.0, 0)], &need(Some(0), false)), Some((0, true)));
    assert_eq!(chosen(&[known(0, 40.0, 0), known(1, 30.0, 0)], &need(Some(0), false)), Some((1, false)));
    assert_eq!(chosen(&[known(0, 40.0, 0), known(1, 30.0, 0)], &need(Some(1), false)), Some((1, true)));
    // and not fewer other nodes on it
    assert_eq!(chosen(&[known(0, 40.0, 2), known(1, 40.0, 1)], &need(Some(0), false)), Some((1, false)));
    assert_eq!(chosen(&[known(0, 40.0, 1), known(1, 38.0, 1)], &need(Some(0), false)), Some((0, true)));
    assert_eq!(chosen(&[known(0, 90.0, 1), known(1, 85.0, 0)], &need(Some(0), false)), Some((1, false)));
    assert_eq!(chosen(&[known(0, 90.0, 0), known(1, 85.0, 0)], &need(Some(0), false)), Some((0, true)));
    // an account of a better tier takes it: one of its own before a shared one, one with room before a tight
    // one, a tight one before one that did not answer, any of them before a full one
    for (cur, better) in [(known(0, 5.0, 1), known(1, 70.0, 0)), (known(0, 80.0, 0), known(1, 79.0, 4)), (unread(0, Some(1.0), 0), known(1, 94.0, 0)), (known(0, 95.0, 0), unread(1, None, 2)), (sign_in(0), known(1, 100.0, 0))] {
        assert_eq!(chosen(&[cur, better], &need(Some(0), false)), Some((1, false)));
    }
    // among accounts that did not answer it is always kept
    assert_eq!(chosen(&[unread(0, Some(60.0), 2), unread(1, Some(1.0), 0), known(2, 99.0, 0)], &need(Some(0), false)), Some((0, true)));
    // among full ones, while no other resets sooner: so the seat is on the first to reset, wherever it was
    let full = |slot, at: f64| cand(slot, Some(100.0), Some(at), Some((Said::Full, 1500.0)), 0);
    let c = pick_node(&[full(0, 9000.0), full(1, 5000.0), sign_in(2)], &need(Some(0), false)).unwrap();
    assert_eq!(c, Choice { slot: 1, tier: Tier::Full, free: Some(0.0), reset: Some(5000.0), kept: false, was: Some(Standing { tier: Tier::Full, free: Some(0.0), reset: Some(9000.0) }), known: true });
    let c = pick_node(&[full(0, 9000.0), full(1, 5000.0), sign_in(2)], &need(Some(1), false)).unwrap();
    assert_eq!((c.slot, c.kept, c.was.map(|w| w.reset)), (1, true, Some(Some(5000.0))));
    assert_eq!(chosen(&[full(0, 9000.0), full(1, 5000.0), sign_in(2)], &need(None, false)), Some((1, false)));
    // and one that needs a sign-in leaves for any that answered
    assert_eq!(chosen(&[sign_in(3), sign_in(1), known(2, 10.0, 0)], &need(Some(3), false)), Some((2, false)));
    assert_eq!(chosen(&[sign_in(3), full(1, 9000.0)], &need(Some(3), false)), Some((1, false)));
}

#[test]
fn when_no_account_has_answered_nothing_is_moved() {
    // (R7) the seat stays where it is, pinned or not, whatever was known before
    let pool = [unread(0, Some(90.0), 3), unread(1, Some(1.0), 0), unread(2, None, 0)];
    for pinned in [true, false] {
        let c = pick_node(&pool, &need(Some(0), pinned)).unwrap();
        assert_eq!((c.slot, c.kept, c.tier, c.known), (0, true, Tier::Unread, false));
    }
    // also on an account whose token was refused, while none of the others says anything
    let c = pick_node(&[sign_in(0), unread(1, None, 0)], &need(Some(0), false)).unwrap();
    assert_eq!((c.slot, c.kept, c.tier, c.known), (0, true, Tier::SignIn, false));
    // once one of them answers, it leaves that account
    assert_eq!(chosen(&[sign_in(0), unread(1, None, 0), known(2, 100.0, 0)], &need(Some(0), false)), Some((1, false)));
    // (R1) a seat without a slot among them (none yet, or one that is off or lost its token) is given one, as
    // before: the least used as far as that is known
    for cur in [None, Some(7)] {
        let c = pick_node(&pool, &need(cur, false)).unwrap();
        assert_eq!(c, Choice { slot: 1, tier: Tier::Unread, free: Some(99.0), reset: None, kept: false, was: None, known: false });
    }
    assert_eq!(chosen(&[unread(4, None, 0), unread(2, None, 0)], &need(None, true)), Some((2, false)));
}

#[test]
fn a_choice_away_leaves_the_slot_the_seat_is_on() {
    // (R8) the slot it is on is no candidate, however good it is
    let away = |cur, worst| Need { away: true, worst, ..need(cur, false) };
    let pool = [known(0, 1.0, 0), known(1, 50.0, 1), known(2, 85.0, 0), unread(3, None, 0), known(4, 99.0, 0)];
    let c = pick_node(&pool, &away(Some(0), None)).unwrap();
    assert_eq!((c.slot, c.kept, c.tier, c.was), (1, false, Tier::Shared, Some(Standing { tier: Tier::Own, free: Some(99.0), reset: None })));
    assert_eq!(chosen(&pool, &Need { pinned: true, ..away(Some(0), None) }), Some((1, false)));
    // with a tier that it must at least be: a node is rotated only to an account with room that is not tight
    assert_eq!(chosen(&pool, &away(Some(4), Some(Tier::Shared))), Some((0, false)));
    assert_eq!(chosen(&pool[1..], &away(Some(4), Some(Tier::Shared))), Some((1, false)));
    assert_eq!(chosen(&pool[2..], &away(Some(4), Some(Tier::Shared))), None);
    assert_eq!(chosen(&pool[2..], &away(Some(4), Some(Tier::Tight))), Some((2, false)));
    assert_eq!(chosen(&pool[3..], &away(Some(4), Some(Tier::Unread))), Some((3, false)));
    assert_eq!(chosen(&pool[4..], &away(Some(4), None)), None);
    // nothing has answered: the first that did not, as before; unless that is not good enough
    let nothing = [unread(0, Some(5.0), 0), unread(1, Some(50.0), 0), unread(2, Some(40.0), 0)];
    assert_eq!(chosen(&nothing, &away(Some(0), None)), Some((2, false)));
    assert_eq!(chosen(&nothing, &away(Some(0), Some(Tier::Shared))), None);
    // away from a slot that is not among them, any of them will do
    assert_eq!(chosen(&pool, &away(Some(9), None)), Some((0, false)));
    // the tier it must at least be holds for the slot it is on as well, when that one may be kept
    let tight = [known(0, 85.0, 0), known(1, 90.0, 0)];
    assert_eq!(chosen(&tight, &Need { worst: Some(Tier::Tight), ..need(Some(1), false) }), Some((1, true)));
    assert_eq!(chosen(&tight, &Need { worst: Some(Tier::Shared), ..need(Some(1), false) }), None);
    // no account at all: no choice; what that means is the caller's to say
    assert_eq!(pick_node(&[], &need(None, false)), None);
    assert_eq!(pick_node(&[], &away(Some(0), None)), None);
}
