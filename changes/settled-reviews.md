- **An orchestrator is told to settle the reviews it has spent, and is reminded of old ones.** A review that asked
  for changes stays `blocked` after the work was mended and reviewed again, and nothing told its orchestrator what
  to do with it: its role page had no word of `kfk task cancel`. On one fleet about 150 tickets that their own
  check had set aside with 69 lay blocked under one orchestrator, 120 of them under a single milestone, and some
  hundred of them reviews that had asked for changes; they counted as blocked work, kept their worktrees from
  `kfk tidy`, and kept `kfk task done` from closing their milestones. The role page now says when such a review is
  spent (the work was mended and a review after the mend has approved, or what was decided above the orchestrator
  settled the work) and how to drop it (`kfk task cancel`, its verdict stays on record): three lines. And
  `kfk brief` reminds an orchestrator at the start of a session of the tickets that their own check set aside with
  69 and that were neither changed nor noted for two days: how many, which lies longest, and the first twenty by
  name. A note on a ticket keeps it out of the reminder for two days, for one that waits for an answer from above.
  kfk cancels none by itself. An orchestrator has both from its next session on (`kfk fresh <seat>` gives it one
  as its next turn ends, `kfk fresh <seat> --now` at once).
