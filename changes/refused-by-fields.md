- **A refused credential is known by what Claude Code reports, not only by its words.** kfk told a refused
  token from any other failure by words in what the session said ("401", "access token is invalid"). A session
  that could not sign in at all says "Not logged in · Please run /login", and a refused API key says "Invalid API
  key": neither was known, so the attempt counted as a failure of the task, the next one went a rung up the
  task's ladder, and after `max_attempts` the task was set aside as failed though nothing was wrong with the
  work. Claude Code also reports what kind of error a request ended on, and kfk reads that now: such an attempt
  ends as `limit`, does not count, the account is kept out of the choice for an hour, and the work goes on on
  another account, as for a refused token before ([Troubleshooting](docs/troubleshooting.md#accounts)).
  `kfk check` and `kfk auth` read the same, so a login that is not signed in is `REJECTED` and no longer "call
  failed (not an auth error)", and for the login Claude Code has the line names its own sign-in in place of
  `kfk auth -1`. Measured with Claude Code 2.1.358 and made-up credentials; the recordings are among the tests.
