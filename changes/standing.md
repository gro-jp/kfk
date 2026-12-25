- **kfk says where the open work stands.** `kfk status` has two new lines: how many milestones are open and how
  they stand (at work, with a task that can start, waiting for another ticket, paused, blocked or failed
  themselves, with only blocked or failed work left, finished beneath and not closed, not cut into tasks yet), and
  how many tasks are to do beneath them and why they have not begun (they can start and a loop is there, they can
  start and no loop runs them, they wait for a ticket that is at work, to do, or blocked, they are paused, they
  have no check). `kfk report` says which milestones stand each way, who owns them and which has stood still the
  longest, and names the milestones under which a task can start and no loop runs. No model reads the tickets for
  it: it is the rule by which a loop starts tasks, asked of every open milestone at once
  ([Where the work stands](docs/tasks-and-checks.md#where-the-work-stands)). On one fleet 28 of 57 open
  milestones were finished beneath and not closed, each waiting for something outside the fleet, and no task that
  could start was without a loop: nothing there said so before.
- `kfk status` says how many orchestrators are up, of how many at the most (`max_orchestrators`).
- `kfk report` says how many agents were at work at once in the period, on average and at the most, beside how
  many may be (`max_agents`).
