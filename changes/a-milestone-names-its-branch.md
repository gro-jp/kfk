- **kfk knows which branch a milestone was integrated on.** `kfk task branch M-12 feat/currency` puts the branch and its
  commit on record, one in each repository the work is in; orchestrators do it once they have integrated a milestone. It
  names the tasks whose commits the branch does not hold. `kfk task show` says when the branch has moved since, and it and
  `kfk brief` name the tasks that were done after that, so a new session sees what is still to be merged. Until now the
  branch was only named in words, in the milestone's result. Nothing is pushed: this is the first step towards kfk
  landing finished work.
