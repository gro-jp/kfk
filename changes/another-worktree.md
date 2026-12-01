- **`kfk task new-worktree <id>`** gives a task another worktree, with a branch of its own (`kfk/T7-2`), when the one it
  has cannot be worked in or made. The branch begins where the task's committed work is, and open tasks based on the old
  branch are based on the new one. Nothing is moved or removed. Tasks no longer carry git commands that remove or prune
  worktrees (those of v0.0.10 could cost you another task's worktree), and a message names a kfk command only where it
  helps. Integrate the branch that the task's result names: it is the one the work is on, also where the agent chose
  another.
- A worktree that is a copy of another one, or of another repository than the task names now (its `repo` was
  changed), is not worked in; nor is a plain directory in place of a repository that has gone, when the task has a
  worktree already whose repository has gone. An empty administrative file counts as a missing one. A `git worktree
  lock` of yours does not keep its task from running.
- A task is not set `blocked` over its worktree while an earlier attempt is at work in it, at once when the worktree
  turns up unfinished just before an attempt, or because the machine slept.
- Several worktrees can be made at once in one repository, also from a branch of a remote's (`--base origin/main`): a
  `git worktree add` that fails is tried again for some seconds, and a task's branch has no upstream any more. A git
  whose runner dies finishes the worktree it is making.
- An attempt that never had a process (no place for it to work) does not count against the task's attempts. A task
  that has no attempt left is not set failed while it is paused, but when it is resumed: you can give it more meanwhile.
- `git worktree add` says why it failed; a `post-checkout` hook that fails once everything is in place is not a
  failure.
- What kfk said had kept a task from running is taken off it when it runs, whatever the words ("no account has
  headroom ..." too), and not what a person or an orchestrator wrote there since.
- A directory below `GIT_CEILING_DIRECTORIES`, or below one that only looks like part of a bare repository, is a plain
  directory again; a repository whose `.git` is a link to a volume that is away is not taken for one. A kfk that was
  started from inside a git hook does not hand that repository on to its agents and checks (`GIT_DIR` and the like).
