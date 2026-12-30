//! kfk tidy: the worktrees of closed tasks are removed
use crate::ctx::Ctx;
use anyhow::{bail, Result};
use kfk_engine as en;

pub fn tidy(c: &Ctx, yes: bool, days: Option<f64>) -> Result<i32> {
    let (t, after) = (kfk_util::now(), days.unwrap_or(c.s.cfgi("tidy_after_days") as f64));
    if after.is_nan() || after < 0.0 {
        bail!("--days is a number of days, 0 or more");
    }
    if yes {
        // (it gives way to everything else on the machine: the worktrees of a month are a great many files)
        unsafe { libc::setpriority(libc::PRIO_PROCESS, 0, 19) };
        let done = en::tidy(&c.s, t, after, &mut |line| println!("{line}"))?;
        println!("{}", done.summary());
        return Ok(0);
    }
    let all = en::trees(&c.s, t, after)?;
    let mut why: Vec<(String, usize)> = vec![];
    for stays in all.iter().filter_map(|x| x.stays.as_ref()) {
        match why.iter_mut().find(|k| &k.0 == stays) {
            Some(k) => k.1 += 1,
            None => why.push((stays.clone(), 1)),
        }
    }
    why.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    let stay: usize = why.iter().map(|k| k.1).sum();
    println!("{} worktrees under {}/wt", all.len(), c.s.kh);
    println!("{} are due: their tasks were closed (done or cancelled) {} ago or longer", all.len() - stay, en::in_days(after));
    // (not while a tidy is at work: one that is just being removed looks as if somebody had to see to it)
    let at_work = en::tidy_at_work(&c.s.kh);
    let held = if at_work.is_some() { vec![] } else { en::held_back(&c.s.kh, &all) };
    if !held.is_empty() {
        println!("{} of those stay until somebody sees to them:", held.len());
        held.iter().for_each(|(name, why)| println!("  {name}: {why}"));
    }
    if held.iter().any(|(_, why)| why.starts_with(en::HOLDS)) {
        println!("git -C {}/wt/<name> status -unormal shows what was not committed. Commit it to the task's branch, or remove it: the next tidy then takes the worktree.", c.s.kh);
    }
    for (stays, n) in &why {
        println!("{n} stay: {stays}");
    }
    println!("kfk tidy --yes asks git to remove what is due. Git refuses a worktree that holds what was not committed, and the branches stay: nothing that was committed goes.");
    if let Some(pid) = at_work {
        println!("a tidy is at work now (pid {pid}; its log is {}/log/tidy.log): ask again when it has ended which of them stay", c.s.kh);
    }
    Ok(0)
}
