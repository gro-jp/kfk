- **An agent runs only with the token of its account.** Where the token of an account of the pool could not be read
  as an agent was started (a Keychain that had locked itself, or an entry that was gone), the agent was started all
  the same, with no token, and ran on the login Claude Code has: outside the choice of accounts, and on record as
  the account's. Now none is started without it. While the token store cannot be read the task waits: it says
  `waiting: the token store cannot be read (...)`, holds no agent's place, and goes on by itself within a minute of
  the store being readable again (where macOS puts up its password dialog, all this from when that is answered)
  ([Troubleshooting](docs/troubleshooting.md#accounts)). An account that holds no token is left for another, without
  counting the attempt, whose note says `auth rejected on this account (it holds no token)`; `kfk auth <slot>` puts
  that right. With no account in the pool, or with all of them off, agents run on the saved login as before.
- A task whose runner was started before the upgrade is set aside instead of waiting: `kfk could not run it: the
  token store cannot be read (...)`.
