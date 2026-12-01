- **Each attempt is a process of its own.** A task's runner now starts `kfk _attempt` for every attempt and waits
  for it; the agent and the check run under it, in its process group. That one process is on record for the whole
  attempt (it used to be the agent, then the check), so a pause with `--stop` or a recovery stops all of an
  attempt by it, and it stays until its agent has gone so that what the agent started is still found. It gives
  the verdict itself. Nothing changes in how tasks are run or counted; `ps` shows one more process per agent at
  work, and `runs/<run>/kfk.log` holds what an attempt's own process had to say.
- What an attempt has at work, its agent and then its check, is on record beside the attempt's own process
  (`runs.work`). If that process is killed outright, its agent is still known for sure and is stopped with
  everything below it and with its group, as before.
- An agent or a check that runs past its time limit is stopped with what it started and with what has come into
  the attempt's process group since: also what a script that has ended left in the background.
- An attempt whose own process is killed from outside, or cannot be started, is cleared up by its runner: what it
  left at work is stopped, the run is marked `error`, and the task is set `blocked` with the reason.
- `tests/manual/upgrade.sh <old kfk> <new kfk>` rehearses an upgrade without a stop, with a stand-in for the
  agent: work in flight under the old kfk, the binary replaced, both versions at work side by side.
- Where an attempt works is decided by its runner before the attempt's process is there, and the worktree made
  then: a stop does not end git in the middle of making it.
- **Upgrading:** runners that are at work keep running their attempts the old way, inside themselves; runners
  started after the new kfk is installed start `kfk _attempt`. Nothing needs to be stopped. Two things hold only
  once the processes of the older kfk have finished or been restarted: an attempt whose own process was killed
  outright together with its runner is stopped for sure (an older kfk only asks it to stop); and going back to
  the older kfk while runners of this one are at work sets their tasks `blocked` at the next attempt
  (`kfk task reopen` once the newer kfk is installed again).
