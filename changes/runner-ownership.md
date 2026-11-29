- **A running task always has its runner.** A task is now taken in the name of the process that will run it, in
  the same step. Before, the runner wrote its own name a moment later, and one that died in between left its task
  `running` for ever, with nothing to requeue it and `kfk wait` never returning. `kfk exec` also notices at once
  when a runner dies, puts the task back and starts it again (it used to end early with the task still marked
  running); after three such deaths the task is set to `blocked` with the reason.
- **Whoever finds a dead runner also stops its agent.** `kfk status` and `kfk wait` used to requeue the task and
  leave the agent at work in the same worktree, spending tokens. They, the keeper, `kfk run` and `kfk exec` now
  share one recovery. It also ends an attempt whose runner died after its task was dropped or closed by hand, which
  used to count against `max_agents` for ever, and it no longer un-counts an attempt that had already finished.
- **Only the runner a task belongs to can change it.** Beginning an attempt, the waiting note and the final verdict
  are refused once the task has been requeued, paused and stopped, dropped or given to another runner. A verdict
  that comes late is put on record (`late-verdict`) instead of closing the task under its new runner. A recovery
  that was overtaken by another one changes nothing either.
- **Work left open under a closed ticket no longer counts.** After `kfk task done <id> --force`, `kfk exec` did not
  run what was left open beneath the ticket, but still counted it, so the ticket above read "7/10 done" and
  "not finished" for ever. The summary now counts what exec runs and lists the rest as `closed above`; the web
  view's lanes and the idle stop of an orchestrator follow the same rule.
- `kfk exec` takes only tasks that are still queued when it gets to them: one that was blocked or failed in the
  meantime is left as it is.
