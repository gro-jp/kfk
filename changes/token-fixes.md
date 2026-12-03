- **A check can say "not yet"** (exit 75): the agent's work is done, and what the check waits for outside (CI, a merge)
  has not settled. kfk runs the check again every `check_retry_s` (120 s) without an agent and without holding an
  agent's place, for up to `check_wait_s` (3600 s); then the task is set `blocked`, uncounted, with no dearer model.
  Exit 69 ("what it needs is not there", a tool, a licence, a login, or what is the owner's to decide) sets the task
  aside for the owner at once.
  Before, an agent waited for CI inside its attempt until it was killed, and the next attempt ran on a dearer model.
- **Agents run without Claude Code's background work** (`agent_background`, default `off`): a session that background
  work woke again after it had answered stayed on until its time limit.
- **kfk counts all of an agent's tokens**: it read only the last turn of a session that was woken again, about half of
  the agents' tokens in a week of a real fleet. The orchestrators' meter no longer counts twice a message whose lines
  come between another's. `kfk report` counts attempts set aside apart from failures, and their wait apart from the
  agent's time.
- The role pages: an agent runs the check, fixes what it shows, stops at 0, 75 or 69, and never waits for CI. An
  orchestrator keeps task checks local, and lands a PR with one task of its own, whose check (on its page and in
  docs/tasks-and-checks.md) does not read the PR's CI but lets GitHub judge: it asks whether the PR of its branch
  holds the worktree's head and says on its last line what the landing agent is to do, which is all the agent does;
  a promised merge is GitHub's auto-merge (which merges at once where nothing the base branch requires holds it
  back). A change whose files and interfaces are named is `impl`. `kfk task add` and `kfk task set` say on stderr
  what looks wrong with a check.
