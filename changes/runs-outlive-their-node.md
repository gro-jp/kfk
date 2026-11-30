- **Runs outlive the node that started them.** When an orchestrator's node ended while its `kfk exec` was running
  (a restart by the keeper, an account rotation, `kfk down --force`), the exec loop, its runners and their agents
  ended with it: Claude Code ends every process its commands started, and the loop was one of them. The docs said
  otherwise; the tests used a stand-in node that does not do this. `kfk exec` and `kfk run` now start the loop or
  the runner as nobody's child and watch it instead of owning it, so the work goes on. `kfk exec --detach` and
  `kfk run --detach` were not affected.
- **`kfk exec` joins work that is going on.** A second `kfk exec` on a ticket, which is what an orchestrator runs
  when it is back after a restart, waits for the tasks another loop or a `kfk run` has in hand and ends with the
  true summary. It used to end at once, with those tasks still running and the ones behind them "waiting on a
  dependency that did not finish".
- **Upgrading:** loops started by v0.0.4 or before are still children of their orchestrator and end with its node.
  Install this version when none is at work, or expect what they had in hand to start again.
