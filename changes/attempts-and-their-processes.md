- **Nothing an attempt started outlives it.** When an attempt is over (passed, failed, killed at its time limit,
  paused with `--stop`, or its runner died), kfk now stops what its agent and its check started and left running:
  a server, a watcher, a tool that outlived a killed agent. It used to stop only the agent's own process group,
  and Claude Code runs every tool command in a session of its own; such leftovers ran on for hours and could
  write in a worktree that the next attempt used. They are stopped after the check, so a check can still use
  what its agent brought up. The attempt's note says so when something was there.
  - What is the attempt's is found by a mark in its environment (`KFK_ATTEMPT`, a random value that everything it
    starts inherits) and, while the agent or check is alive, by who started whom.
  - To leave something running on purpose: `env -u KFK_ATTEMPT <command>`.
  - Not found: a program that comes with macOS (`/bin/sh`, `sleep`, `tail`) that detached itself and is left after
    its agent ended. The system shows nobody the environment of its own programs.
  - Tools that keep a daemon of their own between runs (a Gradle daemon, a compiler cache server) lose it at the
    end of the attempt that started it, and start it again when they next run.
- **A dead runner's agent is stopped for good.** It used to be asked only, and when it ignored the request the task
  was started again beside it. What carries the attempt's mark is made to stop after five seconds.
- **One attempt at a time in a task's worktree.** A runner that takes a task first stops what earlier attempts of
  it left; if something cannot be stopped, the task is set `blocked` with the process named. And an attempt does
  not begin while another attempt of the same task is still running (the task was reopened, failed or blocked by
  hand while its agent worked): the new runner waits for that attempt to be over.
- **A runner is known by its process id and when it started.** An id alone is given out again by the system: a
  dead runner whose id had gone to another process kept its task `running` for good.
- **Three runner deaths in a row set a task aside, whoever notices them.** The count was kept by one exec loop in
  memory and was lost when the keeper or `kfk status` recovered the task first. It is counted against the task.
- **"Check passed" and "task done" are one write.** A runner that died between the two left an attempt that had
  passed under a task still running; recovery took that for lost work and ran the task again.
- **A database that cannot be brought up to the new version is refused with the reason.** A column that could
  not be added used to be passed over in silence, and showed later as an unrelated error.
