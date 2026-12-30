# diwan

diwan (Arabic: the register, and the office that keeps it) is kfk's base layer. It contains no LLM, and the only
model calls it makes are the small questions that ask an account how full it is ([accounts](accounts.md#how-usage-is-learned)). Everything it does is a rule you can read in [`crates/kfk-diwan`](../crates/kfk-diwan).

It has two parts:

- **library code** that every `kfk` command uses to start, stop and move nodes;
- **a background process** that runs one *round* every `diwan_every` seconds (default 30).

```sh
kfk diwan           # is it running, and what it did recently
kfk diwan start
kfk diwan stop
kfk diwan once      # one round now, in the foreground, and what it did; no copy into the log archive
```

`kfk up` starts it and `kfk down` stops it, before the nodes: a round in between would start a node again that is being stopped. Its log is `<data home>/log/diwan.log`.

## What a round does

1. **Recover what dead runners left.** A task marked `running` whose runner process is gone goes back to `todo`
   and the attempt it was on is not counted; the agent or check that attempt left running is stopped; then the
   attempt is marked `lost`. In that order: until its agent is gone the attempt stays `running`, and nothing else
   begins on the task. An attempt whose runner is gone is ended the same way wherever its task stands by now
   (dropped, closed by hand), so it stops counting against `max_agents`. `kfk status`, `kfk wait`, `kfk run` and
   `kfk exec` do the same whenever they come across a dead runner, and so does a runner that waits for a free
   place, so nothing waits for diwan's next round (and each of them can take up to ten seconds over it, when an
   agent has to be made to stop).

   A runner is known by its process id **and when it started**: an id alone is given out again by the system,
   and the pair is not. So a runner whose id has gone to another process counts as dead (and so does one whose
   id is another user's process by now). The agent or check it left is stopped with its process group and with
   everything it has started: asked, given five seconds, and then made to, where it is the very process that
   was recorded (see [what an attempt leaves running](architecture.md#what-an-attempt-leaves-running)).

   Each runner that dies is a death counted against its task, whoever notices it. Three of them with no verdict
   in between, however far apart (a reboot counts, and so does a kill from outside), and `kfk exec` stops starting
   the task and sets it `blocked`; `kfk task reopen` starts the count again. A keeper from before v0.0.8 neither
   counts nor knows the start times: after an upgrade, restart it (`kfk diwan stop; kfk diwan start`).

2. For each node that should be up:

   | It sees | It does |
   | --- | --- |
   | The process is gone, with the tmux window or without it | Starts the node again on the account that suits it then ([how](accounts.md#for-a-node)); the line it logs says so when that is another account. The node takes its session up again (`claude --resume <session>`) while that is small; one whose session has grown, or had handed over, starts with a new one and picks its work up from `kfk brief` ([Sessions](sessions.md)), and the line says so (`restarted o2 (dead), with a new session (its context had reached 131k)`). No more than 3 restarts per node per hour (this one, and a move at a limit below, count together); the third restart of a node that is gone starts a new session in any case: the old one may be what keeps failing. A limit that comes on the screen of a node that has had 3 is noted in words that say so (`its account hit a usage limit; diwan restarted it 3 times in the last hour, and does not move it before <time>`), and its account is asked as soon as diwan may move it again. A node gets 20 seconds to come up before it can be judged dead. While the token store cannot be read (a locked Keychain), or no account that is on holds a token, it does not start the node (it would have none) and logs that each round; that uses up none of the 3. Neither does a start that tmux refuses: the round logs what tmux said (`o2: tmux could not start o2: ...`), goes on with the other nodes, and a later one tries again. |
   | tmux shows no window of the node, and its process is alive (known by its id **and when it started**) | Leaves it as it is: it is at work where diwan does not see it, and started a second time, two would work on one session. It says so once in its log, and notes it on the node; `kfk status` shows the node as `unknown` ([what to do](troubleshooting.md)). A Claude Code that did not end when its window was closed is in no tmux at all (the `kfk _node` that ran it is gone): the next round ends it, and a later one starts the node again. |
   | An orchestrator has owned no open task for `orch_idle_s` (30 minutes) | Stops it. cos starts a new one when work arrives. |
   | A node's turn has ended with its hand-off asked for, or its session was compacted `node_compactions` (3) times in one turn | Starts the node again with a new session, which picks the work up from `kfk brief`, and records it (`renew o3: new session (its context had reached 123k)`). After a turn that ended it waits while someone is typing in the node's window, with `kfk attach` or in the web view (a key within the last three minutes), and it leaves a node in which a turn has begun since; a session that was compacted that often in one turn is replaced whoever is there. While the new session could not start (the token store cannot be read, or no account that is on holds a token), the node goes on with the one it has, and the log says so each round (`cos keeps its session for now (...): a new one cannot start: ...`). diwan asks no model for any of it: the node's Claude Code tells kfk of its turns through hooks ([Sessions](sessions.md)). |
   | The pane shows a dialog only the owner can answer (folder trust, first use of bypass-permissions mode, a sign-in prompt), or Claude Code says there that the sign-in was refused (`Please run /login`) and nothing has come after it | Records a note on the node. `kfk status` and the web view show it under "Needs you". diwan never answers such a dialog. The words of one that a node prints above its input box are no dialog. |
   | The node's account is at or above `node_max_util` (95%) of a usage window for its model, or the pane shows a limit message ("You've hit your Fable limit", "Stop and wait for limit to reset") | Asks the account the node runs on (that of its session, which is not a slot set for its next start) about the node's model, and goes on only when the account is at the limit after that; when the account gives no answer, the screen alone counts, as before. It asks always in the round that first sees the limit on the screen; after that, when its answer is older than `probe_fresh_s` if it was served while the limit was on the screen (a limit that stays on the screen of a node whose account has room is a question nobody has answered) or served at `node_max_util` or above, and older than a minute if it was anything else. A limit counts only as Claude Code draws it, a line of its own (`  ⎿  You've hit your Fable limit · resets Dec 9 at 6pm`), and only while it is the last thing on the screen (a command such as `/usage` below it changes nothing), or the question after it stands there, or Claude Code says below the input box that it waits for the reset (`⚠ Usage limit reached · limit resets 1:24pm`): a node that is resumed draws its old limit again, and goes on below it. The same words in the output of a tool, in what the node writes or is sent, or typed in its input box are no limit, and a node at work is at none. Asks every other account, picks one that answered with room (at least 15 points under the limit; tier 1 or 2 of [the choice](accounts.md#for-a-node)), and restarts the node on it with its session kept. None: the node stays, and so does the question on its screen, until it is answered (but for a node moved on its screen when no account has answered about its model lately, which goes where it went before: to the account with the most headroom by what is on record, leaving out one whose token was refused lately). When every other account has said how it stands (it answered, or its token was refused) and none has room, every account is asked for it again at most every `probe_every_s` (never by itself when that is `0`), until it starts or moves, its account answers that it is below the limit, or a limit first shows on its screen again; an account that was not asked in time, or gave no answer, is asked again as any is, and may take the node. A node that runs on another account than the slot set for its next start (`kfk seat set`, `kfk swap -n`) goes where a start would put it now: to that slot when it is pinned there and the slot has room. What it asked is logged, also when the node stays; a move is recorded as a `rotate` event. An account that gave no answer when the limit was new on the screen is [marked as full](accounts.md#limits-in-mid-flight) for the model's family until the reset the screen names. |

   Where tmux gives no answer within 10 seconds (its server hangs), or cannot be run, the round looks at no node: it
   starts, moves and renews none, says so in its log (`tmux did not answer within 10s: the nodes were not looked at`),
   and goes on with the steps that need no tmux. The question that got no answer goes on waiting, and diwan sends no
   other while it does (for ten minutes at most, then a new one). A tmux that hangs while it opens a window has been
   given that order and carries it out once it goes on: after 30 seconds the node counts as one that starts, and it is
   not started again, nor in the first 20 seconds after tmux answers.

3. **Ask the accounts**, while a node is up: the account each running node runs on when its answer for the node's
   model is older than `probe_fresh_s` (600 s), and every other account that is on, about the models of the
   running nodes, when its answer is older than `probe_every_s` (1800 s; `0`: never). The oldest first, at most 8
   accounts in a round, each for at most 30 seconds. (A node at its limit has every account asked besides, in
   step 2: at once, and again at most every `probe_every_s` while every account has said how it stands and it finds
   no place; never by itself when that is `0`.) This comes after every node has been seen to, so a round that asks
   never holds up a move. What it learns is used at the next start or move of a node.

4. **Account for node spend.** For every open node session it reads the lines its transcript gained since last
   round, and adds input, cache-write, cache-read and output tokens into hourly totals. This is what `kfk report`
   shows as "nodes".

5. **Start the day's tidy**, where the setting `tidy` is `on` and no tidy began within the last 24 hours: a process
   of its own (`kfk tidy --yes`), which the round does not wait for ([Tidying](#tidying)).

6. **Archive logs.** After each round, if the log archive is set up, the process copies new transcript lines into
   PostgreSQL. That is the background process's step, not the round's: `kfk diwan once` does not do it, and
   `kfk logs sync` does it by hand.

A round with nothing to do costs a few SQLite reads and one `tmux capture-pane` per live node. A round that asks
costs one small request (about 400 input tokens) per account it asks.

## Starting a node

Whoever starts a node (`kfk up`, `kfk orch start`, a restart, a move to another account), the steps are the same:

1. **Choose the account**: ask every account about the node's model whose answer is older than `probe_fresh_s`,
   then keep the account the node is on while that has room, or put it on the one that suits it best
   ([how](accounts.md#for-a-node)). When no account answers, the node keeps the account it is on. The process in
   the window (`kfk _node`) only gives a node without an account it can use the one with the most headroom (and
   takes its pin off). While the token store cannot be read, or no account that is on holds a token, no node is
   started.
2. **Open a tmux window** named after the seat, in the default directory (`project_dir`), running
   `kfk _node <seat>`.
3. Inside it, kfk starts `claude` with:
   - the model and effort of the seat;
   - the role prompt (`roles/cos.md` or `roles/orch.md`) appended to the system prompt;
   - a settings file that installs kfk's status line, lets the session receive messages from other sessions, and
     has Claude Code tell kfk of each turn that begins and ends, each tool call that ended and each compaction
     (`kfk _hook <event>`; [Sessions](sessions.md));
   - `--resume <id>` and a one-line "you were restarted" prompt for a session that is taken up again; or
     `--session-id <new id>` for a new one, with a first prompt that tells it to run `kfk brief` when it takes over
     from a session that was replaced;
   - a clean environment: nothing from the caller's Claude session, the account's token, and
     `CLAUDE_CODE_AUTO_COMPACT_WINDOW` set to the node's compaction size.

## The status line

Each node's status line is `kfk _statusline`. Claude Code calls it with a JSON description of the session after
each turn. kfk uses it to:

- store the account's usage windows;
- store the node's current context size;
- print a short line: `cos | Fable 5.2 | ctx 51k | wk 12%`.

This is how kfk knows usage and context size without spending a token.

## Orchestrators on demand

There is no standing pool of orchestrators. cos runs:

```sh
kfk orch start --model sonnet --effort high    # or: kfk orch start -m sonnet -e high
```

kfk takes the lowest name from `o1` on that no orchestrator has had and, once every name up to the limit has been
used, the lowest that is stopped. It gives it a fresh session and the account that suits it best, after asking the
accounts about its model, starts it, and prints the name. The limit is `max_orchestrators` (7): the names are `o1` to
`o7`, and none is started while each of them is up. An orchestrator that finishes its work is stopped by diwan after
the idle time, or by hand:

```sh
kfk orch ls           # every seat and its account, cos included, as kfk seat ls
kfk orch stop o2      # refused while it still owns open tasks
```

## Notices

When the fleet as a whole is in trouble, nobody in it can tell you: cos cannot say that cos is down. diwan can say
it to a Slack webhook of yours, one line per trouble. It is off until you turn it on:

```sh
kfk notify slack      # asks for the webhook without showing it, keeps it, and sends a line to try it
kfk notify            # whether notices are on, and the last five that were said
kfk notify test       # one line now
kfk notify off        # turns them off and forgets the webhook
```

What a round looks for:

| Trouble | What the line says |
| --- | --- |
| The tmux session is gone while nodes were to run, and nobody took the fleet down. | `kfk: the fleet is down: its tmux session is gone, and its nodes with it (cos, o1). kfk up starts them again.` |
| A node is at a usage limit, and diwan found no other account with room for it. | `kfk: at a usage limit, and no other account has room: cos, o3. kfk accounts says when one resets, or has to be signed in.` |
| A node that is to run is not up: it keeps exiting, or diwan could not start it. | `kfk: o2 is not running (dead), after 3 restart(s) within the hour. kfk status shows it; what was tried is in log/diwan.log of the data home.` |
| tmux gives no answer. | `kfk: tmux did not answer within 10s, so whether the nodes are up is not known (cos, o1). diwan starts and moves none of them until it does.` |
| tmux shows no window of nodes whose processes are alive, round after round. | `kfk: tmux shows no window of o2 (process 4711), whose process is alive; look whether this is the tmux the fleet is on (kfk config tmux_session, KFK_TMUX_SOCKET, PATH). diwan neither moves nor restarts what it does not see.` |
| A node waits for what only you can give: a trust dialog, bypass-permissions mode, a sign-in. | `kfk: cos cannot work: waiting for the owner: accept the folder trust dialog (kfk attach).` |

The rules, which call no model:

- A trouble is said once it has lasted `notice_after_s` (180 seconds), round after round, so a node that diwan
  starts again in its next round is not one. It is said once, however long it lasts. A trouble that a round no
  longer sees has ended (but not by a round that got no answer from tmux: it could not look), and so has one that no
  round looked at for ten minutes (diwan was not running): when it comes back it has to last again, and it is not said
  twice within an hour.
- A line names seats and what stands in the way. It never carries a ticket's title, spec, notes or result. Questions
  about tickets reach you through cos, as ever.
- Nothing is said while the fleet is held (`kfk down` is your doing), and nothing of a node that was stopped.
- What could not be sent is in diwan's log (`notice not sent: ...`, without the webhook) and is tried again five
  minutes later.

The webhook is a secret: whoever has it can post to your channel. kfk reads it from standard input (or asks for it
without echo), keeps it where it keeps the account tokens (the macOS Keychain, service `kfk`), and gives it to
`curl` on its standard input, so it is in no argument list, no file of kfk and no log. Only an address that begins
with `https://hooks.slack.com/services/` is taken. This is the one request to a network that diwan makes.

What it cannot do: diwan cannot say that the machine went down, or that diwan itself was stopped. A notice comes
from a diwan that runs.

## Tidying

Every task works in a git worktree of its own under the data home (`wt/T12`), and kfk leaves it there when the task
is closed: a fleet that closes a hundred tasks a day leaves a hundred worktrees a day, each with what was installed
and built in it. `kfk tidy` removes them, and with the setting `tidy` on diwan starts one a day:

```sh
kfk tidy               # how many worktrees are due, which of them hold work, and why the others stay; removes nothing
kfk tidy --yes         # asks git to remove what is due, and says each one by name
kfk config tidy on     # diwan starts a tidy once a day; its log is <data home>/log/tidy.log
```

The rules, which call no model:

- A worktree is **due** when it is the worktree of a task that was closed (done, or cancelled)
  `tidy_after_days` (3) ago or longer, no attempt of that task is on record as running, and no review that is
  still open reads it (a task added with `--reviews`). Every worktree a task has had is the task's (`T12`,
  `T12-2`). What is under `wt` by another name is nobody's to remove here, and stays.
- Git removes it: `git worktree remove`, never forced, and never `git worktree prune`. Git refuses a worktree with
  changes to what it tracks, with files that it neither knows nor ignores (also where a repository is set not to
  show those: `status.showUntrackedFiles`), with submodules that are checked out, or that is locked.
  kfk also keeps a worktree whose HEAD is on no branch at a commit that is on none either (git would remove it,
  and what was committed there would be lost), and one that is not whole. Each of these stays, and the tidy says
  why, by name. (A HEAD on no branch at a commit that some branch or tag holds, as a task leaves it that looked at
  another one's work, keeps nothing.) `kfk tidy` without `--yes` names them too, but for those that only
  git refuses as it is asked (locked, with submodules).
- **To free one that holds what was not committed**, look at it with `git -C <data home>/wt/T12 status -unormal`, then
  commit what is worth keeping to the task's branch, or remove it: the next tidy takes the worktree. The tidy says
  how many files are changed and new, and counts a new directory as one. A commit that is on no branch is kept by
  giving it one: `git -C <data home>/wt/T12 branch <a name>`.
- **What goes with a worktree** is what git ignores in it: what was installed and built there. Nothing that was
  committed goes: the task's branch (`kfk/T12`) stays, and a task that is opened again gets its worktree back from
  its branch at its next attempt.
- A task is looked at again a moment before its worktree goes: one that was opened again while a long tidy was at
  work keeps it. One tidy at a time works on a data home, at low priority; a second one says so and leaves.
- What a tidy did is on record: when it began and what came of it (`kfk diwan status`), and each worktree by name
  in its output (`log/tidy.log` for the one diwan starts).

It is off until you turn it on. kfk deletes nothing else by itself: not a branch, not a log, not a run's record.

## What diwan does not do

- It does not decide what to work on, cut goals into milestones, or judge results. Those belong to cos, the orchestrators and
  the checks.
- It does not answer dialogs, accept trust prompts or sign in.
- It does not restart itself, and nothing starts it at boot. After a reboot, run `kfk up`
  ([Taking the fleet down](shutdown.md)).
