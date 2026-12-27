- **kfk says which agent runs were on an API key, and what they cost.** `kfk status` and `kfk task show` name the account as
  `3 (API key)`, and the web (the Agents page, and the pages of a task and of an attempt) as `3 · API key`; `kfk report`
  gives the number of such runs and their cost, by Claude Code's estimate at list price. No agent runs on a key yet: that
  comes with a later release. Until then only `--json` looks different: each attempt there now has `kind` (`sub`, `key` or
  null: the kind of its account, not of the ticket) and `src` (where Claude Code said its session had its key from, or
  null).
