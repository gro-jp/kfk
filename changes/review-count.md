- **kfk counts the rounds of review.** A review says what it reads: `kfk task add ... --reviews <ticket>` (or
  `kfk task set <task> reviews=<ticket>`). Its check says 0 when it approves and 69 when it asks for changes; a
  review that asks for changes is set aside at once as `changes asked`, uncounted and with no dearer model. As a
  third review of the same ticket is added kfk says that it only checks the findings before it, and once changes
  were asked three times that there is no further round. It refuses nothing: what happens then is decided by cos
  or by you. `kfk task show` says which review of its piece a review is; `kfk report` says what the reviews of the
  period took, which piece of work has had the most rounds, and which were sent back three times or more. Reviews
  that were added before, or without `--reviews`, are not counted.
