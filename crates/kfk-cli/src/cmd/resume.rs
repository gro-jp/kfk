//! what `kfk up` takes up again of a fleet that was down: the loops of `kfk exec`, and what a `kfk down` that was
//! still at work took down meanwhile
use crate::ctx::Ctx;
use anyhow::Result;
use kfk_diwan as dw;
use kfk_store::Hold;

/// a loop that was started again: its ticket, and the process that its record named until then
pub type Again = (i64, Option<i64>);

/// Whether the fleet is gone as a whole though nothing took it down: nodes are on record as up and none is, the
/// keeper is gone, and no loop of `kfk exec` is left. What ended a loop then ended everything at once (a logout
/// ends every process of its owner, and is no restart of the machine), and not that loop alone. Not so where a
/// command stopped the nodes (`kfk down --nodes` puts that on record), or where a loop or the keeper still runs:
/// a loop that is gone there ended by itself.
pub fn fleet_is_gone(c: &Ctx) -> Result<bool> {
    let seats = c.s.seats()?;
    let on_record = seats.iter().any(|s| s.state == "up");
    let none_up = !seats.iter().any(|s| matches!(dw::node_state(&c.s, s), "up" | "unknown"));
    let no_loop = !c.s.exec_loops()?.iter().any(|l| kfk_util::alive_as(l.pid, l.born));
    Ok(on_record && none_up && no_loop && dw::diwan_pid(&c.s.kh).is_none())
}

/// Start again the loops of `kfk exec` that are gone and that kfk knows the end of (`kfk_engine::start_loops`), and
/// say which. `but` are the ones this command started a moment ago: until such a loop has put itself on record,
/// the record still names the process that is gone, and the loop is not started twice. Once the record names the
/// new process, a loop that is gone is one that was ended since, and is started. Returns what was started.
pub fn loops(c: &Ctx, but: &[Again]) -> Result<Vec<Again>> {
    let (mut again, mut labels) = (vec![], vec![]);
    let (_, left) = kfk_engine::start_loops(&c.s, kfk_util::booted(), &mut |t, jobs| {
        let was = c.s.exec_loop(t.id)?.map(|(pid, _)| pid);
        if but.contains(&(t.id, was)) {
            return Ok(());
        }
        kfk_engine::launch(&["_exec".into(), t.id.to_string(), jobs.to_string()], &format!("exec-{}", t.slug()), false)?;
        again.push((t.id, was));
        labels.push(t.label.clone());
        Ok(())
    })?;
    if !labels.is_empty() {
        println!("kfk: the work under {} goes on: {} started again", labels.join(", "), if labels.len() == 1 { "its loop was" } else { "their loops were" });
    }
    // (a loop that ended by itself is not brought back unasked)
    for label in left {
        println!("kfk: the loop of kfk exec under {label} had ended, and neither kfk down nor a restart of the machine ended it (it was killed, or it crashed): it is not started again. kfk exec {label} starts it.");
    }
    Ok(again)
}

/// The hold that was lifted names the `kfk down` that set it. One that still waits in another terminal goes on
/// until it sees the hold gone, which is within a moment: it is waited for, so that what it took down after this
/// command had looked can be started again. False where the hold names no process (a kfk before v0.0.22 set it):
/// nothing is known of one that waits.
pub fn down_has_ended(hold: &Hold) -> bool {
    let Some(pid) = hold.pid else { return false };
    // (the longest it goes on without looking: while runners give their last word, and its loops are ended)
    for _ in 0..250 {
        if !kfk_util::alive_as(pid, hold.born) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    true
}
