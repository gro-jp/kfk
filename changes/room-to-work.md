- **Sessions have room to work.** A session of cos or an orchestrator now compacts at 500000 tokens and is replaced
  at 350000 (`cos_compact`, `orch_compact`, `node_fresh`; they were 200000 and 120000), and an agent's compacts at
  500000 (`agent_compact`, was 150000). The old numbers were made for models that take 200000 tokens; on a model
  that takes a million they had a new session, which reads 40000 to 125000 tokens to pick its work up, compacted
  within minutes of starting, and more than a third of all agent attempts compacted at least once. A value you set
  in `settings.json` stays as it is: take it out (`kfk config orch_compact --unset`) to move to the new one, then
  `kfk fresh <seat>`.
- **kfk reads what a node's model takes from its status line**, and never asks for more: a session on a model that
  takes 200000 tokens is still replaced at 120000, whatever `node_fresh` says. The rule: a session is replaced no
  later than three tenths of its size (80000 tokens at least) below where it compacts.
- **A session that Claude Code compacts while it waits goes on.** Claude Code compacts a long conversation that
  was left alone for about an hour, so that its next call is small. kfk used to count that against the session and
  replace it at the next turn. Now it asks for a short summary, tells the node where the rest is on record, and
  leaves the session be. A compaction in the middle of a turn, where the context was full, still ends the session
  with that turn.
- **A session is replaced after a day** (new setting `node_age_h`, 24; `0`: never for that), as a turn ends, so
  that no node works from summaries of summaries.
- A session is no longer protected from replacement for its first ten minutes. It is left until it has grown by
  20000 tokens since kfk first saw it, which says the same thing without a clock.
- **`kfk report` shows how the sessions went**: for each node how many it had, how often one was compacted in a
  turn and between turns, what a new one starts with, and how much it reads before its first step on the work;
  and how many agent runs were compacted. See [Sessions](docs/sessions.md#what-the-numbers-say). Counted from this
  version on.
- `kfk diwan` lists compactions among its events, and the web view measures a node's context against where its
  session really compacts.
