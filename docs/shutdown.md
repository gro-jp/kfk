# Taking the fleet down

`kfk down` takes the fleet down in an order that loses nothing, and `kfk up` goes on with the work where it was. It
is for a restart of the machine, an upgrade of kfk, or a night without the fleet.

```sh
kfk down                # nothing is at work
kfk down --stop         # agents are at work: end them too; their attempts are not counted
kfk down --finish       # agents are at work: let them finish the attempts they are on
kfk down --stop --all   # and stop the web view and the PostgreSQL of the log archive

# restart the machine, upgrade, sleep

kfk up                  # lifts the hold and goes on with the work
```

Nothing has to be told to the fleet before, and nothing has to be started by hand after. The work is on record in
kfk (tickets, notes, attempts, hand-offs), not in the processes that are stopped.

## What `kfk down` does, in this order

1. **It holds the fleet.** From this moment nothing new starts anywhere: no task is taken, no attempt begins, a
   loop of `kfk exec` starts no runner, and `kfk run` and `kfk exec` are refused. If attempts are running and
   neither `--stop` nor `--finish` was given, kfk names them, changes nothing and ends: it does not choose for you.
2. **It stops diwan**, which would start a node again that is being stopped.
3. **It stops the nodes, each between two turns.** A node that is in no turn is stopped at once. A node in the
   middle of a turn is told, as its next tool call ends, to finish the step it is in, start no new one and end the
   turn; kfk waits for it up to `down_wait_s` (120 seconds). A node that is still in its turn then is stopped as it
   is: its session is on disk up to its last step. The agents are still at work while this goes on, so no node sees
   work taken from under it or is woken by an agent that ended.
4. **The agents.** With `--stop` each attempt that is running is ended, its agent and its check: it is recorded as
   `paused` and not counted, its task goes back to `todo`, and what the agent had written stays in the task's
   worktree. With `--finish` kfk waits for every attempt in flight, however long that takes: a task whose check
   passes is done, and one whose check fails keeps its attempt counted and waits for its next one. An attempt whose
   agent was done and whose check only waited (it said "not yet") is one in flight like the others: `--finish`
   waits for the check, for up to `check_wait_s`, and `--stop` ends it, so that its task is run again from the
   agent, which finds its work in the worktree.
5. **Runners that hold a task and have no attempt running let go of it** (one that waits for an account with
   room, say). The task is `todo` again, with nothing counted against it. A runner whose attempt has ended a moment
   ago as an error, or at a usage limit, is given ten seconds to say its last word on the task first: that the task
   is set aside (kfk could not run it), or that the attempt at the limit is not counted.
6. **The loops of `kfk exec` are ended.** Their records stay in the store, marked as ended by `kfk down`: `kfk up`
   starts them again by those.
7. With `--all`, the web view and the PostgreSQL of the log archive are stopped too. Without it they keep running,
   so history stays browsable while the fleet is down; after an upgrade the web view is then still the earlier
   kfk, until `kfk web stop && kfk web start`.

What is left: no node, no agent, no loop and no diwan; the store, the worktrees and branches, and the transcripts.
The machine can be restarted.

`kfk status` says that the fleet is held, and since when (`"held_since"` in `kfk status --json`):

```
held since 12-25 11:33 (kfk down): no agent starts and no attempt begins; kfk up lifts the hold and goes on with the work
```

## What `kfk up` does about it

1. **It lifts the hold.**
2. **It starts again the loops that `kfk down` ended, and those that went with the machine or with the whole
   fleet**, each for as many runners at a time as it was asked for. A loop went with the machine when its process
   started before the machine did. It went with the whole fleet when nothing took the fleet down and nothing of it
   is left: nodes are on record as up and none is, the keeper is gone, and no loop runs. What ended it then ended
   everything at once (you logged out), and not that loop alone. Where a command stopped the nodes
   (`kfk down --nodes`), or the keeper or another loop still runs, a loop that is gone ended by itself.
   The tasks under those tickets go on without any node having to ask for it: what was stopped is run again on the
   same rung of its ladder, and what was waiting is started. A loop that ended by itself (it was killed by hand,
   or it crashed) is not started again, since nobody asked for it back: kfk says so and takes its record off, and
   `kfk exec <ticket>` starts it. So with a loop whose ticket was closed meanwhile: its record is taken off, and
   nothing is said.
