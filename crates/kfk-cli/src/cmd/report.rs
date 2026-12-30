//! delivery and token numbers over a period
use crate::ctx::Ctx;
use anyhow::Result;
use kfk_util::{ago, ktok, now, stamp, table};

pub fn report(c: &Ctx, days: f64) -> Result<i32> {
    let t = now();
    let (step, starts) = kfk_report::columns(days, t);
    let span = if step == kfk_report::Step::Week { format!("{} weeks with this one, from Monday", starts.len()) } else { format!("{days} days") };
    let r = kfk_report::summarise(&c.s, starts[0], t)?;
    let w = &r.whole;
    let per = |x: Option<i64>| x.map(ktok).unwrap_or_else(|| "-".into());
    println!("since {} ({span}). Weighted = input-token equivalents (cache write 1.25x, cache read 0.1x, output 5x).\n", stamp(r.since, "%F %H:%M"));
    println!("tasks passed: {} ({} of them at the first try) in {} agent runs | weighted tokens: agents {}, nodes (cos and orchestrators) {}, total {}", w.tasks, w.first, w.runs(), ktok(w.agents), ktok(w.nodes()), ktok(w.total()));
    println!("per passed task: {} all in ({} agents only) | coordination share {} | agent cost as the CLI reports it (API-equivalent) ${:.2}", per(w.per_pass()), per(w.per_pass_agents()), w.coordination().map_or("-".into(), |x| format!("{x:.0}%")), r.cost);
    if r.on_key > 0 {
        println!("on an API key: {} of the agent runs, ${:.2} by Claude Code's estimate at list price (a run at work is not in it yet, and what one that was cut short has used may be missing); what is billed for them stands in the Claude Console", r.on_key, r.cost_key);
    }
    println!("agents at work at once: {:.1} on average and {} at the most, of {} allowed (max_agents)", w.at_once, w.at_most, c.s.cfgi("max_agents"));
    if r.reviews.runs > 0 {
        let v = &r.reviews;
        println!("reviews (tasks added with --reviews): {} runs, {} ({} of what the agents spent), of {} piece(s) of work{}{}", v.runs, ktok(v.weighted), w.review_share().map_or("-".into(), |x| format!("{x:.0}%")), v.pieces,
                 v.most.as_ref().map(|(piece, n)| format!(" | most rounds: {piece} ({n})")).unwrap_or_default(),
                 if v.sent_back.is_empty() { String::new() } else { format!(" | changes asked {} times or more: {}", kfk_store::ROUNDS, v.sent_back.join(", ")) });
    }
    if !r.spend.is_empty() {
        let rows: Vec<Vec<String>> = r.spend.iter().map(|x| vec![x.seat.clone(), x.turns.to_string(), ktok(x.weighted()), ktok(x.in_tok + x.cw_tok), ktok(x.cr_tok), ktok(x.out_tok)]).collect();
        println!("\n{}", table(&["node", "turns", "weighted", "input+write", "cache read", "output"], &rows));
    }
    if !r.contexts.is_empty() {
        let k = |x: Option<i64>| x.map(ktok).unwrap_or_else(|| "-".into());
        let rows: Vec<Vec<String>> = r.contexts.iter().map(|x| vec![x.seat.clone(), x.sessions.to_string(), x.forced.to_string(), x.idle.to_string(), k(x.start), k(x.pickup)]).collect();
        println!("
{}", table(&["node", "sessions", "compacted in a turn", "between turns", "starts with", "reads before its first step"], &rows));
        println!("agent runs that were compacted: {} of {} ({} compactions)", r.compacted_runs, w.runs(), r.run_compactions);
    }
    if !r.rungs.is_empty() {
        let rows: Vec<Vec<String>> = r.rungs.iter().map(|a| vec![a.class.clone(), a.model.clone(), a.runs.to_string(), a.pass.to_string(), a.fail.to_string(), a.set_aside.to_string(), a.limit.to_string(), format!("{}%", a.pass_rate()), ktok(a.weighted / a.runs), format!("{}m{:02}s", a.secs / a.runs / 60, a.secs / a.runs % 60)]).collect();
        println!("\n{}", table(&["class", "model/effort", "runs", "pass", "fail", "set aside", "limit", "pass rate", "weighted/run", "avg time"], &rows));
    }
    if !r.milestones.is_empty() {
        let rows: Vec<Vec<String>> = r.milestones.iter().map(|s| vec![s.label.clone(), s.status.clone(), if s.owner.is_empty() { "-".into() } else { s.owner.clone() }, format!("{}/{}", s.done, s.children), ktok(s.weighted), s.title.chars().take(60).collect()]).collect();
        println!("\n{}", table(&["milestone", "status", "owner", "tasks", "weighted", "title"], &rows));
    }
    // where the open work stands now, whatever the period: by the rule a loop starts tasks with, and no model
    let st = kfk_engine::standing(&c.s, &kfk_util::alive_as)?;
    if !st.miles.is_empty() {
        let rows: Vec<Vec<String>> = st.by_stand().iter().map(|(stand, v)| vec![stand.words().to_string(), v.len().to_string(), format!("{} ({})", v[0].task.label, ago(Some(v[0].still), now())), super::status::by_owner(v.iter().map(|m| &m.task))]).collect();
        println!("\nwhere the open work stands now:\n{}", table(&["open milestones", "how many", "still the longest", "by owner"], &rows));
        println!("{}", st.todo_line());
        let idle: Vec<&str> = st.miles.iter().filter(|m| m.todo.contains(&kfk_engine::Why::NoLoop)).map(|m| m.task.label.as_str()).collect();
        if !idle.is_empty() {
            println!("what can start and has no loop is under: {} (kfk exec <milestone> starts one)", idle.join(", "));
        }
    }
    Ok(0)
}
