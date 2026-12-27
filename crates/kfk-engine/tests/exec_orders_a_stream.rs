mod common;
use common::*;

#[test]
fn exec_orders_a_stream() {
    let s = Store::temp();
    let stream = task(&s, "stream", "x", "true", "");
    let kid = |title: &str, deps: &str| {
        s.add_task(&Task { title: title.into(), parent: Some(stream.id), spec: "s".into(), dod: "d".into(), chk: "true".into(), class: "impl".into(), deps: deps.into(), ..Default::default() }).unwrap()
    };
    let outside = task(&s, "a done task outside the stream", "x", "true", "");
    s.claim(outside.id, me()).unwrap();
    s.finish(outside.id, me(), "done", "").unwrap();
    let a = kid("a", "");
    let b = kid("b", &a.to_string());
    let c = kid("c", &outside.id.to_string());
    let d = kid("d fails", "");
    let e = kid("e waits on d for ever", &d.to_string());
    let f = kid("f waits on a task that does not exist", "9999");
    let mut order = vec![];
    let mut peak = 0usize;
    let other = Store::open(&s.kh).unwrap();
    exec_stream(&s, stream.id, 2, &mut |_| {}, &mut |id| {
        order.push(id);
        peak = peak.max(other.tasks(&kfk_store::TaskFilter { status: Some("running".into()), limit: 50, ..Default::default() }).unwrap().len());
        stand_in(&s.kh, id, if id == d { "failed" } else { "slow:done" }) // the runner, and its verdict
    })
    .unwrap();
    let st = |id: i64| s.task(id).unwrap().status;
    assert_eq!([st(a), st(b), st(c), st(d), st(e), st(f)], ["done", "done", "done", "failed", "todo", "todo"]);
    assert!(order.iter().position(|x| *x == a) < order.iter().position(|x| *x == b), "{order:?}");
    assert_eq!(order.len(), 4);
    assert_eq!(peak, 1, "with two at a time, one other is at work whenever one is started, and never two");
    assert_eq!(s.events(Some(stream.id), &["exec-settled"], 5).unwrap().len(), 1);
    // nothing open: settles at once; a failing start is an error
    exec_stream(&s, stream.id, 2, &mut |_| {}, &mut |_| unreachable!()).unwrap();
    // A task that cannot run yet (it has no check) is passed over, and does not end the loop with a refusal: what
    // can run beside it is run. Once it is whole, a loop runs it.
    let stub = s.add_task(&Task { title: "to be filled in".into(), parent: Some(stream.id), spec: "s".into(), dod: "d".into(), class: "impl".into(), ..Default::default() }).unwrap();
    let whole = kid("whole", "");
    let mut ran = vec![];
    exec_stream(&s, stream.id, 2, &mut |_| {}, &mut |id| {
        ran.push(id);
        stand_in(&s.kh, id, "done")
    })
    .unwrap();
    assert_eq!((ran, st(stub), st(whole)), (vec![whole], "todo".to_string(), "done".to_string()));
    s.c.execute("update tasks set chk='true' where id=?1", [stub]).unwrap();
    exec_stream(&s, stream.id, 2, &mut |_| {}, &mut |id| stand_in(&s.kh, id, "done")).unwrap();
    assert_eq!(st(stub), "done");
    s.c.execute("update tasks set status='todo' where id=?1", [e]).unwrap();
    s.c.execute("update tasks set status='done' where id=?1", [d]).unwrap();
    assert!(exec_stream(&s, stream.id, 1, &mut |_| {}, &mut |_| Err(anyhow::anyhow!("no runner"))).is_err());
    assert_eq!((st(e), s.task(e).unwrap().runner), ("todo".to_string(), None)); // no runner, so nothing was taken
    // a child someone else took between the listing and the claim is left to them: the runner started for it finds
    // that the task is not its own, and leaves without a word
    let other_stream = task(&s, "stream 2", "x", "true", "");
    let mk = |title: &str| s.add_task(&Task { title: title.into(), parent: Some(other_stream.id), spec: "s".into(), dod: "d".into(), chk: "true".into(), class: "impl".into(), ..Default::default() }).unwrap();
    let (x, y) = (mk("x"), mk("y"));
    let mut started = vec![];
    exec_stream(&s, other_stream.id, 2, &mut |_| {}, &mut |id| {
        started.push(id);
        other.c.execute("update tasks set status='done', result='theirs' where id=?1", [y]).unwrap();
        stand_in(&s.kh, id, "failed")
    })
    .unwrap();
    assert_eq!(started, [x, y]);
    assert_eq!([(st(x), s.task(x).unwrap().result), (st(y), s.task(y).unwrap().result)], [("failed".to_string(), String::new()), ("done".to_string(), "theirs".to_string())]);
}

