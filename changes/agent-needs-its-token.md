
- **An agent runs only with the token of its account.** Where the token of an account of the pool could not be read
  as an agent was started (a Keychain that had locked itself, or an entry that was gone), the agent was started
  all the same, with no token, and ran on the login Claude Code has: outside the choice of accounts, and on record
  as the account's. Now none is started without it. While the token store cannot be read the attempt waits, as a
  node does: its task says `waiting: the token store cannot be read (...)`, and it goes on by itself once the store
  can be read ([Troubleshooting](docs/troubleshooting.md#accounts)). An account that holds no token is kept out of the
  choice for an hour, like one whose sign-in was refused, and the work goes on on another; the note of the attempt
  says `auth rejected on this account (it holds no token)`, and `kfk auth <slot>` puts that right. With no account
  in the pool, or with all of them off, agents run on the saved login as before.
