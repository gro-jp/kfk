- **A milestone whose turn has not come is no longer said to be "not cut into tasks yet".** A milestone with
  nothing beneath it that waits for another ticket (or a goal over it does) is counted as waiting for another
  ticket, in `kfk status` and `kfk report`; behind a ticket that is blocked, failed or cancelled it is counted with
  the work that is stuck. "Not cut into tasks yet" is left for the milestones that nothing keeps their orchestrator
  from cutting. On one fleet 9 of 11 milestones that v0.0.25 called not cut were waiting for another milestone.
