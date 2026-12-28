- **`kfk land` lists the finished work that is ready to go to the main branch.** By repository, every milestone with a
  branch on record: `ready`, `held`, `not yet`, `no remote` or `in main`, with the reason. A branch is held where it
  carries commits that nobody meant to send, such as unpushed ones of yours that its tasks began on, or the work of another
  milestone that is not to land yet. Squash merges are recognised. Finished milestones without a branch on record come with the command
  that puts it there. It asks git on this machine only: nothing is fetched, pushed or changed.