3. **It starts cos and every orchestrator that was stopped while it owned open work.** A node takes its session up
   again while that is small, and is told what happened: it was restarted, its session is kept, and what it had
   running in the background is gone. A node whose session has grown starts with a new one and picks its work up
   from `kfk brief` ([Sessions](sessions.md)). Either way no node goes on from a conversation that has grown old.
4. It starts diwan and the web view, as always.

```
kfk: the fleet was held since 12-25 11:33 (kfk down); the hold is lifted
kfk: the work under M-12, M-14 goes on: their loops were started again
kfk: the loop of kfk exec under M-9 had ended, and neither kfk down nor a restart of the machine ended it (it was
killed, or it crashed): it is not started again. kfk exec M-9 starts it.
```

A loop that is started this way runs what can run under its ticket. A task there that cannot run yet, because it
has no spec, no definition of done or no check, is passed over and stays `todo`: the loop does not stop on it.
`kfk exec <ticket>` names such tasks when a node asks for the ticket to be run.

A task that was run by `kfk run` alone, under no loop, waits in the queue as `todo`: the node that owns it sees it
there and runs it again.

**While the token store cannot be read** (after a restart: a Keychain that is still locked, as it is over SSH
before anyone has logged in at the machine), `kfk up` starts no node that would run without its token, leaves the
hold on and starts no loop: every agent would only wait for its token. It says so; run `kfk up` again once the store can be read.
The same while no account that is on holds a token: `kfk auth <slot>` signs one in.

```
kfk: the token store cannot be read, so no agent is started: the fleet stays held, and no loop of kfk exec is
started again. kfk up again once it can be read (after a restart: unlock the Keychain, or log in at the machine
itself).
```

Where tmux refuses to start the window of one node (a machine with no terminal left to give), `kfk up` says what tmux
said (`kfk: tmux could not start o2: ...; diwan tries it again`), starts the rest of the fleet, and ends with 1. diwan
starts that node in one of its next rounds. Where tmux starts no window at all, `kfk up` ends with what tmux said; the
hold is off by then, and the loops are started: run it again once tmux answers.

Where tmux gives no answer within 10 seconds, or cannot be run, `kfk up` and `kfk down` change nothing, say so and end
with 1. If it stops answering while `kfk up` is starting nodes, the hold is off and the loops run by then. Where the
fleet's tmux session is there, or was asked for with the first node, diwan is started, and starts the rest once tmux
answers; where not even that was done, `kfk up` ends there: run it again once tmux answers. If it stops while `kfk down` waits for a turn to end, the fleet stays held
and diwan is stopped, which the command says: run it again.

A node that is at work while tmux shows no window of it is not started a second time: `kfk up` names it with its
process, starts the others, and ends with 1; where tmux shows nothing of the fleet at all, it changes nothing. `kfk down`
changes nothing as long as there is such a node: it could not stop it ([what to do](troubleshooting.md)).

## What a node is told

In the middle of a turn, once, as its next tool call ends:

```
kfk: the fleet is being taken down by its owner (to restart the machine, say); `kfk up` brings it back and goes on
with the work. Finish the step you are in, start no new one, and end the turn. No agent starts now: `kfk run` and
`kfk exec` are refused until `kfk up`, which starts the loops of `kfk exec` again by itself. Your session is kept
and goes on from here, unless kfk asks you for a hand-off as this turn ends. What this session has running in the
background, and its scheduled wake-ups, end with the fleet.
```

A node whose session has grown as well is asked for its hand-off as that turn ends, as at the end of any turn; it
then starts with a new session at `kfk up`.

When it is started again on the session it had:

```
kfk: this node was restarted (kfk up, after kfk down); your session is kept. What it had running in the
background, and its scheduled wake-ups, are gone: start again what you still need (`kfk exec <ticket>` joins the
loop that runs a ticket). Read `kfk status` and `kfk task ls --owner o3 --open`, then continue from the task states.
```

## A machine that went down without `kfk down`

