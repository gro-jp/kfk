# Accounts

kfk can run on a single Claude login or on a pool of accounts. With a pool, every agent, and every session that has
no account it can use, is put on the account with the most headroom. A long-lived session keeps its account, and is
moved to another before it hits a limit.

Make sure the way you use several accounts is allowed by the terms that apply to them. kfk does not decide that
for you.

## No pool

Add nothing, and everything runs on the login Claude Code already has (`claude` → `/login`). kfk calls this the
slot `login`. It still tracks that login's usage windows and shows them in `kfk accounts`.

## Adding an account

```sh
kfk auth
```

1. kfk takes the next free slot: the lowest number that holds no account, so 0 for the first.
2. It runs `claude setup-token`. A browser opens: sign in as the account you want to add. Do not resize the
   terminal window while it runs.
3. kfk reads the token back, checks its shape and makes one small call with it to prove it works.
4. It asks for a label; type the account's email. (kfk cannot read it from the token: see
   [the FAQ](faq.md#why-does-kfk-auth-ask-for-the-accounts-email).) A label that was mistyped is put right
   afterwards with [`kfk label`](#managing).
5. The token is stored in the macOS Keychain (service `kfk`, account `slot0`). It is never written to the kfk
   database, and it is never passed on a command line.

```
kfk: slot 0 is the next free one
...
slot(s) 0 = you@example.com, verified ok
```

Slots are numbers from 0 to 99. Run `kfk auth` once for each account you have; each goes into the next free slot,
and a slot that `kfk rm` emptied is filled again before the pool grows.

To sign in again an account that is already in the pool (its token was rejected, or its Keychain entry is gone), or
to put another account in its place, name the slot. A slot that is named is written whatever it holds:

```sh
kfk auth 2
```

```
account label (its email) [you@example.com]:
```

The label the slot holds is on offer: press Enter to keep it, or type the other account's email.

Other ways in:

```sh
kfk auth --paste                         # paste a token you already minted with `claude setup-token`
kfk auth --label you@example.com         # skip the label question
kfk auth 4,5                             # the same account in two slots (rarely useful)
kfk auth --from-log <file>               # retry from a kept sign-in transcript (kfk prints this when needed)
```

Each of these takes a slot as well (`kfk auth 3 --paste`), and without one the next free slot. Each option has a
letter too: `-p` is `--paste`, `-l` is `--label`, `-f` is `--from-log` (`kfk auth 3 -p`).

A slot is free only if it holds nothing at all. One that has no account here and a token in the Keychain all the
same (another data home's, or what a data home you deleted left there) is passed over, and kfk says which; name it
to use it. And if another `kfk auth` fills the chosen slot while you sign in, the account goes into the next free
one: two accounts that are added at the same time never end up in one slot.

Never run `/login` inside a fleet window: it would replace the login of that one session and confuse the accounting.

## The pool

```sh
kfk accounts        # or: kfk ls
```

```
slot  account          minted      state  usage           resets     seen  seats  agents
0     a@example.com    2026-11-22  ok     5h 12%, wk 33%  Sun 21:00  2m    cos    1
1     b@example.com    2026-11-22  ok     wk 98%          Sat 23:00  31m   -      -
2     c@example.com    2026-11-22  ok     wk FULL         Wed 00:00  23m   -      -
3     d@example.com    2026-11-22  off    wk 4%           Mon 04:00  1h    -      -
```

| Column | Meaning |
| --- | --- |
| `state` | `ok`; `off` (you took it out of the choice); `NO TOKEN` (the Keychain entry is gone: `kfk auth <slot>`). |
| `usage` | Each live usage window: `5h` is the five-hour window, `wk` the weekly one; others are per-model. `FULL` means the server rejected a request. |
| `resets` | When the fullest window resets. |
| `seen` | How long ago kfk last learned anything about this account. |
| `seats`, `agents` | Which nodes and how many agents are on it now. |

## How usage is learned

kfk never polls. It reads what the sessions say while they work:

- every agent's output stream carries rate-limit events with the utilisation and reset time of each window;
- every node's status line carries the same for its account.

So an account that has not been used recently shows what was true when it last ran. `kfk check` makes one small call
per account to refresh:

```sh
kfk check          # every slot
kfk check 0,2
```

```
slot 0: ok
slot 2: REJECTED (mint again: kfk auth 2)
```

It exits 1 if any slot is not ok.

## How an account is chosen

For every new agent, every orchestrator that `kfk orch start` starts, and a node that starts without an account it
can use (none yet, one that is off or holds no token, or the saved login while the pool holds an account), kfk
scores each account that is on and has a token:

```
score = worst live window utilisation (in %; 30 if nothing is known yet)
        + 3 for each agent running on it
        + 5 for each node sitting on it
```

The lowest score wins. Accounts at or above the limit are skipped: `agent_max_util` (97%) for agents,
`node_max_util` (95%) for nodes. Windows that only bind one model family (for example a weekly limit on one model)
count only for requests on that family.

A node that starts again (`kfk up`, or a restart by diwan) keeps the account it is on while that holds a token and
is not off, whatever another account's score; diwan moves it when the account reaches `node_max_util`
([below](#limits-in-mid-flight)). The saved login counts only while the pool is empty: a node on it is put on an
account of the pool at its next start once there is one, and stays on the saved login only while every account in
the pool is off.

The choice and the concurrency gate happen in one database transaction, so parallel runners never over-commit an
account.

## Limits in mid-flight

- **An agent hits a limit or an auth error.** The attempt is recorded as `limit` and does not count. The account is
  kept out of the choice (until the window the server named resets; 15 minutes when it named none; an hour after an
  auth rejection), and the attempt is repeated on another account.
- **Every account is full.** By default the task becomes `blocked` with the earliest reset time. Set
  `kfk config capacity_wait_s 14400` and the runner instead waits up to that many seconds for a window to reset,
  which is what you want for runs that last days.
- **A node's account passes 95%.** diwan moves the node to another account and restarts it with
  `claude --resume`, so its conversation continues. At most three such restarts per node per hour.

## Managing

```sh
kfk off 1                 # never choose slot 1 for anything new; a node on it leaves it at its next start
kfk on 1
kfk label 1 you@example.com   # another label for slot 1 (a mistyped email); no new sign-in
kfk rm 1                  # remove from the pool and the Keychain; asks for "yes" (-y or --yes to skip)
kfk swap o1               # move orchestrator o1 to the best other account now; its session is kept
kfk swap cos 4            # move cos to slot 4
kfk swap o1 --no-restart  # or -n: only record it; takes effect at the node's next start
kfk seat ls               # which node is on which account
kfk seat set o2 3         # the same as swap --no-restart
```

`kfk label` changes the label and nothing else. The token is not written again, the usage windows and the day of
the sign-in stay, and nodes on the account go on working:

```
slot 1 = you@example.com, was yuo@example.com
```

The label is kept in two places: the pool, and the Keychain entry of the token, where Keychain Access shows it as
the comment. Both are changed, the entry first: if the Keychain is locked, kfk says so and changes nothing. A node
that is running was given the label when it started (as `KFK_ACCOUNT`) and has the new one from its next start;
kfk names such nodes. To put another account into a slot, sign in instead: `kfk auth <slot>`.

Removing an account does not revoke its token; that token stays valid until it expires. Nodes that were on the
removed slot are moved to another account.

## Running something as an account

```sh
kfk as 2 claude                 # an interactive Claude Code session on slot 2
kfk as cos claude -p "hello"    # on whatever account cos is on
kfk as 0 claude --version
```

The first argument is a slot number or a seat name. The command gets the account's token (`CLAUDE_CODE_OAUTH_TOKEN`)
and its slot (`KFK_SLOT`) in its environment and nothing else from kfk, so treat anything you run this way as
holding that account. The Claude Code settings and keys of the shell you call it from (`CLAUDE_CODE_*`,
`ANTHROPIC_API_KEY`) are not passed on. A seat on the saved login gives the command no token: it runs on that login.
Everything after the name of the command is the command's own, options included, and its exit status is that of
`kfk as`.
