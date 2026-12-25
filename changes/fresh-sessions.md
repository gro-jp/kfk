- **A node's session no longer grows old.** cos and the orchestrators used to keep one conversation for as long as
  the fleet ran: every restart resumed it, and Claude Code compacted it again and again, each summary longer than
  the one before. After a month, cos had 21k tokens of room left after a compaction and compacted every seven calls,
  for six minutes at a time. Now a session is a cache of the work and the store is its record. Once a node's context
  has reached the new setting `node_fresh` (120000 tokens), kfk asks the node for a short hand-off (`kfk handoff`,
  at most 6000 characters) and diwan starts it with a new session. The new session reads `kfk brief`: one page,
  made from the store, with the hand-off, the open goals and milestones, what is blocked and what waits for you. A
  node in the middle of a long turn is told after a tool call, so it hands over before compaction is reached.
  Compaction stays on as a brake only: a session that was compacted is replaced when its turn ends, and a turn that
  is compacted three times (`node_compactions`) in the middle of it. No model is asked anything for this: Claude
  Code tells kfk of each turn through hooks. See [Sessions](docs/sessions.md).
- **`kfk down` and `kfk up` go on with the work.** `kfk up` starts again the orchestrators that `kfk down` stopped
  while they owned open work, not cos alone. A node takes its session up again while that is small, and starts with
  a new one if it has grown; kfk says which do. A node that diwan restarts after it exited follows the same rule.
- New commands: `kfk fresh <seat>` gives a node a new session by hand (`--now` does not wait for its turn to end),
  `kfk handoff` writes or prints a hand-off, and `kfk brief [seat]` prints the page a new session starts from.
- **One loop runs the work under a ticket.** A second `kfk exec` on a ticket whose loop is running joins that loop
  and prints the same summary. Before, every call started a loop of its own, and an orchestrator that called it
  after each restart left many of them running.
- After the upgrade, a node gets the hooks when it is next started. `kfk fresh <seat> --now` starts one at once;
  `kfk down`, then `kfk up`, starts them all, each with a new session if the one it had has grown.
