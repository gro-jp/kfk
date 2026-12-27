- **A refused credential is known by what Claude Code reports, not only by its words.** kfk told a refused
  token from any other failure by words in what the session said ("401", "access token is invalid"). A refused
  API key says "Invalid API key", and a session with nothing to sign in with says "Not logged in · Please run
  /login": neither was known, so the attempt counted as a failure of the task, the next one went a rung up the
  task's ladder, and after `max_attempts` the task was set aside as failed though nothing was wrong with the
  work. Claude Code also reports what kind of error a request ended on, and kfk reads that now. A credential
  that the server refused ends the attempt as `limit`, as a refused token did before: it does not count, the
  account is kept out of the choice for an hour, and the work goes on on another account that is on and has
  room ([Troubleshooting](docs/troubleshooting.md#accounts)).
- **With no pool, a Claude Code that is not signed in is tried once, and the task says what to do.** The one
  account is then the login Claude Code has, which kfk gives no token: a session that finds nothing there to sign
  in with means that login is missing. The task is set aside with
  `the saved login refused its last attempt at sign-in; its owner signs in (claude, then /login), then run it
  again`, where it failed after three attempts before. kfk starts its agents without `ANTHROPIC_API_KEY`, so a
  Claude Code that is signed in by that variable alone is not signed in for them.
- **Only a refusal of the account's own token is held against the account.** Where kfk handed a session a token
  and no request was sent (Claude Code says `no_credential`: a mode that takes no token from its environment,
  as `--bare` among `agent_flags`), nobody refused the token. And where the session had a key of its own (an
  `apiKeyHelper` in the settings it reads, which Claude Code puts before the token), it was that key the server
  refused. In both the account is not kept out, the attempt is judged like any other, and its note says what
  happened.
- `kfk check` says `REJECTED` for a login that is not signed in, where it said "call failed (not an auth
  error)", and gives Claude Code's own words, which name what to do: `slot login: REJECTED (Not logged in ·
  Please run /login)`. `kfk auth` reads the same.
- Measured with Claude Code 2.1.358 and made-up credentials; the recordings are among the tests.
