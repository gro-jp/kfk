- **A worktree that git has not finished making is not worked in.** A task that was stopped while its worktree
  was being made and then resumed, or whose runner died over it, used to get an agent in the half-made
  directory, and could end `done` on a fraction of the repository's files. Its runner now waits until git has
  finished (the task says what it waits for), and after `worktree_wait_s` (ten minutes; new setting) sets the
  task `blocked` with the command that removes the half-made worktree.
- **A repository is not taken for a plain directory.** Where the repository a task names is not there (a volume
  that is not mounted), git cannot be run, or git does not accept the repository, the task is set `blocked` with
  the reason. It used to run in an empty directory, or on the repository's own files.
- The result of a passed task names its branch only where the attempt worked in the task's worktree; `kfk task
  show` no longer looks for the files of an attempt that was never given a place.
