
- **A refused credential is known by what Claude Code reports, not only by its words.** kfk told a refused
  token from any other failure by words in what the session said ("401", "access token is invalid"). A refused
  API key says "Invalid API key", and a session with nothing to sign in with says "Not logged in · Please run
  /login": neither was known, so the attempt counted as a failure of the task, the next one went a rung up the
  task's ladder, and after `max_attempts` the task was set aside as failed though nothing was wrong with the
  work. Claude Code also reports what kind of error a request ended on, and kfk reads that now, also for an
  account whose plan or organization does not allow its sign-in. Such an attempt ends as `limit`, as a refused
  token did before: it does not count, the account is kept out of the choice for an hour, and the work goes on on
  another account that is on and has room ([Troubleshooting](docs/troubleshooting.md#accounts)). A "401" in the
  output of an agent that was cut off at its work is no longer taken for a refusal.
- **The task and the attempt say what was refused and what mends it.** The attempt's note carries Claude Code's own
  words, `auth rejected on this account (Not logged in · Please run /login); moved to another`. With no pool the
  task is tried once and set aside with `the saved login refused its last attempt at sign-in (Not logged in ·
  Please run /login); its owner signs in (claude, then /login), then run it again`, where it failed after three
  attempts before. A task that finds no account names those of the pool that wait for their owner: `no account
  has headroom for opus; earliest reset Sat 14:07; slot 3 was refused at sign-in, which its owner mends`.
- **A refusal that Claude Code says is another's is not held against the account.** Where kfk handed a session a token and no request was
  sent (a mode that takes no token from its environment, as `--bare` among `agent_flags`), nobody refused the
  token. Where the session had a key of its own (an `apiKeyHelper` in the settings it reads, which Claude Code puts
  before the token), it was that key the server refused. Where the account's token could not be read, the agent
  ran on the login Claude Code has. And a 403 from a firewall, a proxy or a network that is not served says
  nothing of any account. In all of them the attempt is judged like any other; of the first three its note says
  what happened.
- `kfk check` says `REJECTED` for a login that is not signed in, where it said "call failed (not an auth
  error)", and gives Claude Code's own words: `slot login: REJECTED (Not logged in · Please run /login)`. It no
  longer asks the saved login in place of an account whose token is not there or cannot be read. `kfk auth` stores
  no token that the server refused, in whatever words. For an account whose plan or organization does not allow its
  sign-in neither asks for a new one, which would be refused as well.
- With no pool, a runner that was started by v0.0.41 or earlier starts such an attempt over and over until its
  owner signs in: `kfk down --finish` and then `kfk up` puts every runner on the installed kfk.
- Measured with Claude Code 2.1.358 and made-up credentials; the recordings are among the tests. The 403s and the
  account whose plan does not allow its sign-in go by Claude Code's own description of its fields.
