- **Agents can run on an API key when no subscription has room: `kfk on <slot> --usd <dollars>`.** A key of the Claude
  Console that you entered (`kfk auth --api-key`) stays off until you turn it on with an amount. From then on a task that
  every subscription is too full for, or has refused, goes to the key instead of waiting, and so does the work of a
  subscription whose sign-in is refused or gone; nodes never do. Claude Code ends one agent at 10 dollars by its own
  estimate (the setting `key_run_usd`), kfk sets as much aside for each that is at work, and turns the key off once the
  amount is used. An estimate is no bill: **set a spend limit in the Console, which is the one that holds**. Only you
  can turn a key on, in a terminal of your own; anyone can turn it off.
- `kfk accounts`, `kfk status` and the Accounts page say what is used of the amount, or why kfk turned a key off. A task
  that finds no account says so too.
- After an upgrade, a runner that is still at work from v0.0.49 or earlier does not use a key; one from a later kfk does, as
  soon as the key is on. Before you go back to an earlier kfk, turn the key off.