#[test]
fn a_runner_that_dies_without_a_verdict_is_started_again_and_then_given_up_on() {
    let s = Store::temp();
    let m = task(&s, "milestone", "x", "true", "");
    let mk = |title: &str| s.add_task(&Task { title: title.into(), parent: Some(m.id), spec: "s".into(), dod: "d".into(), chk: "true".into(), class: "impl".into(), ..Default::default() }).unwrap();
    let (once, always, quiet, loud) = (mk("its runner dies once"), mk("its runner dies every time"), mk("its runner leaves once without a word"), mk("its runner ends badly after its verdict"));
    let mut starts = std::collections::HashMap::new();
    exec_stream(&s, m.id, 4, &mut |_| {}, &mut |id| {
        let n = starts.entry(id).or_insert(0);
        *n += 1;
        let first = *n == 1;
        stand_in(&s.kh, id, if id == always || (id == once && first) { "" } else if id == quiet && first { "-" } else if id == loud { "done!" } else { "done" })
    })
    .unwrap();
    // the first: back in the queue at once, started again, done. The second: given up on, with the reason and the log
    let (a, b) = (s.task(once).unwrap(), s.task(always).unwrap());
    assert_eq!((a.status.as_str(), starts[&once], b.status.as_str(), starts[&always], b.runner), ("done", 2, "blocked", RUNNER_DEATHS, None));
    assert!(b.result.contains("its runner died 3 times without a verdict") && b.result.contains(&format!("/log/{}.log", b.slug())), "{}", b.result);
    assert_eq!((s.events(Some(once), &["requeued"], 9).unwrap().len(), s.events(Some(always), &["requeued"], 9).unwrap().len(), s.events(Some(always), &["blocked"], 9).unwrap().len()), (1, 3, 1));
    // What makes it a death is that the task is still the runner's when the runner is gone, not how the runner
    // ended: one that left quietly without a verdict is started again; one that gave its verdict and then ended
    // badly is not
    let (c, d) = (s.task(quiet).unwrap(), s.task(loud).unwrap());
    assert_eq!((c.status.as_str(), starts[&quiet], s.events(Some(quiet), &["requeued"], 9).unwrap().len()), ("done", 2, 1));
    assert_eq!((d.status.as_str(), starts[&loud], s.events(Some(loud), &["requeued"], 9).unwrap().len()), ("done", 1, 0));
}

/// A runner whose attempt only waits for its check to say yes or no holds none of exec's places: with one at a time
/// (max_agents), the next task starts meanwhile. A limit given for the ticket (`--jobs`) counts it all the same: its
/// check may turn red, and its runner go on to another attempt without asking.
#[test]
fn a_runner_that_only_waits_holds_no_place_in_exec() {
    for (jobs, meanwhile) in [(0, true), (1, false)] {
        a_runner_that_waits_under(jobs, meanwhile);
    }
}

