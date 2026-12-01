- **What an attempt left running is said on the attempt.** An agent can start things that outlive it: a database
  for its tests, a watcher, a search that never ended. They used to go unnoticed for hours. Every attempt now has
  a mark that all it starts inherits (`KFK_ATTEMPT`), and after the verdict the attempt's note lists what still
  carries it: `left running: postgres (4711)`. Nothing of it is stopped, since kfk cannot tell what was forgotten
  from what other agents use (an `adb` server, a Gradle daemon). Not listed: a program that comes with macOS
  (a shell and the scripts it runs, `sleep`, `tail`), whose environment the system shows to nobody.
- **An attempt that is cut short is stopped with everything below it.** At a time limit, on `pause --stop`, and
  when its runner died, kfk used to stop the agent's own process group, and Claude Code runs every tool command
  in a session of its own. It now also stops everything the agent (or the check) has started: asked together,
  and made to stop when the grace is over. What a process starts on the request to stop (a shell's handler that
  clears up) is left to work until then.
- **A dead runner's agent is stopped for good, and nothing starts beside it meanwhile.** It used to be asked only,
  and the task was put back and could be started again while the old agent was still there. It is now made to
  stop after five seconds, where it is the very process that was recorded, and its attempt stays `running` until
  it is gone: no other attempt of the task begins before that. What could only be asked and stayed is said, on
  the attempt and in the answer of `kfk task pause --stop`.
- **A runner, an agent and a check are known by process id and start.** An id alone is given out again by the
  system: a dead runner whose id had gone to another process kept its task `running` for good.
- **One attempt at a time on a task.** An attempt does not begin while another attempt of the same task is still
  running (the task was reopened, failed or blocked by hand while its agent worked). The new runner waits, and the
  task says what it waits for.
- **Three runner deaths without a verdict in between set a task aside, whoever notices them.** The count was kept
  by one exec loop in memory and was lost when the keeper or `kfk status` recovered the task first. Restart the
  keeper after upgrading (`kfk diwan stop; kfk diwan start`): one from before does not count.
- **"Check passed" and "task done" are one write.** A runner that died between the two left an attempt that had
  passed under a task still running; recovery took that for lost work and ran the task again.
- **A database that cannot be brought up to the new version is refused with the reason.** A column that could
  not be added used to be passed over in silence, and showed later as an unrelated error.
