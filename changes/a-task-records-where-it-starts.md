- **kfk notes the commit at which the branch of a task begins.** A task's branch begins at what was checked out at the
  time, or at the task's `base`, and only git's log of the branch said so, for as long as git keeps that. `kfk task show`
  says it behind the worktree, and with `--json` as `starts`. Branches made before this version, or by hand, have none.
