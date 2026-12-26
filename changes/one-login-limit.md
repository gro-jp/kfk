- **With no pool, an agent that meets a usage limit is no longer started again at once, over and over.** kfk
  repeats an attempt that ended at a usage limit on another account. With no account in the pool, which is how kfk
  runs with no setup, the only account is the login Claude Code has, and the choice always answered with that
  login. The task's runner began the next attempt there at once, it ended at the same limit, and so on without a
  pause until the limit was gone: each a `claude -p` of its own and a line in the task's history. The same went for
  a login whose sign-in the server refused. A task's runner now leaves the login alone after it refused an attempt,
  as it leaves an account of a pool: until the window the server named resets, 15 minutes where it named none, an
  hour after a refused sign-in. The task is set aside (`blocked`) and says which account refused it and when it is
  tried again, or waits for that with `capacity_wait_s` ([Accounts](docs/accounts.md#limits-in-mid-flight)). Other
  tasks are given the login as before, and `kfk run` on the task tries at once. Found by reading the code, not on a
  fleet. What this costs on one login: a task that was refused for a moment only (too many requests at once) was
  started again at once, and is now set aside unless `capacity_wait_s` gives it time.
- **A task that waits for an account goes back to one that refused it, and `capacity_wait_s` is for the whole
  wait.** A task's runner kept the accounts that had refused an attempt out of its choice for as long as it lived.
  With `capacity_wait_s` set, a task that had been refused on every account waited the whole time and was then set
  aside, also where an account was free again long before. The runner now leaves such an account alone only until
  the refusal is over. An attempt that is refused again before it did anything does not start the time over; one
  that worked before it met a limit does.
- A runner that was started before the upgrade is still the earlier kfk and goes on as before until its task
  ends; `kfk down --finish` and then `kfk up` puts every runner on the installed kfk.