fn a_runner_that_waits_under(jobs: usize, meanwhile: bool) {
    let s = Store::temp();
    s.set_cfg("max_agents", "1").unwrap();
    let m = task(&s, "milestone", "x", "true", "");
    let kid = |title: &str| s.add_task(&Task { title: title.into(), parent: Some(m.id), spec: "s".into(), dod: "d".into(), chk: "true".into(), class: "impl".into(), ..Default::default() }).unwrap();
    let (a, b) = (kid("waits for CI"), kid("meanwhile"));
    let go = format!("{}/go", s.kh);
    let db = |sql: &str| format!("sqlite3 -cmd '.timeout 60000' '{}/kfk.db' \"{sql}\" > /dev/null", s.kh);
    let waits = format!(
        "cat > /dev/null; {}; i=0; while [ ! -e {go} ] && [ $i -lt 100 ]; do sleep 0.1; i=$((i+1)); done; {}",
        db(&format!("insert into runs(task,attempt,slot,model,effort,status,started,pending_since) values({a},1,-1,'m','e','running',0,1)")),
        db(&format!("update runs set status='pass' where task={a}; update tasks set status='done', runner=null where id={a} and runner=$$"))
    );
    let other = Store::open(&s.kh).unwrap();
    let mut while_it_waited = None;
    exec_stream(&s, m.id, jobs, &mut |_| {}, &mut |id| {
        if id == a {
            return Ok(std::process::Command::new("sh").args(["-c", &waits]).stdin(std::process::Stdio::piped()).spawn()?);
        }
        while_it_waited = Some(other.task(a).unwrap().status == "running");
        fs::write(&go, "").unwrap();
        stand_in(&s.kh, id, "done")
    })
    .unwrap();
    assert_eq!((s.task(a).unwrap().status, s.task(b).unwrap().status, while_it_waited), ("done".to_string(), "done".to_string(), Some(meanwhile)), "jobs {jobs}");
}

/// Nor do runners hold one that wait for a place on an API key, as many of them as there are places: a subscription may
/// have room for a task behind theirs. More than that many are not started for nothing. (`--jobs` counts them all.)
#[test]
fn runners_that_wait_for_a_place_on_a_key_do_not_keep_the_next_task_back() {
    for (jobs, waiting, meanwhile) in [(0, 1, true), (0, 2, false), (1, 1, false)] {
        let s = Store::temp();
        s.set_cfg("max_agents", "1").unwrap();
        let m = task(&s, "milestone", "x", "true", "");
        let kid = |title: &str| s.add_task(&Task { title: title.into(), parent: Some(m.id), spec: "s".into(), dod: "d".into(), chk: "true".into(), class: "impl".into(), ..Default::default() }).unwrap();
        let wait: Vec<i64> = (0..waiting).map(|n| kid(&format!("waits {n}"))).collect();
        let last = kid("has room elsewhere");
        let go = format!("{}/go", s.kh);
        let mut seen = None;
        exec_stream(&s, m.id, jobs, &mut |_| {}, &mut |id| {
            if id != last {
                let db = |sql: &str| format!("sqlite3 -cmd '.timeout 60000' '{}/kfk.db' \"{sql}\" > /dev/null", s.kh);
                let says = db(&format!("update tasks set result='{0}', said='{0}' where id={id} and runner=$$", kfk_store::spoken(1)));
                let done = db(&format!("update tasks set status='done', said=null, runner=null where id={id} and runner=$$"));
                return Ok(std::process::Command::new("sh").args(["-c", &format!("cat > /dev/null; {says}; i=0; while [ ! -e {go} ] && [ $i -lt 40 ]; do sleep 0.1; i=$((i+1)); done; {done}")]).stdin(std::process::Stdio::piped()).spawn()?);
            }
            seen = Some(wait.iter().all(|w| s.task(*w).unwrap().status == "running"));
            fs::write(&go, "").unwrap();
            stand_in(&s.kh, id, "done")
        })
        .unwrap();
        assert_eq!(seen, Some(meanwhile), "jobs {jobs}, {waiting} waiting");
    }
}
