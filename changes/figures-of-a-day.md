- **The README and the configuration guide give figures from a day on one fleet.** The Status section of the
  README says what `kfk report` showed in the 24 hours to 12:17 UTC on 2026-12-26 on the fleet kfk is developed
  on, with a pool of its owner's own accounts: 403 tasks passed in 499 agent runs, a third of the tokens went to
  coordination, and no session of cos or of an orchestrator was compacted in the middle of a turn. The guide
  gives what an agent and an orchestrator started with there once the settings of v0.0.25 were in, beside the
  figures from an empty directory: the first answer of a run counted 15,900 tokens at the median where it had
  counted 31,600 the day before, and a session of an orchestrator started at 46,600 where it had started at
  50,400. Nothing in kfk itself changes.
