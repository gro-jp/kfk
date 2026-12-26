- **A node's session is replaced at 450000 tokens and compacts at 650000** (`node_fresh`, `cos_compact`,
  `orch_compact`; they were 350000 and 500000). The two move together because of kfk's own rule: a session is
  replaced no later than three tenths of its size below where it compacts, so that the node has room to hand
  over. With `node_fresh` at 450000 beside 500000, sessions would still have been replaced at 350000. Agents are
  as they were (`agent_compact`, 500000).
  - What it buys and what it costs: fewer hand-overs, and a node that keeps what it worked out for longer; and
    each call near the end of a session reads more, since a node reads its whole context with every call.
    Which weighs more depends on the fleet: `kfk report` shows what the nodes cost and how their sessions
    went, and `kfk config node_fresh 350000` brings the earlier point back.
  - The room is still ample. On one fleet, in two and a half days, the 62 sessions that reached the earlier
    point grew by 10000 tokens more at the median before they ended, and by 29000 at the most; there are
    195000 below where a session compacts now.
  - A fleet that set none of the three moves with the upgrade, each node as its next session starts: a node
    is told where it compacts as it starts, and a session that runs is replaced by what it was started with.
    `kfk fresh <seat>` does it at once. A value in `settings.json` stays as it is (`kfk config orch_compact
    --unset` takes it out); where the earlier 500000 is set there, sessions go on being replaced at 350000.