The power went, or the machine was restarted while the fleet was up, or you logged out, which ends every process
of yours and is no restart of the machine. `kfk up` does the same as above, without a hold to lift: every loop
that went with the machine, or with the whole fleet, is started again, and cos and the orchestrators whose nodes
are gone are started. `kfk down` on a fleet that went so (to be sure of it before a restart) keeps those loops
for `kfk up` as well. What differs is what the interruption cost:

| | after `kfk down --stop` | after `kfk down --finish` | without `kfk down` |
| --- | --- | --- | --- |
| An attempt that was running | not counted; run again on the same rung | ran to its end | not counted, and its task has one death on record (three in a row block it) |
| A node in the middle of a turn | ended its turn first | ended its turn first | cut where it was; its session is on disk up to its last step |
| What the next `kfk up` has to do | lift the hold, start loops and nodes | the same | start loops and nodes; the first look at the tasks puts back what died |

So `kfk down` is not what keeps the work safe: the store is. It is what makes the stop clean.

## Only the nodes

```sh
kfk down --nodes     # -n
```

stops diwan and every node at once, and nothing else. The fleet is not held: agents, their checks and the loops go
on by themselves and start what comes next, and `kfk run` and `kfk exec` can be used by hand meanwhile. It is for
starting the nodes again while work runs: to move them to another directory, or onto a new kfk (the loops that
v0.0.28 or later started go on as a new kfk by themselves). `--force` (`-f`)
is its name of before v0.0.19, and is still taken.

## If it is interrupted

`kfk down` that is interrupted (Ctrl-C while it waits for a node or for attempts) leaves the fleet held, and says
nothing more. `kfk status` shows the hold. Then:

- `kfk down --stop` takes it down the rest of the way, and ends what is still running;
- `kfk up` lifts the hold and goes on.

Running `kfk down` on a fleet that is down already changes nothing, and the hold stays since when it was set.

## If you change your mind while it waits

`kfk up` in another terminal lifts the hold, and that is the end of the `kfk down` that still waits (for a node to
end its turn, or with `--finish` for the attempts in flight). It takes nothing more down: no further node is
stopped, no task is taken from its runner, no loop is ended. It says so and ends with exit status 1, so that a
script that goes on to restart the machine after it does not.

```
kfk: the hold was lifted while this waited (kfk up): the fleet is up again, and nothing more is taken down
```

The two commands look at the fleet at different moments, so `kfk down` may stop one more node, or end a loop,
in the moment before it sees the hold gone. `kfk up` knows which `kfk down` set the hold: it waits for that
command to end (a moment, 25 seconds at most), and then starts again what it took down meanwhile. With `--stop`
the agents are ended only under the hold that this `kfk down` set: once `kfk up` has lifted it, none is ended,
and the fleet is not held again.

```
kfk: o3 was stopped by the kfk down that was still at work: it is started again
```

## Who may run it

`kfk down` is the owner's command, run in a terminal of their own. A node that runs it is refused: it would stop
its own window in the middle of the command, and the command with it. The same holds for `kfk up` while the fleet
is held: it starts again the nodes that were told of the hold, the one that runs it among them.

## The setting

| Key | Default | Meaning |
| --- | --- | --- |
| `down_wait_s` | `120` | How long `kfk down` waits for a node that is in the middle of a turn to end it, in seconds. `0` stops every node at once. |

## What can go wrong

- **A node is reported as stopped in the middle of a turn** though it looked idle. kfk knows a turn by the node's
  hooks: its prompt opens it, a tool call of its own that ends shows that it is open, and its end closes it. A turn
  that you interrupted with Esc has no end that Claude Code tells kfk of, so the node counts as in a turn until its
  next one ends. So does a node that waits for your answer to a question it asked. `kfk down` waits `down_wait_s`
  for it and then stops it; nothing is lost, and `kfk config down_wait_s 0` does not wait at all. (An agent that a
  node started in the background, and that works on after the node's turn has ended, does not make the node count
  as in a turn.)
- **`still there after being asked to stop: process ...`**: an agent or a loop did not end within its grace. The
  line names the process ids; look at them (`ps -p <pid>`) and end them by hand if they are kfk's.
- **`kfk run` or `kfk exec` says the fleet is held** though you did not mean to take it down: `kfk up` lifts the
  hold. To stop only the nodes, use `kfk down --nodes`.
