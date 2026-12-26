- **`kfk as <number>` runs a command only on an account of the pool.** It took any number for which something
  was kept beside the tokens, and gave the command what was there as the account's token. The Slack webhook of
  `kfk notify slack` is kept there under a number of its own, so `kfk as` with that number put the webhook into
  the environment of whatever command it was given. A number that is no account of the pool is now refused, and
  nothing is run ([Accounts](docs/accounts.md#running-something-as-an-account)).
