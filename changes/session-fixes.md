- **A session that has only aged is taken up again when its node starts.** Since v0.0.20 a node that started
  (`kfk up`, or diwan after its Claude Code had exited) gave up a session that had run for `node_age_h` hours,
  without the hand-off that a session is asked for, and the hours a fleet was down counted. Now it is taken up,
  and asked for its hand-off as its next turn ends.
- **A node that runs is replaced by where it compacts, not by where the setting says.** A setting that is changed
  reaches a node at its next start, so after `cos_compact` or `orch_compact` was raised (by the upgrade to v0.0.20,
  say) a node that still ran compacted in the middle of a turn before kfk asked for its hand-off. A node now says
  with its status line what its Claude Code was started to compact at, and kfk goes by that.
- **A compaction of a conversation that was left alone is known as one also where a turn was interrupted.** A turn
  that is interrupted with Esc has no end that Claude Code tells kfk of, so the node counted as in a turn, and the
  compaction as one of a full context: the session was replaced. kfk now also looks at how large the context was.
- **A session is taken up only where it fits.** kfk keeps what each model takes on each account, as the account
  said it when it was asked about the model, or a node's status line did, and looks once more as a node starts: a
  session that would leave no room in what the seat's model takes there starts new. That was not needed while
  every session was replaced at 120000 tokens; it is with sessions of 350000, where a seat is given another model
  or an account gives a model less. Where nobody has said yet what the model takes there, as at the first `kfk up`
  after this upgrade, what the session's own node said stands: the sessions that the upgrade finds are kept.
- **A session is not replaced before it has done some work.** What it has grown by is measured from its first step
  on the work, and no longer from when kfk first saw it: on a model that takes 200000 tokens a new session read
  75000 to pick its work up, was replaced for that, and left the same reading to the next one.
