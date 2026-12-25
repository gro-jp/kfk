- **The worktrees of closed tasks can be removed.** kfk left every task's worktree in the data home for good: on
  one fleet that was 4,600 worktrees and more than a terabyte after a month, growing by a hundred a day. `kfk tidy`
  says how many are due (their task was closed, done or cancelled, three days ago or longer, and no open review
  reads it) and why the others stay; `kfk tidy --yes` asks git to remove those, one after the other and at low
  priority. It is `git worktree remove`, never forced: git refuses a worktree with changes or files that were not
  committed, and kfk keeps one at a commit that is on no branch. What git ignores in a worktree (what was installed and
  built) goes with it; the task's branch stays, so nothing that was committed goes, and a task that is opened
  again gets its worktree back from its branch. With `kfk config tidy on`, diwan starts a tidy once a day
  (`tidy_after_days`, 3, says how long a task has to be closed). It is off until you turn it on.
