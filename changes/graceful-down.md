- **`kfk down` takes the whole fleet down, in order, and `kfk up` goes on with the work.** Before a restart of the
  machine: `kfk down --stop` (end the agents; their attempts are not counted) or `kfk down --finish` (let them
  finish the attempts they are on). kfk holds the fleet first, so that nothing new starts; stops every node between
  two turns (a node in the middle of a turn is told to end it, and waited for up to the new setting `down_wait_s`,
  120 seconds); then the agents; then the loops of `kfk exec`, whose records stay. After the restart `kfk up` lifts
  the hold, starts those loops again and starts cos and the orchestrators that owned open work: the tasks that were
  stopped are run again on the same rung, with no death counted against them. `--all` stops the web view and the
  PostgreSQL of the log archive too. See [Taking the fleet down](docs/shutdown.md).
- **A machine that went down without `kfk down` comes back the same way.** `kfk up` starts again every loop of
  `kfk exec` on record whose process is gone. Before, the work under a ticket stood still until its orchestrator
  ran `kfk exec` again.
- While the fleet is held, `kfk run` and `kfk exec` are refused and say why, and `kfk status` shows the hold
  (`held_since` in its JSON).
- `kfk down --force` is now `kfk down --nodes` (`-n`): it stops the nodes at once and nothing else, and the work
  goes on without them. The old name is still taken. A plain `kfk down` is refused while attempts are running, as
  before, and now asks for `--stop` or `--finish`.
- `kfk down` is refused when a node runs it: it would stop its own window halfway.
- A node's settings name one more hook, `StopFailure`: a turn that an error of the API ended is over for kfk too.
