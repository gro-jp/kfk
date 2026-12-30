- **`kfk tidy` names the worktrees that are due and stay all the same.** The worktree of a closed task stays when it
  holds what nobody committed, when its commit is on no branch, or when it is not whole. Only `kfk tidy --yes` and
  the log of the day's tidy named those. Now `kfk tidy`, which removes nothing, lists each with why, and with how
  many files are changed and new (a new directory counts as one).
- **New files no longer go unseen with a worktree.** In a repository that is set not to show new files
  (`status.showUntrackedFiles=no`), git removed the worktree of a closed task with the uncommitted new files in it,
  without a word. kfk now has git look for them whatever the repository is set to.
