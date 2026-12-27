use kfk_report::*;
use kfk_store::{Store, Task};
use kfk_stream::Parsed;

fn task(s: &Store, title: &str, parent: Option<i64>, class: &str) -> i64 {
    s.add_task(&Task { title: title.into(), parent, spec: "s".into(), dod: "d".into(), chk: "true".into(), class: class.into(), owner: "o1".into(), ..Default::default() }).unwrap()
}

/// an attempt as the store keeps it, whoever ran it: the report reads attempts, it does not make them
fn run(s: &Store, tid: i64, attempt: i64, model: &str, status: &str, out: i64) {
    s.c.execute_batch(&format!("insert into runs(task,attempt,slot,model,effort,status,started) values({tid},{attempt},(select min(slot) from accounts),'{model}','medium','running',{})", kfk_util::now())).unwrap();
    let run = s.c.last_insert_rowid();
    s.run_usage(run, &Parsed { input: 100, out, cost: 0.5, ..Default::default() }).unwrap();
    s.run_end(run, status, None, "").unwrap();
}

#[test]
fn an_empty_period_has_no_rates() {
    let s = Store::temp();
    let r = summarise(&s, 0.0, 10.0).unwrap();
    assert_eq!((r.runs, r.passed, r.total(), r.per_pass(), r.per_pass_agents(), r.coordination()), (0, 0, 0, None, None, 0));
    assert!(r.rungs.is_empty() && r.spend.is_empty() && r.milestones.is_empty() && r.contexts.is_empty());
    assert_eq!((r.compacted_runs, r.run_compactions), (0, 0));
    assert_eq!(Rung::default().pass_rate(), 0);
}

#[test]
fn how_many_agents_were_at_work_at_once_is_counted_from_the_attempts() {
    assert_eq!(at_once(&[], 0.0, 100.0), (0.0, 0));
    // three attempts of ten seconds within twenty: one that begins as another ends takes its place, and is not a third
    assert_eq!(at_once(&[(0.0, 10.0), (5.0, 15.0), (10.0, 20.0)], 0.0, 20.0), (1.5, 2));
    // of an attempt only the part within the period counts, and one that lies outside it does not at all
    assert_eq!(at_once(&[(-50.0, 5.0), (95.0, 500.0), (200.0, 300.0), (-9.0, -1.0)], 0.0, 100.0), (0.1, 1));
    // In the report: by when each attempt began and ended. The time one waited for something outside (its check
    // said "not yet") is not an agent's.
    let s = Store::temp();
    let t = task(&s, "a", None, "impl");
    run(&s, t, 1, "opus", "pass", 1);
    run(&s, t, 2, "opus", "pass", 1);
    s.c.execute_batch("update runs set started=100, ended=400; update runs set pending_since=250 where attempt=2").unwrap();
    let r = summarise(&s, 0.0, 600.0).unwrap();
    assert_eq!((r.at_once, r.at_most), (0.75, 2));
}

