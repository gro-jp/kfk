//! what a node's limit notice leaves on record about the account the node runs on
use crate::prelude::*;

/// A limit notice on a node's pane marks the account the node runs on (`running_slot`, `notice_mark`), so that no
/// other seat or agent is put on it. Not when that account has answered about the node's model since `since`: its
/// answer is on record, and says more than the screen.
pub fn mark_left(s: &Store, seat: &Seat, pane: &str, since: f64, offset: i64) -> Result<()> {
    let Some(n) = limit_notice(pane) else { return Ok(()) };
    let slot = running_slot(s, seat)?.unwrap_or(LOGIN);
    let answered = s.account(slot)?.and_then(|a| a.probed_for(&seat.model)).is_some_and(|p| p.state.answered() && p.at >= since);
    if !answered {
        s.record_windows(slot, &notice_mark(&n, &seat.model, since, offset), &seat.model)?;
    }
    Ok(())
}
