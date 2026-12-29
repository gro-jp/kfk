# Troubleshooting

Start here:

```sh
kfk status          # nodes, queues, agents, anything waiting on you
kfk diwan           # is diwan running; its last actions
kfk task show <id>  # why a task failed
```

Logs are in `<data home>/log/`: `diwan.log`, `web.log`, `pg.log`, `T<n>.log` (the runner of task T-<n>) and
`exec-M<n>.log` (a `kfk exec`).

## Starting

**`kfk: command not found`**
The installer put the binary in `~/.local/bin`. Add it to your `PATH`.

**`kfk up` asks where to start**
It has no directory it can start the fleet in, and the first line says why: none is saved yet (a first start), what
`--dir` names is not there or is not a directory, or the saved default is not there any more (the repository was
moved or removed). Type the number of one of the offers, or the path of another directory. The directory is saved
as the default, and the next `kfk up` does not ask. `kfk config project_dir` prints the default;
[Getting started](getting-started.md#3-start-the-fleet) shows the question.

**`kfk up`: `no answer: there is nothing to read one from. Say where to start: kfk up --dir <path>`**
`kfk up` had that question to ask and nothing on its standard input to read an answer from: it was run by a
scheduled job, with `</dev/null`, or behind a pipe that had ended. It started nothing, and its exit status is 1.
Name the directory: `kfk up --dir <path>`, with a full path, `~/...`, or a path from the current directory such as
`.`. Earlier versions took the current directory on a first start without a word.

A script should always pass `--dir`, so that where it starts does not hang on the default that is saved. `--dir`
does not keep the question away: if the directory it names is gone, kfk asks all the same. And kfk reads the
answer from standard input whatever that is: behind a pipe, or inside `while read ...; done < file`, it takes the
next line for the answer (`echo 1 | kfk up` starts in the first directory that is offered), and it asks again
after a line that names no directory, up to five answers (then `no directory was named in 5 answers`, status 1).
So give the `kfk up` of a script `</dev/null` as well: where it would have to ask, it then starts nothing and ends
with `no answer: ...`, the message above, and status 1.

**`kfk up`: `<path> could not be made: ...`**
You chose `make <path> and start there` and the directory could not be made; the reason follows, mostly
`Permission denied` or a volume that cannot be written. Run `kfk up` again and give another directory. Where
nothing could be made at all, the offer is not there: under a file, and at or under a link that leads nowhere
(kfk says of such a link that it is not a directory).

**`"." is a path from the current directory, which cannot be told`**
The whole line, from `kfk up --dir .` or `kfk config project_dir .`:

```
kfk: "." is a path from the current directory, which cannot be told (it was removed, or a directory above it cannot be read). Give a full path (/... or ~/...)
```

The shell you called kfk from stands in a directory that has been removed since, or under one it may not read,
so kfk cannot tell where `.`, `./app` or `app` would be. Nothing was started or saved. `cd` to a directory that
is there, or name the directory by a full path or a `~/...` one: those work from anywhere. Typed at the question
of `kfk up`, such a path gets the same line and the question again; `start here` is not among the offers then.

**`kfk up`: `note - cos is up and stays in the directory it was started in; ...`**
The whole line:

```
kfk: note - cos is up and stays in the directory it was started in; a node starts in /Users/you/code/other when it is next started (cos: kfk down, then kfk up)
```

The fleet was up already, in another directory than this `kfk up` starts in: `--dir` named another one, or the
default was changed before (`kfk config project_dir`, or in the file). `kfk up` does not move a node that is up.
The note names every such node (`cos, o1 are up and stay ...`) and comes with each `kfk up` for as long as one
stands elsewhere.

A node stays where it is until it is next started, whoever starts it:

- you: `kfk down`, then `kfk up` (cos), or `kfk swap <seat>`;
- diwan, unasked: when it moves the node to another account (at `node_max_util`), and when it restarts a node
  whose session ended or whose window is gone (on the account that suits it then, which may be another).

Each of these starts the node in the default directory as it is at that moment
([diwan](diwan.md#starting-a-node)), and asks Claude Code for the session the node had (`--resume`), where a
restart keeps the session. Nothing more is said then. So after the default was changed under a fleet that is
running, a node can turn up in the new directory hours later. To have the fleet there at once: `kfk down`, then
`kfk up`. `kfk down` stops the orchestrators too, and `kfk up` starts again those that own open work, in the new
directory. A node that comes back with a new session instead of the one it had is meant to: see **A node started
with a new session** below.

**`kfk up` says cos is waiting for the owner**
Claude Code is showing a dialog: folder trust, or the first-use warning for bypass-permissions mode. Run
`kfk attach`, answer it, detach with `Ctrl-b d`. This happens once per folder.

**`tmux could not start cos`**
Is `tmux` installed and can it start a server? Try `tmux new -d -s test && tmux kill-session -t test`.

**`cannot start claude`**
Claude Code is not on the `PATH` kfk sees. Either fix `PATH` or `export KFK_CLAUDE=/full/path/to/claude`.

**cos keeps restarting**
`kfk diwan` shows the restarts; `kfk attach` shows the node's screen and its exit line. diwan gives up after three
restarts in an hour. The usual causes are an account that needs a new sign-in (`kfk check`) and a session that can
no longer be resumed (`kfk down && kfk up --fresh`).

**A node started with a new session, and says it runs `kfk brief`**

That is how kfk keeps a node from growing old: a session whose context has reached `node_fresh` (450000 tokens),
that was compacted in the middle of a turn, or that has run for `node_age_h` (24) hours is replaced by a new one,
and the new one picks the work up from the store
([Sessions](sessions.md)). So is one that a node could not take up as it started, because it does not fit what
the node's model takes on the account it starts on, or because kfk does not know yet what that is
([Where a session fits](sessions.md#where-a-session-fits)). `kfk diwan` lists it with the reason (`renew cos: new
session (its context had reached 123k)`), and `kfk brief <seat>` shows what the new session was given. Nothing of the work is in a session alone;
what a node knew that no ticket holds is in its hand-off (`kfk handoff -s <seat>` prints it).

**A node keeps compacting, or spends minutes on "Compacting conversation"**

It should not: a session is replaced before it gets there. One compaction of a node that had waited for an hour
is as it should be (Claude Code does that, and the session goes on: [Sessions](sessions.md#compaction)). For one
in the middle of its work, check, in this order:

- `kfk report`: how often each node was compacted in a turn, and how much a new session reads before its first
  step. A node that reads more than the room it has left is replaced too late: lower `node_fresh`.
- `kfk config cos_compact`, `kfk config orch_compact`: where a session compacts (650000). A value from an older
  kfk in `settings.json` (200000, 500000) stays until you take it out: `kfk config orch_compact --unset`, then
  `kfk fresh <seat>` for each node.
- `kfk seat ls`: the context of the node. Far above `node_fresh` means the node was not asked for its hand-off.
- `kfk config node_fresh`: `0` turns the replacement off.
- `<data home>/nodes/<seat>.settings.json` names six hooks (`Stop`, `StopFailure`, `UserPromptSubmit`,
  `PostToolUse`, `PreCompact`, `SessionStart`). A node that was started by a kfk before v0.0.18 has none until it is next started:
  `kfk fresh <seat> --now` starts it with a new session at once.
- `kfk diwan`: it has to be running, since it is diwan that starts the new session.

`kfk fresh <seat>` asks a node for its hand-off as its turn ends, and `kfk fresh <seat> --now` does not wait.

**kfk uses the wrong data home**
`kfk status` prints `data: <path>` on its first line. The order is `$KFK_HOME`, then `~/.config/kfk/home`, then
`~/.kfk`. Run `./install.sh --home <path>` to change what is recorded.

## Settings

**`<data home>/settings.json: ... Put it right, or move it away to start from the defaults`**
kfk read its settings file and could not understand it, so it did nothing. Every command stops with this until
the file is right; `kfk --version` and `kfk -h` still answer. kfk never writes a file it would refuse to read, so
the file was changed by hand or by another version of kfk, or kfk met it in the moment something else was writing
it. What is wrong with it stands between the path and "Put it right":

| The error says | What is wrong |
| --- | --- |
| `it is not JSON (trailing comma at line 3 column 1)` | A comma too many or one missing, a quote that is not closed, a comment. The line and column are where kfk stopped reading: the slip is there or just before. |
| `it must be one JSON object: { "key": value, ... }` | The file holds something else than `{ ... }`: a list, a single value. |
| `unknown setting "max_agent" (kfk config lists them)` | A key that kfk does not have: a slip of the hand, or a key of another version. |
| `max_agents must be a number, and "four" is not` | The value is not of the setting's kind. The same with `must be "on" or "off"` and `must be text in quotes`. |
| `it is a link to <path> that leads nowhere` | `settings.json` is a link, and the file it leads to was moved or deleted (after an install that file is `~/.config/kfk/settings.json`). Put the file back, point the link at where it is now, or move the link away to start from the defaults. |
| `it has nothing in it (a file that sets nothing is {})` | The file is empty, or holds only blank lines. An editor or a `>` in a shell was writing it in place just then (run the command again), or a write was cut short (a full disk). A file that sets nothing holds `{}`. |

`cat -n ~/.kfk/settings.json` shows the file with its line numbers. Put it right in an editor: `kfk config` then
works again, and nothing needs a restart. What a value may be is in
[Configuration](configuration.md#what-a-value-may-be).

To start over instead, move the file away: `mv ~/.kfk/settings.json ~/.kfk/settings.json.broken`. kfk then runs on
its defaults, and `kfk config <key> <value>` makes a new file. (After an install that moves the link. The file it
led to stays in `~/.config/kfk`, unread, and a later install leaves it there.) The defaults include the flags sessions are started
with: if you had narrowed `node_flags` or `agent_flags`, set them again before anything starts, or sessions run
with `--dangerously-skip-permissions`. They include the name of the tmux session too: if you had set
`tmux_session` and the fleet is up, set it again first, or kfk does not find the fleet (see **`kfk status` says
`fleet: down` ...** below).

**`<data home>/settings.json cannot be read: Permission denied`**
The file is there and kfk may not read it. Give it back to your user (`chmod u+rw ~/.kfk/settings.json`). Where
the file is kept elsewhere the message names that file too, `<data home>/settings.json (a link to <file>) cannot
be read`, and that is the one to give back.

**`tmux did not answer within 10s`, or `kfk status` says `fleet: unknown`**
The tmux server hangs. (On macOS that happens to every terminal at once when the system opens no new ones.) The nodes may
well be at work, so kfk changes nothing: `kfk up`, `kfk down`, `kfk attach`, `kfk swap`, `kfk fresh`, `kfk orch start` and
`kfk orch stop` say so and end with 1, and diwan starts and moves no node. (An account that was removed with `kfk rm` just
before is gone all the same: the command names the nodes it could not move, and `kfk swap <seat>` moves them.) `tmux ls` shows whether it answers again; often
it does by itself, and there is nothing to do then. If it does not, restart the machine: what is at work then is taken up
again by `kfk up`, as after any restart that no `kfk down` came before ([Taking the fleet down](shutdown.md)).

**A node is `unknown`, or kfk says `tmux shows no window of cos (process 4711), whose process is alive`**
The node is at work, and tmux does not show it to kfk. kfk then changes nothing about it: diwan neither restarts nor
moves it, `kfk down`, `kfk swap` and `kfk rm` refuse, and `kfk up` starts it no second time, as two would work on one
session. kfk most likely asks another tmux than the one the fleet is on: another `tmux_session` (the next entry),
another `KFK_TMUX_SOCKET` in this shell, or no tmux on the `PATH`. (A node whose window was closed and whose Claude Code
did not end with it is not one of these: diwan ends what is left of it, and starts the node again.)

**`kfk status` says `fleet: down` and shows every node as `unknown`, and the nodes are running**
`tmux_session` has another value than the fleet was started with: it was changed under the running fleet, or the
settings file that named it was moved away or deleted. kfk looks for its nodes in the session this setting names
now, and they are in the one it named then (`tmux ls` shows it). Until that is put right, diwan looks after none
of them, and `kfk down` and `kfk up` change nothing. Give the setting the name it had
(`kfk config tmux_session <old name>`), and `kfk status` shows the fleet again.

To rename the session of a fleet, do it while the fleet is down: `kfk down`, then
`kfk config tmux_session <name>`, then `kfk up`.

**`kfk config`: `unknown setting "max_agent" (kfk config lists them)`**
The key is not a setting: `kfk config` lists those there are. This is said when a key is read as well as when it
is set or unset, with exit status 1; earlier versions printed an empty line for a key they did not know, so a
script that reads a setting should check the status. `unknown setting "mizan_every": it is called diwan_every now`
names a setting by a name it had before: use the one it has now.

**The settings file was broken while the fleet was running**
Nothing is stopped, and little goes on until the file is right:

- Every command stops with the error above, `kfk status` and `kfk diwan` among them, and the pages of the web view
  show it under "Something failed".
- diwan does no round. `<data home>/log/diwan.log` says `round failed:` with the error, and diwan tries again a
  minute later. Nodes that are up stay up; none is restarted or moved to another account meanwhile.
- A node whose Claude session ends meanwhile keeps its window, and the tmux session stays. The window says so
  once (in the brackets, how the session ended):

  ```
  [kfk] node cos exited (signal: 15 (SIGTERM)) at 00:12:25. That cannot be put on record yet: /Users/you/.kfk/settings.json: it has nothing in it (a file that sets nothing is {}). Put it right, or move it away to start from the defaults. kfk tries again every 5s, and this window stays.
  ```

- A kfk process that was already at work on a task goes on with the settings as it last read them.
- No attempt begins meanwhile: the kfk that would be started for it would stop on the file like any command. The
  runner waits instead, and the task is still `running` and says what it waits for. `kfk task show` cannot show it
  while the file is broken (it stops on the file too); the store can:

  ```
  $ sqlite3 ~/.kfk/kfk.db "select label, status, attempts, result from tasks where result like 'waiting: %'"
  T-1|running|1|waiting: /Users/you/.kfk/settings.json: unknown setting "max_agent" (kfk config lists them). Put it right, or move it away to start from the defaults
  ```

- `kfk exec` starts no runner meanwhile: one would stop on the file at once. What is ready to start stays `todo`,
  and no death is counted against it; the runners already at work go on.

Put the file right, as above. The rest follows by itself, within about a minute (after a round that failed, diwan
waits 60 seconds whatever `diwan_every` says):

- diwan takes up its rounds.
- A runner that waited begins its attempt within a second and a half, on the rung of the ladder that attempt was
  to have, and what it waited for is taken off the task. A `kfk run` that was waiting for the task goes on and
  says how it went, as ever (`run 2 try 2: PASS | sonnet/medium ...`, then `T-1 DONE | ...`). `kfk exec` starts
  what was ready.
- The window of a node whose session had ended adds its usual line within five seconds
  (`[kfk] node cos exited (signal: 15 (SIGTERM)) at 00:12:25. diwan restarts it; by hand: kfk up`), `kfk status`
  shows the node as `dead`, and diwan starts it again at its next round, with its session kept, by its usual
  rule: the third restart of a node within an hour begins a fresh session, and after three diwan leaves the node
  alone ([diwan](diwan.md#what-a-round-does)). `kfk up` starts it at once, with its session.
- `kfk diwan` lists what was recorded meanwhile, one event of kind `settings` for each kfk process that met the
  file while it was at work (and one more each time the file was written again and still could not be read):

  ```
    12-06 00:16 settings /Users/you/.kfk/settings.json: unknown setting "max_agent" (kfk config lists them). Put it right, or move it away to start from the defaults; until then the settings are as they were last read
  ```

Nothing else is left to you: no task is set aside over the file while it is broken. An attempt can still meet it
when the file breaks after its runner has looked at it and before the attempt's process has started. In between,
the attempt is given its place, and its worktree is made if it is not there yet: in a large repository that can
take some seconds. Its kfk stops on the file, and the attempt is not counted. Where the file still cannot be read
when the runner sees that, the runner waits as above and begins the attempt again once the file is right, at the
same try; `kfk run` shows both:

```
  run 1 try 1: ERROR | haiku/low slot 0 | 0m00s | 0 turns | out 0, weighted 0 | its process ended before it started an agent, and said: /Users/you/.kfk/settings.json: unknown setting "max_agent" (kfk config lists them). Put it right, or move it away to start from the defaults (all it said is in /Users/you/.kfk/runs/1/kfk.log)
  run 2 try 1: PASS | haiku/low slot 0 | ...
```

Only where the file was right again by then, in the moment between, is the task set aside with what that process
said:

```
T-1 BLOCKED | kfk could not run it: its process ended before it started an agent, and said: /Users/you/.kfk/settings.json: unknown setting "max_agent" (kfk config lists them). Put it right, or move it away to start from the defaults (all it said is in /Users/you/.kfk/runs/2/kfk.log)
```

`kfk run <id>` takes such a task up again, at the same try and with the model that try was to have
(`run 3 try 2: PASS | sonnet/medium ...`). A `kfk exec` on the ticket above leaves a blocked task alone: there
`kfk task reopen <id>` comes first, which also starts its tries from the first.

**`kfk diwan` lists "settings not carried over from the database: ..."**
The first start after an upgrade carried the settings of the earlier version from the database into
`settings.json` ([Configuration](configuration.md#coming-from-an-earlier-version)), and left one behind: a key
that this kfk does not have, or a value that does not fit the kind of its setting. The line names the key, and
for a value that does not fit, the value. That setting is at its default now. If you still want it, set it with
`kfk config <key> <value>`. (A row that held no value at all, NULL, is left behind without a line: it set
nothing.)

**A setting I changed does not reach diwan or the web view after an upgrade**
A diwan or a web view that was started before the upgrade is still the earlier kfk and reads its settings from the
database. Restart them: `kfk diwan stop && kfk diwan start`, and `kfk web stop && kfk web start`. The nodes stay
up through both. A web view says which kfk it is at the foot of its navigation (in a narrower window, at the foot
of the page); one that says nothing there is a kfk from before that line. Load the page again before you read
it: a page that was open keeps the line it was loaded with.

## Tasks

**`T7 lacks a spec, a definition of done or a check command`**
All three are required before a task can run: `kfk task set 7 spec=... dod=... check='...'`.

**A task failed**
`kfk task show 7` prints the tail of the failing check and the agent's last words. Open
`http://127.0.0.1:7878/task/7` for the full transcript of each attempt. Usually the spec left something out or the
check tests something the spec did not ask for. Fix it, then `kfk run 7`.

**A task is `blocked`: "no account has headroom"**
Every account is at its limit. The message carries the earliest reset. Then `kfk run 7`, or `kfk task reopen 7`
and `kfk exec <stream>`. To make runners wait instead of blocking: `kfk config capacity_wait_s 14400`. An account
that was refused its sign-in is kept out for an hour like a full one, and the message names it (`slot 3 was
refused at sign-in, which its owner mends`: `kfk auth 3`). The time in the message is the earliest over all
accounts, so it can be the end of such an hour instead of a reset; see [Accounts](#accounts) below.

**A task is `blocked`: "the saved login refused its last attempt"** (or `slot 3 refused ...`)
The account refused the task's agent for a limit, or would not sign it in (`... at sign-in`), and there was no
other account to give the task. With no pool that is every limit you meet: the login Claude Code has is the only
account. The message carries from when the task is worth running again: the reset of the window the server named
(while that window stands refused on record), 15 minutes on where it named none; no time where that is now, and
none after a refused sign-in. Nothing starts a blocked task again by itself: `kfk run 7` does, at once and
whatever that time, or `kfk task reopen 7` and `kfk exec <stream>`. Other tasks are not held back: each is given
the login and finds out by an agent of its own, so every task that is started while the login refuses ends up
here. To make runners wait for that time and try again by themselves: `kfk config capacity_wait_s 14400`.
A task whose agent had worked, and was then refused twice on the same account with no window named, is set
aside all the same: kfk cannot tell that from an agent whose output only reads like a refusal
([Limits in mid-flight](accounts.md#limits-in-mid-flight)).

After a refused sign-in the message carries Claude Code's own words in brackets and says what mends it, which
waiting does not. For the saved login: `its owner signs in (claude, then /login)`; or `its owner mends that key`,
where a key was refused that an `apiKeyHelper` in your settings gives, which no sign-in changes. For an account of
the pool: `its owner signs it in again`, which is `kfk auth 3`; an account that was signed in again since, or whose
hour is over, is only to be tried again. `Its owner puts another account in its place`: the account's plan or
organization does not allow the sign-in it has, and a new one would be refused as well. Then `kfk run 7`. With no pool, a Claude Code that is not signed in gives
every task this message at its first attempt. Two ways to get it on a machine that is signed in:

- kfk starts its agents without `ANTHROPIC_API_KEY` ([Security](security.md)), so a Claude Code that is signed in
  by that variable alone is not signed in for them: sign in with `/login`, or add an account with `kfk auth`.
- `--bare` among `agent_flags` makes a Claude Code that does not read its login, while `kfk check` says ok: take
  the flag out.

**A task is `blocked`: "kfk could not run it"**
The message says why: most often the `claude` binary was not found, or `git worktree add` failed (the branch
`kfk/T7` is checked out somewhere else, or the `base` does not exist).

**An agent says that an MCP server, or one of its tools, is not there**

Agents start with no MCP server, whatever your Claude Code is set up with: what a session starts with is sent
again with every step, and most tasks need none. Give a task's agents the servers it needs
(`kfk config agent_flags -- "--dangerously-skip-permissions --mcp-config /path/servers.json"`), or all of yours
(`kfk config agent_mcp on`). The same goes for scheduled tasks and workflows (`agent_background`), and for the
descriptions in the list of skills (`agent_skills_list`): see
[what an agent starts with](configuration.md#what-an-agent-starts-with).

**An agent was "killed at its 1200s limit"**
The check still ran on what it left. If the task is honestly bigger, split it, or raise its limit:
`kfk task set 7 timeout=2400`.

**The check passes by hand but fails under kfk**
The check runs with `bash -c` in the task's worktree (`<data home>/wt/T7`; `kfk task show T-7` names it), not in your checkout, and with a clean
shell. Use paths relative to the repository root; do not rely on files that are not committed (a local
virtualenv, `node_modules`, a `.env`). Reproduce it exactly:

```sh
cd ~/.kfk/wt/T7 && bash -c "$(kfk task show 7 --json | jq -r .chk)"; echo "exit $?"
```

**A task stays `running` but nothing is happening**
Its runner died (a reboot, a kill). diwan requeues it within one round and stops the agent the runner left;
without diwan, `kfk status` and `kfk wait` do the same. An exec loop that is still running starts the task
again by itself.

**`kfk run` says "the runner of T-7 died without a verdict"**
The process that runs the task ended before it had said how the task went (it was killed, or it crashed). The
task is back in the queue and the attempt is not counted. The reason, if there is one, is in the log the message
names. Run it again.

**An attempt's note says "left running: ..."**
The agent started something and did not end it, and it was still there after the verdict: `postgres (4711)` is the
program and its process id. kfk says so and leaves it alone, since it may be something other agents use. Look at
it (`ps -p 4711 -o pid,etime,command`) and end it if it was forgotten. Not everything is listed: macOS does not
show the environment of its own programs, so a shell script left behind is not found (`ps -axo pid,ppid,etime,command
| awk '$2 == 1'` lists what is nobody's child).

**An attempt is `lost` with "process group 4711 was asked to stop and is still there"**
Its runner died, and what it left could only be asked to stop: its leader had ended, so it is known by its process
group alone, and kfk does not end a process on that. Look at it (`ps -g 4711 -o pid,etime,command`) and end it
(`kill -9 -- -4711`) if it is the agent's. `kfk task pause --stop` says the same in its answer when it meets one.

**A task says "waiting: an earlier attempt of this task is still running"**
The task was put back by hand (reopened, failed, blocked) while its agent was at work, and then run again; or
its runner died and what it left is being stopped at this moment. One attempt at a time runs on a task, so the
new runner waits for the earlier attempt to end. To end it now: `kfk task pause <id> --stop`, then
`kfk task resume <id>`.

**A task is `blocked` with "kfk could not run it: ..."**
The attempt could not do its work, and the message says in which way. The run is marked `error`.

- The worktree could not be made, or the agent could not be started: the reason follows (for example, the Claude
  Code binary is not found).
- `its process ended before it started an agent, and said: ...`: the kfk that was started for the attempt ended
  before it had put itself on record as the attempt. It could not write to the store, the kfk that is installed
  is older than the one that was running the task, or it was killed in its first moment; or the settings file
  broke after its runner had looked at it and before that process started, while the attempt was given its place
  and, if it was not there yet, its worktree made, and was right again by the time the runner saw that process
  end (a runner begins no attempt while it cannot read the file, and waits instead; so it does after such an
  attempt while the file is still broken: [Settings](#settings)). The message quotes the last lines of what
  that process said, five at
  most, and names the file with all of it, `<data home>/runs/<run>/kfk.log`; where it said nothing, the message ends
  `and said nothing (its log is <path>)`. No agent was started, and the attempt is not counted.
- `its process ended without a verdict; what it said is in <data home>/runs/<run>/kfk.log`: the attempt was at
  work, and its process was killed or asked to stop from outside by something other than a pause.

When the cause is gone: `kfk task reopen <id>`. After `ended before it started an agent`, `kfk run <id>` alone
does it, and goes on at the try that could not begin.

**A task is `blocked` with "its runner died 3 times without a verdict"**
The process that runs the task could not stay alive (not the agent: the runner). `kfk exec` gave up starting it
again. The reason is in the log the message names, `<data home>/log/T<n>.log`. When it is fixed: `kfk run <id>`,
or `kfk task reopen <id>` and `kfk exec` again.

**A ticket's page in the web view lists a `late-verdict`**
A runner gave its verdict on a task that was no longer its own (the task had been requeued, paused and stopped,
dropped or given to another runner meanwhile). The verdict was not applied. Nothing to do.

**A ticket's page in the web view lists `exec-renewed`**
The loop that runs the work under the ticket went on as the kfk that is installed now: after an upgrade, when
none of its runners was at work. It is the same process as before, and the line says which version it is now.
Nothing to do.

**A ticket's page lists `exec-not-renewed`: "its loop stays kfk ...: the kfk that is installed now ..."**
Another file stands where the binary of the loop is, and the loop did not go on as it. The line says why. That
file "did not say that it takes the loop over": asked with `kfk _exec <ticket> <jobs> --fits`, a kfk of v0.0.28 or
later answers `kfk <version> takes the loop over` within a minute; a kfk of before does not know the question,
one that stops on the settings file does not get to the answer, and a file that is no kfk says something else. Or
it "could not be started". What that file did say is in the loop's log, `<data home>/log/exec-M12.log` for the
loop of `M-12`. The loop works on as the kfk it was, and asks again when yet another file is there: install a kfk
that runs (`kfk status` with it says what stops it), and the loop takes it up by itself. A loop asks a file once.
If it was not the file that stopped the answer (a mistake in the settings file that is mended now, an answer that
took more than a minute), run the installer again, which puts another file there, or end the loop and start it
again as the next entry says.

**After an upgrade, the work under a ticket stands still: tasks are `todo`, none is blocked, and nothing starts**
A loop of `kfk exec` that a kfk of before v0.0.28 started is that earlier kfk for as long as it runs. If the
settings file now names a key that came with a later kfk (you set one with `kfk config`), that loop cannot read the
file, and it starts no runner while it cannot; it says so once, as a `settings` event that `kfk diwan` lists
(`unknown setting "..."; until then the settings are as they were last read`). That line may not be there to
see: a loop that was started with `--jobs` writes none, and `kfk diwan` lists the newest ten events only (the
History page of the web view has them all). The standstill is enough to go by.

Where the nodes may be stopped for a moment, `kfk down --finish` and then `kfk up` does it for every loop at once:
`kfk down` ends the loops and keeps their records, and `kfk up` starts each again as the kfk that is installed,
with the `--jobs` it had. It needs no key and no process id.

To do it for one loop while the rest works on, end the loop when no agent of it is at work, and start it again. A
loop's command line names its ticket by the store's own key, not by the number in its label (the loop of `M-12`
is not `kfk _exec 12`):

```sh
kfk task show <ticket> --json       # "key": the number the loop's command line names the ticket by
ps ax | grep "kfk _exec <key> "     # the loop: kfk _exec <key> <jobs>
kill <pid>                          # the loop of that ticket
kfk exec <ticket> --detach          # the installed kfk takes the work up where it was
```

A loop that was started with a limit of its own (its `<jobs>` is not 0) is started again with it:
`kfk exec <ticket> --jobs <jobs> --detach`. If `ps` shows no such loop, it is gone already (a loop ends where the
kfk it went on as could not read the store or the settings), and the last step alone starts it.

A loop of v0.0.28 or later does not need this: it goes on as the installed kfk by itself, once its runners have
ended. One thing keeps it from that. A runner is the kfk it was started as until its task has its verdict, and one
that has an attempt still to begin when the file names a key it does not know waits for the file: its task says
`waiting: ... unknown setting ...` and stays `running`, and its loop, which has a runner at work, does not go on
as the installed kfk. End that runner: no attempt of it is running. Its loop finds it gone, puts the task back in
the queue, goes on as the installed kfk, and starts the task again. The kill counts against the task as a runner
that died: three with no verdict in between set the task `blocked`, and `kfk task reopen` starts the count again.

```sh
kfk task show <task> --json         # "runner": the process id of the task's runner
kill <that process id>              # the runner of the task that waits
```

(Pausing the task does not do it: a runner that has no attempt running keeps its task and waits.) `kfk down`
and `kfk up` do the same for the whole fleet, and count no death.

**"kfk could not start its own `kfk _exec ...` in the background"**
The short step that starts an exec loop or a runner ended before it had said what it started (it was killed, or
could not write its log under `<data home>/log/`). Look whether one did start (`ps ax | grep "kfk _"`) before
running the command again: a second loop on the same ticket does no harm, it joins the first.

**`kfk exec` says a child is "waiting on a dependency that did not finish"**
The task it depends on failed or is blocked. Fix that one first.

**A task says "waiting: git has not finished making the worktree ...", "... is not a whole worktree" or "... is not a worktree that git has made", or is `blocked` with that**
The task's worktree is there, and is not whole: git is not done with it, or some of its administrative files are
missing. Either a git is still at work on it, for a task that was stopped and resumed or whose runner died while the
worktree was being made: then the task goes on by itself when git has finished, and you do nothing. Or that git was
killed and left the worktree half-made, or something else is in its place: then nothing will finish it, and after
`worktree_wait_s` (ten minutes) the task is set `blocked`.

`kfk task new-worktree <id>` gives the task another worktree, with a branch of its own (`<data home>/wt/T7-2`,
`kfk/T7-2`), and `kfk task reopen <id>` lets the next attempt work there. Where the work of an earlier attempt is still
there (on its branch, or, where that is gone, in its worktree), the command makes the branch at once, at that work: so
commit what you want kept **before** you run it, as what is committed there afterwards is in neither the new branch nor
what is based on it. Otherwise (no attempt worked, or nothing of its work is left) the next attempt makes the branch, at
the task's `base` as it is then. The command says which, and what else the old worktree is on. A runner that
still waits goes on in the new one by itself (one that was started by v0.0.10 or before does not: `kfk task reopen
<id>` takes the task from it). Nothing is moved or removed: work that was not committed in the old one is not in the
new one, and is still there to be copied or compared (`diff -r`). Open tasks of the same repository whose `base` was the
old branch get the new one, unless they have begun on work of their own: those keep the old one. The command names both
kinds, and, among those that get the new one, those that have a branch of their own already (that branch is worked on as
it is); anything else that
names the old branch (a check, a spec) still means the old one. When you integrate, take the branch that the task's
result names.

The command refuses a worktree that is whole, and a task whose attempt is running. A worktree that is whole and whose
index is damaged (`git status` in it: "bad signature") is mended by hand: remove that index and run `git reset`.

**A task is `blocked`: "... has the administrative files of another worktree" or "... is a worktree of another repository than the task names now"**
The directory is a copy of another worktree, or another task's that was moved there, so that work in it would go to that
one's index and branch; or the task's `repo` was changed after its worktree was made. kfk does not put an agent in it.
`kfk task new-worktree <id>`, then `kfk task reopen <id>`.

**A repository was moved, and its tasks say "... is not a whole worktree"**
Their worktrees still name the place where it was. You can move it back; or point them at the new one with `git -C
<repo> worktree repair <worktree>` (only for worktrees of that repository: for a copy of another worktree, that command
takes the other one's records over); or give the tasks new worktrees, as above.

**Do not use `git worktree prune` or `git worktree add -f` for any of these.** Prune forgets every worktree of the
repository that is out of reach at that moment (on a volume that is not mounted, or of a data home that was moved), with
its index and its detached commits.

**`git worktree` commands fail in a repository with "failed to read ... commondir", for every task**
A `git worktree add` was killed in its first moment and left an empty file among its administrative files, which stops
git in that whole repository. The message names the directory (`.git/worktrees/T101`). When no git is at work in the
repository and that directory's `commondir` is empty, move it out of `.git/worktrees/` by hand.

**A task is `blocked`: "the task's repository is not there", "git could not be run", "is in a git repository ..." or "is not a git repository now, and the task has a worktree whose repository has gone"**
kfk could not decide where the task's agent should work, and did not let it work in the wrong place. The
repository the task names is not at that path now (a volume that is not mounted); or `git` is not on the `PATH`
of the process that ran the task; or git refuses the repository, with the reason in the message (its owner is
another user and it is not in `safe.directory`, or it is damaged; the message names the `.git` by which kfk took
the directory to be in a repository, which may be a stray one above a directory that was meant to be plain); or
the task names a bare repository, which has no files to work on; or a repository inside another one is damaged,
and git passes over it for the outer one; or the task has a worktree already, whose repository has gone, and the
directory the task names is no repository now. Before this was checked, such a task ran in an empty directory, on the repository's own
files, or in the wrong repository. When the cause is gone: `kfk task reopen <id>`.

**`git worktree add failed`**
What git said follows (not what it advises: that is about its own records, and can cost other worktrees); all of it is in
`<data home>/log/T<n>.worktree.log`. kfk has tried for some seconds, as several that are made at once in one repository
can fail over one another. Where the message names a command, that helps: `kfk task new-worktree <id>` for a worktree of
that name that git still has on record though its directory is gone, or a branch that is checked out somewhere else; `kfk
task set <id> base=...` for a base that is not there. Where it names none, the cause is mostly elsewhere: a filter
(git-lfs) or a hook of the repository's that fails, a full disk, the file described above. (`kfk task new-worktree` is
there for what only another branch name mends: a branch in the middle of a rebase elsewhere, or a broken one.) A branch from an earlier task with the same
id (after you deleted the data home but not the branches) is worked on as it is; delete the leftover `kfk/T<n>` if you do
not want that. A `post-checkout` hook that fails is no failure here once everything is in place.

## Accounts

**`kfk auth`: "no token found in the transcript"**
The sign-in did not finish, or the terminal was resized while it ran. Run it again in a normal-width window and do
not resize.

**`kfk auth`: "the server rejected this token"**
The token was cut or belongs to an account that cannot use it. Sign in again. Where the message says that the
account's plan or organization does not allow this sign-in, a new one changes nothing: take another account.

**An attempt's note says "auth rejected on this account (...); moved to another"**
The server refused the credential of the agent's session: a token that has run out or was taken back, or an
account whose plan or organization does not allow its sign-in (another sign-in to the same one does not mend
that: `kfk off <slot>`, and another account). `(it holds no token)`: the Keychain has no entry for the account, and
no agent was started; `kfk auth <slot>`. `(it holds an API key, not a token)`: the same, where the entry is a key of the
Claude Console. (Such an account is not kept out: the next task finds out by itself.) On the saved login, which kfk gives no token, it is also what a
Claude Code that is not signed in ends as. kfk knows this by the kind of error that Claude Code reports; what it
said is in the brackets. A 403 from a firewall, a proxy or a network that is not served is no such refusal, though
Claude Code gives it the same kind: that attempt is judged like any other, and no account is kept out for it. (One
thing kfk cannot tell: a bearer token that the settings give the agent's session, `ANTHROPIC_AUTH_TOKEN` in an
`env` block, goes before the account's token, and Claude Code does not name it. Its refusal reads like the
account's own: take it out of the settings that agents read.) The attempt with a refused credential does not count. The
account is kept out of the choice for an hour, for requests of that model family, and the work goes on on
another account that is on and has room. When there is none the task is `blocked`, and its message says which
(see [Tasks](#tasks) above: "no account has headroom", "refused its last attempt"). `kfk check <slot>` says
whether the account answers now; `kfk auth <slot>` signs it in again.

**An attempt's note says "Claude Code sent no request: it did not read the token it was given"**
The agent's session was handed its account's token and did not use it: Claude Code said that it had nothing to
sign in with. That is a Claude Code in a mode that takes no token from its environment (`--bare` among
`agent_flags`, for one). Nobody refused the token, so the account is not kept out, and the attempt is judged by
the task's check like any other. Take the flag out. `kfk check -m <model> <slot>` does not use `agent_flags`: when
it says ok and the attempts still carry this note, the flags are the cause.

**An attempt's note says "Claude Code used a key of its own in place of the token it was given"**
The settings that the agent's session read name a key: an `apiKeyHelper` in your Claude Code settings or in the
repository's `.claude/settings.json`. Claude Code puts such a key before the token, so the agent ran on that
key and not on its account, and the server refused the key. That says nothing of the account, which is not kept
out; the attempt is judged like any other. Mend the key or take the helper out of those settings.

**`kfk check`: "slot login: REJECTED (...)"**
The login Claude Code has was refused, or there is none on this machine. The words in brackets are Claude
Code's own and name what to do ("Please run /login"). kfk cannot sign that login in: run `claude` and `/login`,
or add an account of your own with `kfk auth`. "Fix external API key" means the key that an `apiKeyHelper` in your
settings gives, which `/login` does not change.

**`kfk check`: "slot N: call failed (...)"**
The small call did not get as far as a verdict on the token. In the brackets is what Claude Code said first, or `no answer
in 60s`: then it was stopped. Is the network up? Does `claude -p hello` answer in a terminal? `kfk auth` makes the same call
before it stores a token, and where the call fails it says so and stores the token all the same.

**`kfk rm`: "the token of slot N may still be kept"**
The account is out of the pool, and the Keychain did not delete its entry: it is locked, as a rule. The token in it works
until it expires. Unlock the Keychain (`security unlock-keychain`) and take the entry away with the command that kfk
names. An account on an API key stays in such a case, as a key does not expire: `kfk rm N` again.

**`kfk auth`: "passed over slot(s) N"**
Slot N holds no account here, and a token or an API key in the Keychain all the same: another data home put it there (the
Keychain is one for all of them), or a data home that was deleted left it. kfk does not write over it by itself
and took the next free slot. If nothing uses it any more: a token is replaced by a sign-in into that slot,
`kfk auth N`. An API key is written over by nothing, and an API key is written over nothing
(`kfk auth --api-key N` is refused): there the entry has to go first. Only when you are sure that no other data home has
an account in that slot: `security delete-generic-password -s kfk -a slotN`. The Claude Console does not show a key a
second time.

**`kfk auth --api-key`: "passed over slot N: ... still runs on it", "... still runs on slot N"**
A node or an agent was started on that slot before its account was removed, and has not ended. An API key is put into
such a slot only when it has. Take another slot, or wait.

**`kfk auth`: "every slot from 0 to 99 is in use"**
All hundred slots hold an account, or a token without one (those are named in the line before). Name the slot
this account is to take: `kfk auth <slot>` replaces what is there, an account or a kept token. `kfk rm <slot>`
empties a slot that holds an account. (That is for a sign-in. For an API key do not remove an account that work runs on:
no node runs on a key, and an agent only when no subscription has room.)

**`slot N did not read back what was written (Keychain locked?)`**
Unlock the login keychain (`security unlock-keychain`) and repeat. Over SSH the keychain is usually locked.

**An account has the wrong label (a mistyped email)**
`kfk label <slot> <email>` gives it the right one. No new sign-in is needed; the token and the usage windows stay.
If it says "the Keychain could not be asked for the entry of slot N" or "the Keychain entry of slot N did not
take the label", the Keychain is locked (over SSH it usually is) and nothing was changed: unlock the login keychain
(`security unlock-keychain`) and repeat. "The token of slot N is not the one that was there before" means that
`kfk auth N` or `kfk rm N` ran at the same moment: look at `kfk accounts`, and give the label again if it is still
wanted.

**`NO TOKEN` in `kfk accounts`**
The Keychain entry is gone, or it holds an API key of the Claude Console where the token of a subscription belongs:
`kfk auth <slot>`.

**"The API key in slot N was turned off (...), which its owner mends"**
kfk took back your yes to paying for agents on that key, for the reason in brackets, and `kfk accounts` and `kfk status`
say it too. "The $20 that its owner said yes to are used up": that is all. "Invalid API key": the key was revoked or has
run out (`kfk auth --api-key N` takes another). "Credit balance too low": its organization in the Claude Console has no
credit. "agent_flags name --settings" and "Claude Code did not use it": another setting goes before kfk's. With that
seen to, `kfk on N --usd 20` turns it on again, in a terminal of your own, and `kfk run <task>` starts a task that was
blocked meanwhile.

**An API key is on, and no agent runs on it**
Agents go there only when no subscription has room for them, and the saved login goes first where no subscription is on.
After too many requests, a server that is busy, or a model that the key has not, the key is left alone for 15 minutes for
models of that family: `kfk accounts` shows it as `blocked@<family> FULL` and until when, and the attempt's note says why
(`kfk task show <task>`). A runner that was already at work when you upgraded from v0.0.49 or earlier does not know of
it: that holds for the task it has, and the next task gets a runner that does.

**A task says "waiting: what is left of the amount for the API key in slot N, beside what is set aside for the agents at
work on it, is less than one may cost"**
As much is set aside for each agent on the key as one may cost (`kfk config key_run_usd`), so your amount says how many
run at once. The task goes on when as much is free again, when no other agent is at work on the key, or when a
subscription has room. To let more run at once, give
a larger amount (`kfk on N --usd 100`, in a terminal of your own; it begins anew), or let one agent cost less
(`kfk config key_run_usd 5`: for those that start from then on, as one at work keeps the limit that it has).

**An attempt's note says "Claude Code ended it at $10, its limit on an API key (key_run_usd)"**
The agent had used as much as one may on a key, and its work was judged as it stood. If the task is worth more, raise the
limit (`kfk config key_run_usd 20`) before it runs again; or cut the task into smaller ones. Where the note names
`--max-budget-usd in agent_flags` instead, that is the limit to raise.

**`kfk check`: "slot N: not asked: an API key is paid by use, and is asked only by itself"**
A key is asked by `kfk check N`, without another slot and without `--model`. Where that says "is for its owner to
ask", the command was run by a node, an agent or a session of Claude Code (or in a shell that one of them started, which
has `CLAUDECODE` or `KFK_IN_SESSION` set): run it in a terminal of your own. The same goes for `kfk auth --api-key`.

**`kfk check`: "slot N: REJECTED (...): kfk auth --api-key N takes another key"**
The server refused the key: it was revoked or has run out. Make another in the Claude Console and enter it into the same
slot. "call failed (...)" is something else, and says nothing of the key: no network, no credit, or the limit that is
set for the workspace. "Claude Code did not ask kfk for the key" and "did not use the key" mean that it has another
credential that goes first, from settings that an organization manages: an `apiKeyHelper` or an `ANTHROPIC_API_KEY`. The
answer was then about that one. A bearer token (`ANTHROPIC_AUTH_TOKEN`) in such settings is one that kfk may not see.

**Usage shows `?` or looks old**
kfk learns usage when an account is used, and when it asks the account before a node is placed or while nodes
run. `kfk check` refreshes every account with one small call each; `kfk check -m fable` asks on a model, and shows
that model's own window too (`wk fable`).

**cos stopped at a limit: "You've hit your Fable limit"**
cos runs on fable (`cos_model`), and requests on fable count against a window of fable's own beside the weekly
one. That window can be full while the weekly one has room, and only a request on fable shows it. kfk asks every
account on fable before it starts cos, and moves cos off an account that is full for fable; while cos runs, diwan
asks the account it runs on again every `probe_fresh_s` (600 s), and at once when the limit first shows on its
screen, and moves cos when the answer says it is full. To see where each account stands: `kfk check -m fable`. To
move cos now: `kfk swap cos` (to the best other account) or `kfk swap cos <slot>` (which pins it there). When
diwan moves cos, the question on its screen after the limit ("What do you want to do?") is answered by the
restart; you need not answer it. When every other account is full for fable too, diwan does not move a running
cos, and the question stays on its screen: answer it (option 2 waits for the reset and goes on), or
`kfk swap cos <slot>`. diwan asks every account for it again, and tries again to place it, every `probe_every_s`
(30 minutes; not by itself when that is 0), and sooner an account that was not asked in time or gave no answer.
At its next start (`kfk up`, or a restart by diwan) cos goes to the account that resets first, and waits there. Or
set `kfk config cos_model opus`, which takes effect when `kfk up` next starts cos. While the question stays on the
screen and the account of cos says it has room, diwan asks that account again every `probe_fresh_s` (10 minutes;
its log says so), until it answers that it is full or the screen changes.

**`kfk up`: "no account answered about fable"**
kfk asked every account with one small call and got no answer that says how any of them stands, so it moved
nothing: each node keeps the account it is on. The reason in brackets is what the call printed first.
- `error: unknown option '--tools'` (or another option of the call): the Claude Code that kfk starts is older
  than the call. Update it (`claude update`), or point kfk at a newer one (`KFK_CLAUDE`). The call is
  `claude -p ... --model <model> --output-format stream-json --verbose --system-prompt ... --tools "" --no-session-persistence`.
- `no answer in 30s`: Claude Code did not answer in time. Is the network up? `kfk check` tells whether the tokens
  work at all.
- `API Error: 429 ...` without a usage limit in its words (too many requests at once, for one): it says nothing of
  how full the account is, so the account is not taken for full.

A token that is refused (`API Error: 401 ...`) gives no reason in brackets: such an account is counted apart
(`1 needs a sign-in`) and chosen last. When every account's token is refused, kfk says
`every account's token was refused (kfk auth <slot>: 0, 1)`; `kfk auth <slot>` signs an account in again.

Nothing is lost by it: kfk places nodes as it did before it asked, and asks again at the next start, once the
answers on record are older than `probe_fresh_s`. `kfk check -m <model>` asks again at once.

**`the token store cannot be read`**
The Keychain is locked (over SSH it usually is). kfk asked no account, moved no seat and took no pin off, because a
Keychain it cannot read is not one without tokens. It also starts no node: a node started now would have no token,
and would run on the saved login. `kfk up` says `cos is not started without its token`, `kfk orch start` is refused,
and diwan restarts no node that is gone (its log says so each round). A node whose window started just as the
Keychain locked waits in it, says `the token store cannot be read (...)`, and starts by itself once the store can be
read. No agent starts without its token either: a task whose turn has come says `waiting: the token store cannot be
read (...)`, holds no agent's place, and goes on by itself within a minute of the store being readable again. Where
macOS puts up its password dialog, kfk hears nothing before that is answered: until then the attempt keeps its
place, and its task says nothing. Where macOS refuses the entry of one account alone, the message names its slot,
and `kfk off <slot>` lets the task go on on another. Unlock the login keychain (`security unlock-keychain`) and run
`kfk up` again. With every account off (`kfk off`), kfk reads no token to place or start a node or an agent, and
they start on the saved login, locked Keychain or not.

**`no account that is on holds a token (kfk auth <slot>: 0, 1)`**
The accounts are on record, and their entries are gone from the Keychain, or hold an API key. kfk starts no node then: it would run on the
saved login, on record as an account's. `kfk up` leaves the fleet held, `kfk orch start` is refused, and diwan restarts
no node that is gone. A node that is up goes on, and keeps its session until a new one can start (diwan's log says so).
`kfk auth <slot>` signs one in, each account with a command of its own; then `kfk up` again. To run on the saved login instead, turn
every account off (`kfk off <slot>`).

**A node stays on an account that another has more room on**
That is on purpose. A node that runs is moved only when its account is at `node_max_util` (95%) for its model:
a move restarts it. A node that starts keeps its account unless another has at least 10 points more room, or fewer
other nodes on it. A pinned node (`kfk seat ls` shows `pinned` beside its slot) stays while its account has room;
`kfk seat auto <seat>` lets kfk choose again from its next start.

**A node did not move off a full account**
diwan moves a node only to an account that answered with room (below 80%, 15 points under `node_max_util`), and
moves a node at most three times an hour. When the screen of a node shows a limit but its account, asked, says it
has room, the node is not moved: the words on a screen are no proof. The account asked is the one the node runs
on (`kfk seat ls` shows the slot set for its next start, which may be another: `kfk seat set` and `kfk swap -n`
wait for that). When every other account had said how it stands and none had room, every account is asked for it
again only every `probe_every_s`. A node that diwan restarted three times in the last hour is not moved before the
first of those is an hour old: `kfk status` says so beside it (`diwan restarted it 3 times in the last hour, and
does not move it before ...`). `kfk check -m <model>` shows what each account says; `kfk swap <seat> <slot>` moves
it by hand.

## Web

**"the web interface did not start"**
The address is in use. `kfk config web_addr 127.0.0.1:7900`, then `kfk web start`. The reason is in
`<data home>/log/web.log`.

**A transcript page says the file is "neither on disk nor in the log archive"**
Claude Code deleted the file before it was archived. Set up the archive ([Log archive](logs.md)) so this cannot
happen again.

## Log archive

**`cannot run initdb`**
PostgreSQL's tools are not found. `kfk config pg_bin <directory that contains initdb>`.

**`PostgreSQL did not start`**
Read `<data home>/log/pg.log`. Common causes: the data home path is too long for a Unix socket (keep it under
about 90 characters), or a server from a previous run is still shutting down.

## Starting over

```sh
kfk down --stop --all     # nodes, agents, loops, diwan, the web view and the PostgreSQL of the archive
```

Your tasks, runs and history are the directory printed by `kfk status` as `data:`. Your settings are the file
that the last line of `kfk config` names: `settings.json` in that directory, or the file its link leads to
(`~/.config/kfk/settings.json` after an install). Moving the directory away gives you an empty kfk with every
setting at its default, the directory `kfk up` starts in among them: it asks again.

To keep your settings where the installer keeps them, run `kfk config --move-to ~/.config/kfk/settings.json` in
the new data home before anything else (a data home that has set nothing takes the file that is there). Where
an install came first and set the PostgreSQL directory there, which it says, `kfk config pg_bin --unset` takes
that out before the command. The installer does not take the file by itself: a data home is on record, and the
directory you moved away still goes by the file through its link. Give that directory a file of its own before
you run it again (`KFK_HOME=<old> kfk config --move-to <old>/settings.json`), since two data homes do not go by
one file. Where the file was in the data home itself, copy `settings.json` from the old directory into the new
one.

Tokens stay in the Keychain (`kfk rm <slot>` removes them). Task branches (`kfk/T*`) and worktrees stay in your
repositories until you delete them.