#[test]
fn runs_nodes_and_milestones_add_up() {
    let s = Store::temp();
    let st = s.add_task(&Task { title: "milestone".into(), kind: "milestone".into(), class: "impl".into(), owner: "o1".into(), ..Default::default() }).unwrap();
    let (a, b) = (task(&s, "a", Some(st), "mech"), task(&s, "b", Some(st), "impl"));
    run(&s, a, 1, "haiku", "pass", 10);
    run(&s, b, 1, "sonnet", "fail", 20);
    run(&s, b, 2, "sonnet", "limit", 0);
    run(&s, b, 2, "sonnet", "pass", 30);
    let part = task(&s, "a part of b", Some(b), "hard"); // what a sub task costs counts for its milestone too
    run(&s, part, 1, "opus", "fail", 40);
    run(&s, 9999, 1, "opus", "error", 0); // a run whose task is gone still counts
    s.c.execute("update tasks set status='done' where id=?1", [a]).unwrap();
    let hour = (kfk_util::now() / 3600.0) as i64;
    s.session_open("sid", "cos", "cos", 1, "fable", "high").unwrap();
    s.session_progress("sid", "/p", 1, "", &[(hour, [1000, 0, 0, 0], 3)]).unwrap();
    let now = kfk_util::now();
    let r = summarise(&s, now - 3600.0, now).unwrap();
    assert_eq!((r.runs, r.passed, r.first_try), (6, 2, 1));
    let w = |out: i64| kfk_util::weighted(100, 0, 0, out);
    assert_eq!(r.agents, w(10) + w(20) + w(0) + w(30) + w(40) + w(0));
    assert_eq!((r.nodes, r.total()), (1000, r.agents + 1000));
    assert_eq!(r.per_pass(), Some(r.total() / 2));
    assert_eq!(r.per_pass_agents(), Some(r.agents / 2));
    assert_eq!(r.coordination(), 100 * 1000 / r.total());
    assert!((r.cost - 3.0).abs() < 1e-9);
    // of that, what the attempts on an API key cost, by the kind each began on
    assert_eq!((r.on_key, r.cost_key), (0, 0.0));
    s.c.execute("update runs set kind=case id when 1 then 'key' when 2 then 'key' when 3 then 'sub' end", []).unwrap();
    let keyed = summarise(&s, now - 3600.0, now).unwrap();
    assert_eq!((keyed.on_key, (keyed.cost_key * 100.0).round(), (keyed.cost * 100.0).round()), (2, 100.0, 300.0));
    let rung = r.rungs.iter().find(|x| x.class == "impl").unwrap();
    assert_eq!((rung.model.as_str(), rung.runs, rung.pass, rung.fail, rung.limit, rung.pass_rate()), ("sonnet/medium", 3, 1, 1, 1, 50));
    assert_eq!(r.rungs.len(), 4);
    assert_eq!(r.spend[0].seat, "cos");
    assert_eq!(r.milestones, vec![MilestoneLine { label: "M-1".into(), status: "todo".into(), owner: "o1".into(), done: 1, children: 2, weighted: w(10) + w(20) + w(0) + w(30) + w(40), title: "milestone".into() }]);
    // a later period sees nothing
    let later = summarise(&s, now + 7200.0, now + 7300.0).unwrap();
    assert_eq!((later.runs, later.nodes, later.milestones.len()), (0, 0, 0));
    // no task of these says that it reviews another: nothing is counted as a review
    assert_eq!(r.reviews, Reviews::default());
}

#[test]
fn the_reviews_of_a_period_are_summed_up_with_the_rounds_their_pieces_of_work_have_had() {
    let s = Store::temp();
    let (quiet, busy) = (task(&s, "reviewed once", None, "impl"), task(&s, "reviewed over and over", None, "impl"));
    let review = |title: &str, piece: i64| s.add_task(&Task { title: title.into(), reviews: Some(piece), class: "hard".into(), ..Default::default() }).unwrap();
    // an attempt of a review that ended with the word of its check: 0, it approves; 69, it asks for changes
    let verdict = |id: i64, rc: i64| {
        run(&s, id, 1, "opus", if rc == 0 { "pass" } else { "fail" }, 30);
        s.c.execute("update runs set check_rc=?1 where id=(select max(id) from runs)", [rc]).unwrap();
    };
    run(&s, quiet, 1, "sonnet", "pass", 10);
    verdict(review("review of the quiet one", quiet), 0);
    // The other is reviewed by two tasks. The first asks for changes twice (it was opened again after the mend),
    // the second asks once more and then approves: four rounds, changes asked in three. An attempt of a review
    // that ended without the word of its check is in what the reviews took, and is no round.
    let (first, second) = (review("review 1", busy), review("review 2", busy));
    for (id, rc) in [(first, 69), (first, 69), (second, 69), (second, 0)] {
        verdict(id, rc);
    }
    run(&s, second, 1, "opus", "limit", 0);
    let now = kfk_util::now();
    let r = summarise(&s, now - 3600.0, now).unwrap();
    let w = |out: i64| kfk_util::weighted(100, 0, 0, out);
    let piece = |id: i64| s.task(id).unwrap().label;
    assert_eq!(r.reviews, Reviews { runs: 6, weighted: 5 * w(30) + w(0), pieces: 2, most: Some((piece(busy), 4)), sent_back: vec![piece(busy)] });
    assert_eq!((r.runs, r.agents), (7, w(10) + 5 * w(30) + w(0)));
    // A period in which only the quiet one was reviewed says nothing of the other. A piece whose review has given
    // no verdict yet was reviewed in the period, and has no round to name.
    s.c.execute("update runs set started=started-7200 where task in (select id from tasks where reviews=?1)", [busy]).unwrap();
    run(&s, review("still at it", task(&s, "new", None, "impl")), 1, "opus", "limit", 0);
    let r = summarise(&s, now - 3600.0, kfk_util::now()).unwrap();
    assert_eq!(r.reviews, Reviews { runs: 2, weighted: w(30) + w(0), pieces: 2, most: Some((piece(quiet), 1)), sent_back: vec![] });
}

