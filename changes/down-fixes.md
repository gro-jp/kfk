- **`kfk up` in another terminal ends a `kfk down` that still waits.** A `kfk down` that was waiting (for a node to
  end its turn, or with `--finish` for the attempts in flight) went on after the hold had been lifted: it took
  tasks from runners that were about to begin, ended every loop, and said the fleet was down while it was up. Now
  it looks at the hold before each step, takes nothing more down once the hold is gone, says so, and ends with exit
  status 1. `kfk up` waits for it to end, and starts again what it took down in the moment before it saw so: a
  node that it stopped, a loop that it ended.
- **`kfk down --stop` does not hold a fleet that `kfk up` has just brought up.** A `kfk down --stop` whose hold was
  lifted in the moment before it ended the agents held the fleet anew and ended them: the fleet was up and held,
  and nothing said so. It now ends the agents only under the hold that it set itself.
- **`kfk up` starts no agent while the token store cannot be read.** After a restart with the Keychain still locked
  it refused to start the nodes, as before, but lifted the hold and started the loops of `kfk exec`, whose agents
  would have run without their tokens. Now the fleet stays held and no loop is started until a `kfk up` can read
  the store.
- `kfk up` is refused when a node runs it while the fleet is held: it would stop the node that runs it before the
  hold is lifted.
- A node is no longer counted as in the middle of a turn because an agent it started in the background is still at
  work after its turn has ended. `kfk down` waited `down_wait_s` for such a node and said it was stopped in the
  middle of a turn.
