# diwan

diwan (Arabic: the register, and the office that keeps it) is kfk's base layer. It contains no LLM and makes no
model calls. Everything it does is a rule you can read in [`crates/kfk-diwan`](../crates/kfk-diwan).

It has two parts:

- **library code** that every `kfk` command uses to start, stop and move nodes;
- **a background process** that runs one *round* every `diwan_every` seconds (default 30).

```sh
kfk diwan           # is it running, and what it did recently
kfk diwan start
kfk diwan stop
kfk diwan once      # one round now, in the foreground, and what it did; no copy into the log archive
```

`kfk up` starts it and `kfk down` stops it. Its log is `<data home>/log/diwan.log`.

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
   | The process or the tmux window is gone | Starts the node again with `claude --resume <session>`, so the conversation continues. No more than 3 restarts per node per hour; the third starts a fresh session in case the old one is what keeps failing. A node gets 20 seconds to come up before it can be judged dead. |
   | An orchestrator has owned no open task for `orch_idle_s` (30 minutes) | Stops it. cos starts a new one when work arrives. |
   | The pane shows a dialog only the owner can answer (folder trust, first use of bypass-permissions mode, a sign-in prompt) | Records a note on the node. `kfk status` and the web view show it under "Needs you". diwan never answers such a dialog. |
   | The node's account is at or above `node_max_util` (95%) of a usage window, or the pane shows a limit message | Picks another account that is at least 15 points under that limit, and restarts the node on it with its session kept. Recorded as a `rotate` event. |

3. **Account for node spend.** For every open node session it reads the lines its transcript gained since last
   round, and adds input, cache-write, cache-read and output tokens into hourly totals. This is what `kfk report`
   shows as "nodes".

4. **Archive logs.** After each round, if the log archive is set up, the process copies new transcript lines into
   PostgreSQL. That is the background process's step, not the round's: `kfk diwan once` does not do it, and
   `kfk logs sync` does it by hand.

A round with nothing to do costs a few SQLite reads and one `tmux capture-pane` per live node.

## Starting a node

Whoever starts a node (`kfk up`, `kfk orch start`, a restart, a rotation), the steps are the same:

1. **Choose the account**, unless the node already has one it can use: the account with the most headroom
   ([how](accounts.md#how-an-account-is-chosen)).
2. **Open a tmux window** named after the seat, in the default directory (`project_dir`), running
   `kfk _node <seat>`.
3. Inside it, kfk starts `claude` with:
   - the model and effort of the seat;
   - the role prompt (`roles/cos.md` or `roles/orch.md`) appended to the system prompt;
   - a settings file that installs kfk's status line and lets the session receive messages from other sessions;
   - `--session-id <new id>` for a fresh session, or `--resume <id>` and a one-line "you were restarted" prompt;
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
used, the lowest that is stopped. It gives it a fresh session and the account with the most headroom, starts it, and
prints the name. The limit is `max_orchestrators` (7): no more are up at once, and the names are `o1` to `o7`. An
orchestrator that finishes its work is stopped by diwan after the idle time, or by hand:

```sh
kfk orch ls           # every seat and its account, cos included, as kfk seat ls
kfk orch stop o2      # refused while it still owns open tasks
```

## What diwan does not do

- It does not decide what to work on, cut goals into milestones, or judge results. Those belong to cos, the orchestrators and
  the checks.
- It does not answer dialogs, accept trust prompts or sign in.
- It does not restart itself, and nothing starts it at boot. After a reboot, run `kfk up`.
