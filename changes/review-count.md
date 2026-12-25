- **kfk counts the rounds of review.** A review says what it reads: `kfk task add ... --reviews <ticket>` (or
  `kfk task set <task> reviews=<ticket>`). Its check says 0 when it approves and 69 when it asks for changes; a
  review that asks for changes is set aside at once as `changes asked`, uncounted and with no dearer model. Each
  such verdict is a round of review of that ticket's work, whether a new review gave it or one that was opened
  again after the mend. As a review is added or opened again, kfk says where the work stands once that matters:
  that this one only checks the findings before it, when the work has its two full reviews; and that there is no
  further round, once changes were asked three times. It refuses nothing: what happens then is decided by cos or
  by you. `kfk task show` says how the rounds stand, on a review and on the ticket it reads; `kfk report` says
  what the reviews of the period took, which piece of work has had the most rounds, and which were sent back
  three times or more. Reviews that were added before, or without `--reviews`, are not counted.