#[test]
fn the_sessions_of_each_node_are_summed_up_with_what_a_new_one_reads_before_its_first_step() {
    let s = Store::temp();
    let now = kfk_util::now();
    for seat in ["o10", "cos", "o2"] {
        s.put_seat(seat, if seat == "cos" { "cos" } else { "orch" }, "opus", "high").unwrap();
    }
    // a session of a seat: what it started with, how large it was at its first step, and how it was compacted
    let session = |seat: &str, sid: &str, start: i64, at_first_step: Option<i64>, forced: i64, idle: i64| {
        s.session_open(sid, seat, "orch", 1, "opus", "high").unwrap();
        s.seat_started(seat, sid, 1).unwrap();
        s.seat_ctx(seat, start, 1_000_000, 0).unwrap();
        if let Some(ctx) = at_first_step {
            s.seat_ctx(seat, ctx, 0, 0).unwrap();
            s.seat_acted(seat).unwrap();
        }
        for (idle, times) in [(false, forced), (true, idle)] {
            for _ in 0..times {
                s.seat_compacted(seat, idle).unwrap();
            }
        }
    };
    session("cos", "c1", 52_000, Some(90_000), 0, 2);
    session("cos", "c2", 50_000, Some(70_000), 1, 0);
    session("cos", "c3", 54_000, None, 0, 1); // (it has taken no step yet)
    session("o2", "a1", 48_000, Some(40_000), 0, 0); // (compacted before its first step: smaller by then)
    session("o10", "b1", 0, Some(60_000), 0, 0); // (its status line named no size as it started)
    // one that had ended before the period is not in it; one that ended in it is
    s.session_open("old", "o2", "orch", 1, "opus", "high").unwrap();
    s.session_end("old").unwrap();
    s.c.execute("update sessions set ended=?1 where sid='old'", [now - 7200.0]).unwrap();
    s.session_end("c1").unwrap();
    let r = summarise(&s, now - 3600.0, now + 5.0).unwrap();
    let line = |seat: &str, sessions, forced, idle, start, pickup| NodeContext { seat: seat.into(), sessions, forced, idle, start, pickup };
    // cos first, then the orchestrators by number; the medians are of the sessions that say it
    assert_eq!(r.contexts, [line("cos", 3, 1, 3, Some(52_000), Some(38_000)), line("o2", 1, 0, 0, Some(48_000), None), line("o10", 1, 0, 0, Some(60_000), Some(0))]);
    assert_eq!(summarise(&s, now - 3.0 * 3600.0, now).unwrap().contexts[1].sessions, 2);
    // the agents: how many attempts were compacted, and how often
    let a = task(&s, "a", None, "impl");
    for (attempt, compactions) in [(1, 0), (2, 3), (3, 1)] {
        run(&s, a, attempt, "sonnet", "fail", 10);
        s.run_usage(s.c.last_insert_rowid(), &Parsed { compactions, ..Default::default() }).unwrap();
    }
    let r = summarise(&s, now - 3600.0, now + 5.0).unwrap();
    assert_eq!((r.runs, r.compacted_runs, r.run_compactions), (3, 2, 4));
}

/// An attempt whose check said not yet until its time was up, or that something is not there, is counted neither as a
/// pass nor as a failure; and the time it waited is not its agent's.
#[test]
fn an_attempt_set_aside_is_counted_apart() {
    let s = Store::temp();
    let a = task(&s, "a", None, "impl");
    for status in ["fail", "fail", "fail", "lost"] {
        run(&s, a, 1, "sonnet", status, 10);
    }
    s.c.execute("update runs set check_rc=75, started=100, pending_since=160, ended=4000 where id=1", []).unwrap();
    s.c.execute("update runs set check_rc=1, started=100, ended=130 where id=2", []).unwrap();
    s.c.execute("update runs set check_rc=69, started=100, ended=110 where id=3", []).unwrap();
    s.c.execute("update runs set check_rc=75, started=100, ended=105 where id=4", []).unwrap(); // (taken away while it waited)
    let r = summarise(&s, 0.0, 10.0).unwrap();
    let g = &r.rungs[0];
    assert_eq!((g.runs, g.pass, g.fail, g.set_aside, g.secs), (4, 0, 1, 2, 60 + 30 + 10 + 5));
}
