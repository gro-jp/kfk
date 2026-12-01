- **A worktree that git has not finished making is not worked in.** A task that was stopped while its worktree
  was being made and then resumed, or whose runner died over it, used to get an agent in the half-made
  directory, and could end `done` on a fraction of the repository's files. Its runner now waits until git has
  finished (the task says what it waits for), and after `worktree_wait_s` (ten minutes; new setting) sets the
  task `blocked` and says what to do. The same for what a `git worktree add` leaves that was asked to stop and
  did not get to the end of taking its work apart, for a worktree whose repository was moved (the message names
  `git worktree repair`), and for a directory in a worktree's place that git did not make. What a task said had
  kept it from running is taken off it when it runs.
- **A repository is not taken for a plain directory.** Where the repository a task names is not there (a volume
  that is not mounted), git cannot be run, git does not accept the repository, or it is a bare one, the task is
  set `blocked` with the reason. It used to run in an empty directory, or on the repository's own files. kfk's
  own git commands act on the repository a task names whatever `GIT_DIR` says in its environment.
- The result of a passed task names its branch only where the attempt worked in the task's worktree; `kfk task
  show` no longer looks for the files of an attempt that was never given a place.
