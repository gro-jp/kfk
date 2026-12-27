- **A node, too, runs only with the token of its account.** Where an account had no token (its entry in the Keychain was
  gone), cos or an orchestrator could be started on it all the same, and ran on the login Claude Code has, on record
  as that account's. Now such an account gets no node, and another that holds a token does, also one that is nearly
  full. While none of the accounts that are on holds one, `kfk up` starts no node and no loop and leaves the hold of
  `kfk down` on, `kfk orch start` is refused, and diwan restarts no node that is gone; each says `no account that is on
  holds a token (kfk auth <slot>: 0, 1)`. With every account off, or none in the pool, nodes start on the saved login as
  before.
- **A node that works is not ended for a session that cannot start.** While the token store cannot be read (a Keychain
  that has locked itself), or no account that is on holds a token, a node whose session was due for a new one was
  stopped, and waited in its window. Now it goes on with the session it has, diwan's log says why, and the new one
  comes once it can start; `kfk fresh <seat> --now` is refused meanwhile. A node whose hand-off is more than ten
  minutes old when a turn begins in it is asked for a new one, so that the next session is not given an old one.
- **A node at its usage limit looks for a place again as soon as an account is signed in or turned on** (`kfk auth`,
  `kfk on`). It waited for up to half an hour (`probe_every_s`).
- `every account's token was refused` no longer names one command for several slots: `kfk auth 0,1` puts one account
  into both.
