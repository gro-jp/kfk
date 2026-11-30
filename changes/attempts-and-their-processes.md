- **A dead runner's agent is stopped for good, and nothing starts beside what is left of it.** kfk now records
  when a runner, an agent and a check started, next to their process ids: an id alone is given out again by the
  system, the pair is not. A runner whose id went to another process no longer counts as alive (its task used
  to stay `running` for good), and an agent that ignores the request to stop is made to after five seconds when
  it is the very process that was recorded (it used to be left, and the task was started again beside it). What
  an agent started and left behind after it ended is asked to stop; if it does not, the task's next runner sets
  the task `blocked` and names the process, instead of starting another agent in the same worktree.
- **What an agent leaves running is stopped before its check.** A server or a watcher that the agent started in
  the background and did not end went on running, and writing, while the check ran and after it. It is now
  stopped first, and the attempt's note says so. The same for what a check leaves running. A check that needs a
  server starts it itself.
- **"Check passed" and "task done" are one write.** A runner that died between the two left an attempt that had
  passed under a task still running; recovery took that for lost work and ran the task again.
- **A database that cannot be brought up to the new version is refused with the reason.** A column that could
  not be added used to be passed over in silence, and showed later as an unrelated error.
