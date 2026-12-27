- **With no pool, an agent that meets a usage limit is no longer started again at once, over and over.** An
  attempt that ends at a usage limit is not counted, and its task is given an account again
  ([Accounts](docs/accounts.md#limits-in-mid-flight)). With no account in the pool, which is how kfk runs with no
  setup, the only account is the login Claude Code has, and the choice always answered with that login. The
  task's runner began the next attempt there at once, it ended at the same limit, and so on without a pause until
  the limit was gone: each a `claude -p` of its own and a line in the task's history. The same went for a login
  whose sign-in the server refused. A task's runner now leaves the login alone after it refused an attempt, as it
  leaves an account of a pool: until the window the server named resets (while that window stands refused on
  record), 15 minutes where it named none, an hour after a refused sign-in. The task is set aside (`blocked`) and
  says which account refused it and from when it is worth running again, or waits for that with
  `capacity_wait_s`. After a refused sign-in it names no time, which would mend nothing: its owner signs in
  again first. Other tasks are given the login as before, and `kfk run` on the task tries at once. Found by
  reading the code, not on a fleet.
- **What this costs on one login.** With `capacity_wait_s` at its default (`0`), every task that is started while
  the login refuses is set aside after one agent, and none is started again by itself when the refusal is over,
  where the runners used to go on at that moment: `kfk run <task>` starts one again, or `kfk task reopen <task>`
  and `kfk exec`. Who runs unattended on one login sets `capacity_wait_s` (`900` at least; hours for a usage
  limit). A refusal that lasts a moment only (too many requests at once) then costs its task a quarter of an hour,
  where it was started again at once.
- **A task that waits for an account goes back to one that refused it.** A task's runner kept the accounts that
  had refused an attempt out of its choice for as long as it lived. With `capacity_wait_s` set, a task that had
  been refused on every account waited the whole time and was then set aside, also where an account was free
  again long before. A runner that waits now goes back to such an account when the refusal is over. An attempt
  that is refused again before it did anything does not start the time over; one that worked before it met a
  limit does. To an account where its attempt had worked and was then refused with no window named, a runner
  goes back once and no more: kfk cannot tell that from an agent whose output only reads like a refusal, and such
  attempts are not counted. Where that leaves no account to go back to, the task is set aside at once. A runner
  that does not wait tries each account once, as before. A task that is set aside now names an account that has
  room and that only its own refusal kept its runner from (`slot 3 refused its last attempt for a limit; run it
  again`), and a task that waits names the one its runner tries again first; both said `no account has headroom`
  of every case.
- A runner that was started before the upgrade is still the earlier kfk and goes on as before until its task
  ends; `kfk down --finish` and then `kfk up` puts every runner on the installed kfk.
