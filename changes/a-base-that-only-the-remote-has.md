- **A task whose `base` is a branch that only a remote has works on a branch of its own.** Git made a local branch of
  that name instead and put the worktree on it, so the agent committed there, the branch `kfk/T12` was never made, and
  kfk looked for the work where there was none. The branch now begins at the remote's. A local branch that came about
  that way stays, and later tasks with that `base` begin at it: delete it once its work is where it belongs.
