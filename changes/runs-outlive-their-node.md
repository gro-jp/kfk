- **Runs outlive the node that started them.** When an orchestrator's node ended while its `kfk exec` was running
  (a restart by the keeper, an account rotation, `kfk down --force`, an upgrade), the exec loop, its runners and
  their agents ended with it: Claude Code ends every process its commands started, and the loop was one of them.
  The docs said otherwise; the tests used a stand-in node that does not do this. `kfk exec` and `kfk run` now start
  the loop or the runner as nobody's child and watch it instead of owning it, so the work goes on and the
  orchestrator finds it when it is back. `kfk exec --detach` and `kfk run --detach` were not affected.
