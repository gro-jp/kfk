- **A running task always has its runner.** A task is now taken in the name of the process that will run it, in
  the same step. Before, the runner wrote its own name a moment later, and one that died in between left its task
  `running` for ever, with nothing to requeue it and `kfk wait` never returning. `kfk exec` also notices at once
  when a runner dies, puts the task back and starts it again (it used to end early with the task still marked
  running); after three such deaths the task is set to `blocked` with the reason. `kfk run` says so when its
  runner died.
- **Whoever finds a dead runner also deals with its agent.** `kfk status` and `kfk wait` used to requeue the task
  and leave the agent at work in the same worktree, spending tokens. They, the keeper, `kfk run` and `kfk exec` now
  share one recovery: it asks the agent to stop and waits up to five seconds for it to go, so that the next
  attempt does not find it still writing. It also ends an attempt whose runner died after its task was dropped
  or closed by hand (such an attempt used to count against `max_agents` for ever; attempts begun by kfk up to
  v0.0.2 do not name their runner and are not found this way), and it no longer un-counts an attempt that had
  already finished.
- **Only the runner a task belongs to can change it.** Beginning an attempt, the waiting note and the final verdict
  are refused once the task has been requeued, paused and stopped, dropped or given to another runner. A verdict
  that comes late is put on record (`late-verdict`) instead of closing the task under its new runner. A recovery
  that was overtaken by another one changes nothing either.
- **Work left open under a closed ticket no longer counts.** After `kfk task done <id> --force`, `kfk exec` did not
  run what was left open beneath the ticket, but still counted it, so the ticket above read "7/10 done" and
  "not finished" for ever. Now one rule holds everywhere: the summary of `kfk exec` (which lists the rest as
  `closed above`), `kfk task done` on a ticket above, the web view's lanes, and the idle stop of an orchestrator.
  What an agent is still on counts wherever it is; nothing else under a dropped ticket does.
- `kfk exec` takes only tasks that are still queued when it gets to them: one that was blocked or failed in the
  meantime is left as it is.
- **Upgrading:** let `kfk exec` loops started by v0.0.2 or before finish, or stop them, before installing. One
  that is still running afterwards keeps working, but a task it has just claimed can be put back in the queue
  once before its runner has started; nothing is lost, the loop starts it again.
