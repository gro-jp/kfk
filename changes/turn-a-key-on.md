- **Agents can run on an API key when no subscription has room: `kfk on <slot> --usd <dollars>`.** A key of the Claude
  Console that you entered (`kfk auth --api-key`) stays off until you turn it on with an amount. From then on a task that
  every subscription is too full for, or has refused, goes to the key instead of waiting; nodes never do. kfk counts what
  agents cost by Claude Code's own estimate and turns the key off at the amount. Agents at work then go on to their end,
  so it can come to more: **set a spend limit in the Console, which is the one that holds**. Only you can turn a key on,
  in a terminal of your own; anyone can turn it off.
- `kfk accounts`, `kfk status` and the Accounts page say what is used of the amount, or why kfk turned a key off. A task
  that finds no account says so too.
- After an upgrade, a runner that is still at work from the kfk before does not use a key. Before you go back to an earlier
  kfk, turn the key off.
