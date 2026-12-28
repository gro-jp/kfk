# Accounts

kfk runs on the one login Claude Code has, and needs no more. A pool of accounts is an option on top of that, for
accounts that are your own. With a pool, every agent is put on the account with the most headroom, and every node
(cos, an orchestrator) on the account that suits it best by what each account says when kfk asks it. A node keeps
its account while that has room, and is moved to another before it hits a limit.

Whether you may use several accounts in this way is decided by the terms that apply to them, not by kfk: read
them before you add an account. A provider can suspend or close an account that is used against its terms, and
may do so without notice. Two more things to know before you decide: an attempt that meets a usage limit is
repeated on another account ([Limits in mid-flight](#limits-in-mid-flight)), and kfk asks every account how full
it is, with one small request each, also while the account is idle ([How usage is learned](#how-usage-is-learned)).

## No pool

Add nothing, and everything runs on the login Claude Code already has (`claude` → `/login`). kfk calls this the
slot `login`. It still tracks that login's usage windows and shows them in `kfk accounts`.

That login is then the only account, and kfk holds no work back from it on its own reading of how full it is: an
agent is started, and finds out. One that is refused there for a limit is not started again at once. Its task
leaves the login alone until the refusal is over, is set aside (`blocked`) with that time, or waits for it if you
set `capacity_wait_s` ([Limits in mid-flight](#limits-in-mid-flight)). The same holds while every account of the
pool is off, unless [an API key is on](#what-agents-may-spend-on-it): then the task goes there, and costs money.

So with `capacity_wait_s` at its default (`0`), every task that is started while the login refuses is set aside
after one agent, and none of them is started again by itself when the refusal is over: `kfk run 7` starts one
again, or `kfk task reopen 7` and `kfk exec <stream>`. To run unattended on one login, set `capacity_wait_s`: to
`900` at least, and to as long as the limit you mean to sit out (`18000` is the whole of a five-hour window).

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
to put another account in its place, name the slot. A slot that is named is written whatever it holds
(only an API key is not written over):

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
to use it (an [API key](#an-api-key) that is kept there is not written over, also when you name it). And if another
`kfk auth` fills the chosen slot while you sign in, the account goes into the next free one: two accounts that are
added at the same time never end up in one slot.

Never run `/login` inside a fleet window: it would replace the login of that one session and confuse the accounting.

## An API key

kfk can also keep an account on an API key of the [Claude Console](https://platform.claude.com), which is billed by
use. Once you turn it on, with an amount, agents go to it **when no subscription has room**. No node ever runs on one,
and until you turn it on nothing does.

```sh
kfk auth --api-key        # or -K: into the next free slot
kfk auth --api-key 3      # into slot 3: a new one there, or another key in place of the one it holds
kfk on 3 --usd 20         # agents may run on it, up to 20 US dollars by an estimate
kfk off 3                 # no new agent runs on it
```

```
kfk: slot 3 is the next free one
kfk: an API key is billed by use, to the organization in the Claude Console that it belongs to. The spend limit that is set there is the one that holds.
kfk: no agent runs on it until you turn it on with an amount, and no node ever does. It is asked one small question now, and one at each kfk check 3 and kfk on 3, which are paid for.
the API key (it is not shown):
slot 3 = api-key, an API key, verified ok. It is off: no agent runs on it until you turn it on (kfk on 3 --usd 20)
```

- **Give the key a limit first.** In the Console, make a workspace with a spend limit and a key in it. That limit is
  the one that holds: kfk's own amount is counted by an estimate.
- kfk asks for the key and does not show it, or reads one line of standard input. A key is never a word of a command:
  it would stay in your shell's history, so kfk refuses it there.
- The key is tried with one small call on haiku. One that is refused, or that could not be tried, is not stored.
- One key goes into one slot, and a slot does not change its kind: a key does not take the place of an account that
  was signed in, nor the other way round.
- A key goes into a slot that is empty: not where something is kept that no account here uses, nor where a node or an
  agent still runs. kfk says which slots it passed over.
- The label of a new one is `api-key` unless `--label` gives another; a key that replaces one keeps the label of its
  slot. `kfk label` changes it.
- `kfk check 3` asks it again, for the price of one small call: `ok`, `REJECTED (...)` or `call failed (...)`. An
  organization without credit, or at the limit it has set, is a failed call: that says nothing of the key.
- Entering a key, asking it and turning it on are for you, in a terminal of your own. A node, an agent or a session of
  Claude Code is refused: what you enter there would be in its transcript, and what it asks or allows would be paid by
  you. Turning a key off is refused to nobody.
- `kfk rm 3` takes the account out and deletes the entry in the Keychain. It does not revoke the key: do that in the
  Console.

### What agents may spend on it

`kfk on 3 --usd 20` is your yes to paying for agents on that key. It asks the key once, and leaves things as they were
if that fails. From then on:

- **An agent goes to the key only where no subscription will do**: each that is on is at `agent_max_util` or above for
  the agent's model, has just refused this task, or cannot be used, because its sign-in was refused (it is left alone
  for an hour then) or it holds no token. So a subscription that has to be signed in again sends its work to the key:
  while a key is on, `kfk status` names one whose sign-in was refused. Once a subscription has room again, agents go
  back to it. With no subscription on, the login that Claude Code has saved goes first, and the key takes what that
  login refuses.
- **One agent costs up to 10 dollars at the most**, the setting [`key_run_usd`](configuration.md#accounts-and-limits):
  Claude Code ends its session there, and the attempt is judged by its check. As much of your amount is set aside for
  each agent while it is at work, and the next one starts once as much is free. So with 20 dollars two run at first,
  and one at a time once some of it is used. To keep more at work, give a larger amount, or set a smaller
  `key_run_usd`, which is for agents that start from then on. The last of the amount, where it is less, goes to one
  agent alone; an amount below that limit is for one agent at a time.
- **kfk turns the key off once your amount is used.** It counts what Claude Code gives as the cost at the end of a
  session, which is its own estimate at list price. An agent that was cut off before it gave one is counted by its
  tokens, at the price of the dearest model: mostly more than it cost, and less where its last steps were long.
- **It can come to more than the amount all the same**: an agent is ended after the step that reaches its limit, not
  before it, and an estimate is not a bill. The bill stands in the Console, and only the spend limit there holds.
- Given again, the amount begins anew. What is at work at that moment is not counted in the new one.
- A key that is refused, has no credit or is at a limit of its organization is turned off by kfk, with the reason. The
  task is not failed for it. After too many requests at once, a server that is busy or cannot be reached, or a Keychain
  that cannot be read, the key is left alone for 15 minutes for models of that family.
- Another key in the slot (`kfk auth --api-key 3`) starts without a yes.
- `kfk accounts` and `kfk status` say how it stands, for example: `on for agents when no subscription has room; $4.10
  of $20 used, by estimate; $10 set aside for 1 at work`. `kfk task show` says which attempts ran on a key, and `kfk
  report` how many did and what they cost.

The key is sent to the address that was in force when you said yes: the API of Anthropic, or the one that
`ANTHROPIC_BASE_URL` named in that terminal. Your `ANTHROPIC_CUSTOM_HEADERS` are not sent with it.

## The pool

```sh
kfk accounts        # or: kfk ls
```

```
slot  account          minted      state  kind  usage           resets     seen  seats  agents
0     a@example.com    2026-11-22  ok     sub   5h 12%, wk 33%  Sun 21:00  2m    cos    1
1     b@example.com    2026-11-22  ok     sub   wk 98%          Sat 23:00  31m   -      -
2     c@example.com    2026-11-22  ok     sub   wk FULL         Wed 00:00  23m   -      -
3     d@example.com    2026-11-22  off    sub   wk 4%           Mon 04:00  1h    -      -
```

| Column | Meaning |
| --- | --- |
| `state` | `ok`; `off` (you took it out of the choice); `NO TOKEN` (the Keychain entry is gone, or holds an API key where a token belongs: `kfk auth <slot>`). An account on an API key is `on` for agents, `off`, or `NO KEY` (it is on, and its Keychain entry is gone: `kfk auth --api-key <slot>`). |
| `kind` | `sub`: a subscription's token. `key`: [an API key](#an-api-key) of the Claude Console. |
| `usage` | Each live usage window: `5h` is the five-hour window, `wk` the weekly one; a window of one model family has the family beside it (`wk fable`). `FULL` means the server rejected a request. `blocked@fable FULL` is kfk's own mark: a request on fable was refused there and no window was named, or a node was at its limit there and the account gave no answer. Until it resets, no agent on that family goes to the account; an answer of the account about the family (`kfk check -m fable 2`) takes it off, and so does a new sign-in (`kfk auth 2`). |
| `resets` | When the fullest window resets. |
| `seen` | How long ago kfk last learned anything about this account (from a session, or an answer when it asked). |
| `seats`, `agents` | Which nodes and how many agents are on it now. |

## How usage is learned

kfk reads what the sessions say while they work, and it asks.

- Every agent's output stream carries rate-limit events with the utilisation and reset time of each window.
- Every node's status line carries the general windows of its account (`5h`, `wk`).
- Before kfk places a node it **asks** every account that is on and holds a token, with one small request on the
  node's model, and keeps what comes back. While nodes run, diwan asks again ([below](#while-nodes-run)).

A question is what tells kfk of a window that binds one model only. A request on fable reports a window of fable's
own beside the weekly one, shown as `wk fable`; when that window is full, Claude Code says "You've hit your Fable
limit", though the weekly window has room. No status line shows it, and `kfk check` asks on haiku, which does not
report it. kfk keeps such a window under the model's family and counts it only for requests on that family. The
Fable window is whatever Claude Code reports for requests on fable: kfk does not read anything into its name.

The question is the call that was measured with Claude Code 2.1.337:

```sh
claude -p "Reply with the single word OK." --model <model> --output-format stream-json --verbose \
  --system-prompt "Reply with one word." --tools "" --no-session-persistence
```

in a directory of its own, with the account's token and nothing else from kfk.

- **What it costs.** About 400 input tokens and a few output tokens on the node's model, on the account that is
  asked. When a node starts or is moved (`kfk up`, `kfk orch start`, a restart by diwan, `kfk swap`), every
  account is asked about the node's model family unless it answered less than `probe_fresh_s` (600 s) ago. While
  nodes run, diwan asks the account each node runs on every `probe_fresh_s`, and every other account every
  `probe_every_s` (1800 s). More for a node at its limit ([below](#limits-in-mid-flight)): when its screen first
  shows a limit, diwan asks the account it runs on at once, whatever that answered before. After that it asks it
  again `probe_fresh_s` after an answer that was served while the limit was on the screen, or served at
  `node_max_util` or above (a served request costs tokens); and a minute after any other answer: a refusal (which
  costs nothing), no answer, or one served below the limit on an account that a node's status line has put at the
  limit since. When the limit stays on the screen and the account has answered that it has room (the window has
  reset since), the question on the screen is one nobody has answered; diwan's log
  says what it asked. Answer the question on the screen, or restart the node, to end it. And every other account is
  asked for a node at its limit at once, and again at most every `probe_every_s` while it finds no place to go
  (never by itself when that is 0). An account that was not asked in time, or gave no answer, is asked again
  sooner, as any account is: one that was not asked, at once; one that gave no answer, once that is
  `probe_fresh_s` old.
- **What it starts.** A question to an account whose weekly window has reset starts its new window, as any request
  does. Asking idle accounts moves the start of their week. `kfk config probe_every_s 0` stops diwan from asking
  idle accounts by itself while nodes run; every start or move of a node still asks every account whose answer is
  older than `probe_fresh_s`, and so does a node at its limit: once, and again when a limit first shows on its
  screen; and every `probe_fresh_s` while an account has not said how it stands for it (it was not asked in time,
  or gave no answer).
- **How long it takes.** A question has 30 seconds to answer, 8 are asked at a time, and all the questions of one
  round have 60 seconds together. So `kfk up` never waits longer than that for them. A question that gets no
  answer says nothing of the account. An account whose turn did not come in those 60 seconds is not asked at all
  (`2 were not asked`); nothing is put on record for it, and it is asked the next time.
- **When kfk is stopped while it asks** (Ctrl-C on `kfk up`, `kfk diwan stop`), the questions it is asking are
  stopped with it. The small directory each question was given may stay behind in the temporary directory, as one
  of `kfk check` does.

`kfk check` makes one small call per account, on haiku, to see whether its token works:

```sh
kfk check          # every slot
kfk check 0,2
```

```
slot 0: ok
slot 2: REJECTED (mint again: kfk auth 2)
```

A slot that holds no token, or whose token cannot be read, is not asked, and the line says so. An account has 60 seconds
to answer. One that does not, or fails for a reason that is not its token, is `call failed (...)`, with the reason in the
brackets: that says nothing against the token.

`kfk check -m <model>` (`--model`) asks the way kfk asks before it places a node, and keeps the answer:

```sh
kfk check -m fable
```

```
slot 0: ok | wk 20%, wk fable 5%
slot 1: full for fable until Sat 18:00
slot 2: REJECTED (mint again: kfk auth 2)
slot 3: call failed (error: unknown option '--tools')
slot 4: not asked: it holds no token (kfk auth 4)
```

`not asked` also stands for a token store that cannot be read, and for a slot whose turn did not come in the 60
seconds that all the questions have together. Both exit 1 if any slot is not ok; with `-m`, a slot that is full or
was not asked is not ok. An account on [an API key](#an-api-key) is asked only by `kfk check <its slot>` alone, as each
question to it is paid for. Everywhere else it is left out, which counts as not ok only where you name its slot.

## How an account is chosen

Agents and nodes are chosen apart. An agent runs for minutes, and any account with room will do. A node runs for
hours, and moving it restarts it, so kfk asks first.

### For an agent

For every new agent kfk scores each account that is on:

```
score = worst live window utilisation (in %; 30 if nothing is known yet)
        + 3 for each agent running on it
        + 5 for each node sitting on it
```

The lowest score wins. Accounts at or above `agent_max_util` (97%) are skipped. Windows that only bind one model
family (for example the window of fable) count only for requests on that family.

The choice and the concurrency gate happen in one database transaction, so parallel runners never over-commit an
account.

Where no account that is on will do, an [API key](#what-agents-may-spend-on-it) that you turned on takes the agent, the
lowest slot first. It has no usage windows and no score.

### For a node

Whenever a node is started (`kfk up`, `kfk orch start`, a restart by diwan) or moved by kfk (`kfk swap <seat>`
without a slot, a move by diwan), kfk first asks every account about the node's model whose answer is older
than `probe_fresh_s` (600 s). A slot that you name is taken as it is.
Then it puts each account that is on and holds a token in a tier, best first. `node_max_util` is 95 by default,
which makes the line between tiers 2 and 3 80%.

| Tier | The account |
| --- | --- |
| 1 | answered, is below `node_max_util` − 15 for the node's model, and no other node is on it |
| 2 | the same, with other nodes on it |
| 3 | answered, and is within 15 points of `node_max_util` |
| 4 | has not answered lately; what was known of it before orders these, as for agents |
| 5 | answered, and is at `node_max_util` or refused the request: full |
| 6 | its token was refused: it needs a sign-in |

In tiers 1 to 3, fewer other nodes come first, then more room, then the sooner reset. Full accounts are ordered
by when they reset.

A node keeps the account it is on when that is in the best tier there is and the best is not clearly better:
less than 10 points more room, and not fewer other nodes on it. So a node that only has a little more room
elsewhere is not moved. An account that has not answered is kept while no account is known to have room. When
every account is full, the node goes to the one that resets first.

When no account answers at all (an older Claude Code that does not know the options of the call, a network that
is down), nothing is moved: a node keeps the account it is on, and a node without one gets one as before, by what
was known. kfk says why. When every account's token is refused, kfk says that (`every account's token was refused
(kfk auth <slot>: 0, 1)`): a sign-in is what is missing.

When the token store cannot be read (a locked Keychain), nothing is moved and no pin is taken off, and no node is
started: it would have no token, and would run on the saved login. An agent waits for its token for the same reason,
and its task says so. `kfk up` says so; start it again once the store can be read. diwan does not restart a node
then either, and says so in its log. A node whose window starts just as the store becomes unreadable waits there,
says why, and starts once the store can be read. With every account off, no token is read to place or start a node,
and nodes start on the saved login as before.

An account that holds no token (its entry in the Keychain is gone, or is an API key) gets no node. While none of the accounts that are on
holds one, no node is started at all, as while the store cannot be read: `kfk up` says `no account that is on holds a
token (kfk auth <slot>: 0, 1)`, and leaves the hold on. A node that is up goes on with the token it was started with;
its session is not replaced until a new one can start. Sign one in, or turn them all off (`kfk off`) to run on the saved login.

`kfk up` says what it asked, and where a node went when that is worth saying (it moved, or it is on an account that
is not known to have room):

```
kfk: asked 3 accounts about fable: 2 have room, 1 is full
kfk: cos goes to slot 2 (wk 20%, wk fable 5%); it was on slot 0, which is full for fable until Sat 18:00
```

```
kfk: asked 3 accounts about fable: 3 gave no answer (error: unknown option '--tools')
kfk: no account answered about fable (error: unknown option '--tools'); cos stays on slot 0
```

```
kfk: every account is full for fable; cos stays on slot 1, the first to reset (Sat 18:00)
```

The saved login counts only while no account in the pool is on: a node on it is put on an account of the pool at its
next start once there is one that is on. `kfk off` and `kfk rm` say so when they take the last one, and `kfk accounts`
while it lasts: `no account in the pool is on: new work runs on the login that Claude Code has saved`.

## Limits in mid-flight

- **An agent hits a limit or an auth error.** The attempt is recorded as `limit` and does not count. The account is
  kept out of the choice (until the window the server named resets, while that window stands refused on record; 15
  minutes when it named none; an hour after an auth rejection, for requests of that model family), and the attempt
  is repeated on another account that is on and has room. The task's own runner tries each account once: it does not
  go back to one that refused it, whatever that account says meanwhile, before it has run out of accounts and waits
  for one (next), or before another attempt of the task has failed its check, or before the task would go to an [API
  key](#what-agents-may-spend-on-it). After any of these it goes back once the refusal is over. An auth error is the account's token refused by the server, and on the saved login also a Claude
  Code that is not signed in, or a key of its settings that was refused. A token that the agent's session did not
  read, a key of the session's own that was refused in its place, and a 403 from a firewall or a proxy are none, and
  are not held against the account ([Troubleshooting](troubleshooting.md#accounts)). An account of the pool that
  holds no token starts no agent: the attempt does not count, and the task goes to another account. Such an account
  is not kept out of the choice, so another task may be given it and find the same, until `kfk auth <slot>` signs it
  in or `kfk off <slot>` takes it out; the runner of a task that met it goes back to it as soon as it holds a token,
  and otherwise after 15 minutes, where it waits or another attempt of the task has failed its check since.
- **Every account is full**, and no [API key](#what-agents-may-spend-on-it) is on that could take the task. By default
  the task becomes `blocked` with the earliest reset time. Set
  `kfk config capacity_wait_s 14400` and the runner instead waits up to that many seconds for a window to reset,
  which is what you want for runs that last days. A runner that waits goes back to an account that refused its
  task when that refusal is over: at the reset the server named, or 15 minutes after the attempt where it named
  none (an hour after a refused sign-in) or the account says meanwhile that it has room. The time is for the
  whole wait: an attempt that is refused again before it did anything does not start it over; one that worked
  before it met a limit does. To an account where its attempt had worked and was then refused with no window
  named, a runner goes back once and no more. kfk cannot tell that from an agent whose output only reads like a
  refusal, and such attempts are not counted, so each account gets two. Where that leaves no account to go back
  to, the task becomes `blocked` at once.
- **The saved login refuses.** With [no pool](#no-pool) there is no other account to go to, and the login's
  windows keep no agent from it: only the task that was refused leaves it alone. That task becomes `blocked`, or
  waits, as above, and says so:
  `the saved login refused its last attempt for a limit; run it again from Sat 14:07`, or
  `waiting: ...; earliest retry Sat 14:07` while its runner waits for that time. Where the server named no window
  the time is 15 minutes on, so a `capacity_wait_s` below 900 ends before it. After a refused sign-in a task that
  is set aside names no time, which would mend nothing, but what does: `... at sign-in (Not logged in · Please run
  /login); its owner signs in (claude, then /login), then run it again`. `kfk run` on the task tries at once,
  whatever that time; other tasks are given the login all along, and find out by an agent of their own. (A task says
  the same of an account of the pool, `slot 3 refused its last attempt`, when that account has room again and only
  the task's own refusal keeps its runner away: a task that is set aside whatever the time, and without one when it
  is over; a task that waits while its runner goes back to that account at the time it names.)
- **A node's account reaches `node_max_util` (95%), or its screen shows a limit** ("You've hit your Fable limit"
  and the question after it). Its account is the one it runs on: that of its session, which is not the slot set
  for its next start (`kfk seat set`, `kfk swap -n`) until it starts there. diwan asks that account about the
  node's model, and moves the node when the account is at the limit after that. It asks always when the limit
  first shows on the screen; after that, when the answer it has is older than `probe_fresh_s` if it was served
  while the limit was on the screen, or served at `node_max_util` or above (a served request costs tokens), and
  older than a minute if it was anything else (a refusal costs nothing). The words on a screen are no proof:
  they move the node only when its account gives no answer. A limit counts only as Claude Code draws it, a line of
  its own, not where a node prints, writes or is sent the same words; and only while it is the last thing on the
  screen, or the question after it stands there, or Claude Code says below the input box that it waits for the reset
  (`⚠ Usage limit reached · limit resets 1:24pm`): a node that is resumed draws its old conversation again, an old
  limit included, and goes on below it. The node goes to an account that
  answered with room (tier 1 or 2) and is restarted there with `claude --resume`, so its session continues.
  When there is none (every other account is full, for one), it stays, and the question on its screen stays until
  you answer it (option 2 waits for the reset and goes on) or move it with `kfk swap <seat> <slot>`. Every account
  is asked for it at once. When every other account has said how it stands (it answered, or its token was
  refused) and none has room, they are asked for it again, and it is placed again, at most every `probe_every_s`
  (never by itself when that is 0), until it starts or moves, its account answers that it is below the limit, or a
  limit first shows on its screen again. An account that was not asked in time, or gave no answer, may have room:
  it is asked again as any account is (one that was not asked, the next round; one that gave no answer, once that
  is `probe_fresh_s` old), and the node goes there if it has. A node that runs on another account than the slot
  set for it goes where a start would put it now ([for a node](#for-a-node)): to that slot, if it is pinned there
  and the slot has room; diwan's log says so (`cos goes to slot 4, which was set for it; it ran on slot 2, which
  is full for fable until Sat 18:00`). One exception keeps what kfk did before: a node that shows a limit, when no
  account has answered about its model lately (an account whose token is refused does not count), goes to the
  account with the most headroom by what is on record, leaving out any whose token was refused lately. diwan's log
  says what it asked and why. At most three such restarts per node per hour. A limit that comes on the screen of a
  node that has had three is noted in words that say so (`kfk status`: `cos: its account hit a usage limit; diwan
  restarted it 3 times in the last hour, and does not move it before Sat 18:00`), and diwan asks its account as
  soon as it may move it again.
- **A node shows a limit, and its account gives no answer** (a Claude Code that is too old to be asked, no network).
  Then nothing else would keep other work off that account, and a node that left it could be sent back. When the limit
  is new on the screen, diwan marks the account as full for the family of the node's model (`blocked@fable` in
  `kfk accounts`), until the reset that the screen names, or for 15 minutes where it names none that can be read; its
  log says so (`slot 2 is left alone for fable until Sat 18:00: cos is at a limit there, and the account gave no
  answer`). The account's next answer about the family takes the mark off, and so does a new sign-in: where the limit was
  lifted early and the account cannot be asked, `kfk auth 2` opens it again.

### While nodes run

While a node is up, diwan asks in each round, after it has seen to every node:

- the account each running node runs on, when its answer for the node's model is older than `probe_fresh_s`
  (600 s);
- every other account that is on, about the models of the running nodes, when its answer is older than
  `probe_every_s` (1800 s; 0: never).

The oldest answers first: this sweep asks at most 8 accounts a round. A node at its limit has every account
asked besides, at once, and again at most every `probe_every_s` while every account has said how it stands and it
finds no place (never by itself when that is 0; [above](#limits-in-mid-flight)). What the sweep learns of the
account a node runs on is what moves that node when the account is full; what it learns of the others is used at
the next start or move of a node.

### What kfk does not do

- **It does not move a running node whose account has room**, however much more room another account has: a move
  restarts the node. Nodes move at their limit, when they start, and with `kfk swap`.
- It does not read anything into the names of the windows. It counts each one for the model family whose requests
  reported it.

## Managing

```sh
kfk off 1                 # never choose slot 1 for anything new; a node on it leaves it at its next start
kfk on 1
kfk label 1 you@example.com   # another label for slot 1 (a mistyped email); no new sign-in
kfk rm 1                  # remove from the pool and the Keychain; asks for "yes" (-y or --yes to skip)
kfk swap o1               # move orchestrator o1 to the best other account now; its session is kept
kfk swap cos 4            # move cos to slot 4, and pin it there
kfk swap o1 --no-restart  # or -n: only record it; takes effect at the node's next start
kfk seat ls               # which node is on which account
kfk seat set o2 3         # the same as swap --no-restart: o2 is pinned to slot 3
kfk seat auto o2          # take the pin off: kfk chooses o2's account again from its next start
kfk check -m fable        # ask every account how it stands for fable, now
```

A slot that you name (`kfk swap cos 4`, `kfk seat set cos 4`) **pins** the seat there. kfk leaves a pinned seat on
its account while that account has room for it or has not answered, and moves it when the account is full for the
node's model or its token is refused; then the pin is off. `kfk seat ls` and `kfk status` show a pinned seat's slot
as `4 pinned`. `kfk seat auto <seat>` takes the pin off, and so do `kfk swap <seat>` without a slot (when it moves
the node; when no other account will do, nothing changes) and `kfk rm` of the account. A slot that you name must
hold an account that is on, with its token. A seat whose slot is turned off later or loses its token is put on
another account as its node starts, and is pinned no longer. A node that runs is not moved when its pin is taken
off; kfk chooses again at its next start. A node that runs on another account than the slot you set for it
(`kfk seat set`, `kfk swap -n`) goes there at its next start, and also when diwan finds it at a limit where it
runs.

`kfk label` changes the label and nothing else. The token is not written again, the usage windows and the day of
the sign-in stay, and nodes on the account go on working:

```
slot 1 = you@example.com, was yuo@example.com
```

The label is kept in two places: the pool, and the Keychain entry of the token, where Keychain Access shows it as
the comment. Both are changed, the entry first: if the Keychain is locked, kfk says so and changes nothing. A node
that is running was given the label when it started (as `KFK_ACCOUNT`) and has the new one from its next start;
kfk names such nodes. To put another account into a slot, sign in instead: `kfk auth <slot>`.

Removing an account does not revoke its token; that token stays valid until it expires (an API key, until you revoke
it in the Claude Console). Nodes that were on the
removed slot are moved to another account, and are pinned no longer.

## Running something as an account

```sh
kfk as 2 claude                 # an interactive Claude Code session on slot 2
kfk as cos claude -p "hello"    # on whatever account cos is on
kfk as 0 claude --version
```

The first argument is the slot number of an account in the pool (`kfk accounts`) or a seat name; any other number
is refused. The command gets the account's token (`CLAUDE_CODE_OAUTH_TOKEN`)
and its slot (`KFK_SLOT`) in its environment and nothing else from kfk, so treat anything you run this way as
holding that account. (Run from a node, an agent or a session of Claude Code, it also gets `KFK_IN_SESSION=1`, by which
kfk knows not to give it [an API key](#an-api-key).) The Claude Code settings and keys of the shell you call it from (`CLAUDE_CODE_*`,
`ANTHROPIC_API_KEY`) are not passed on. A seat on the saved login gives the command no token: it runs on that login.
Everything after the name of the command is the command's own, options included, and its exit status is that of
`kfk as`.
