- **kfk says when no account of the pool is on.** All new work then runs on the login that Claude Code has saved, which
  is easy to miss and may be another account. `kfk off` and `kfk rm` say so when they take the last account out of the
  choice, `kfk accounts` and the Accounts page while it lasts, and `kfk accounts` then lists that login as well.
- **`kfk accounts` and the Accounts page show the kind of each account** (`sub`: a subscription). In `kfk accounts` it
  is a new column after `state`: a script that counts columns has one more. kfk also knows accounts on an API key of
  the Claude Console, which no command adds yet. It starts nothing on one, asks it nothing, and hands its key to no
  command, and a slot does not change its kind.
