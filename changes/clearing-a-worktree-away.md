- **`kfk task clear-worktree <id>`** moves a worktree that is not one to work in to `<data home>/cleared/`, with what
  git has on record of it, so that the next attempt makes it again. It deletes nothing, touches no other worktree of
  the repository, and refuses while anyone is at work there. Tasks no longer carry git commands that remove or prune
  worktrees (those of v0.0.10 could cost you another task's worktree).
- A worktree that is a copy of another one, or of another repository than the task names now (its `repo` was
  changed), is not worked in; nor is a plain directory in place of a repository that has gone, when the task has a
  worktree already. An empty administrative file counts as a missing one.
- A task is not set `blocked` over its worktree while an earlier attempt is at work in it, at once when the worktree
  turns up unfinished just before an attempt, or because the machine slept. What only a git that is busy for a moment
  would mend is waited for some seconds, not ten minutes.
- An attempt that never had a process (no place for it to work) does not count against the task's attempts.
- `git worktree add` says why it failed; a `post-checkout` hook that fails once everything is in place is not a
  failure.
- What kfk said had kept a task from running is taken off it when it runs, whatever the words ("no account has
  headroom ..." too), and nothing that a person or an orchestrator wrote.
- A directory below `GIT_CEILING_DIRECTORIES`, or below one that only looks like part of a bare repository, is a plain
  directory again; a repository whose `.git` is a link to a volume that is away is not taken for one.
