# Architecture

kfk is one binary built from a workspace of small crates. Each crate does one thing, in small source files (the
rule for their size is in [Development](development.md#conventions)).

## Processes

```
kfk up
 ├─ tmux session "kfk"
 │   ├─ window cos   kfk _node cos ──▶ claude (interactive)
 │   ├─ window o1    kfk _node o1  ──▶ claude (interactive)
 │   └─ ...
 ├─ kfk _diwan       the round loop, every 30 s
 │   └─ claude -p ...   now and then, a question to an account: how full it is (kfk up and kfk orch start ask too)
 └─ kfk _web         the web view

kfk exec <ticket>    (run by an orchestrator, or by you; it watches the loop, it does not own it)
kfk _exec            nobody's child; starts runners as dependencies allow
 ├─ kfk _runner T8                     one per task: attempts, one after the other
 │   └─ kfk _attempt 311               one per attempt; it leads a process group, and these are in it:
 │       ├─ claude -p ...                the agent
 │       └─ bash -c '<check>'            then the check
 └─ kfk _runner T9  ──▶ ...

PostgreSQL           started by `kfk logs init|sync`; a private cluster in the data home
```

Every long-running piece is the same `kfk` binary started with a hidden subcommand (`_node`, `_diwan`, `_web`,
`_exec`, `_runner`, `_attempt`, `_statusline`); one short-lived one, `_launch`, starts an exec loop or a runner, and another, `_hook`, is what a node's Claude Code calls to tell kfk of its turns ([Sessions](sessions.md)). `_key` is what Claude Code
calls for an API key (its `apiKeyHelper`), and needs neither the store nor the settings. The exec loop,
and a runner started by `kfk run`, are started in a session of their own and as nobody's child, so they outlive the
terminal, the orchestrator and `kfk down --nodes` (a `kfk down` that takes the fleet down ends them in order, and `kfk up` starts the loops again: [Taking the fleet down](shutdown.md)). Being nobody's child matters: Claude Code, when it ends, ends every
process its commands started, however far down, and finds them by who started whom. So `kfk exec` and `kfk run`
start the process through `kfk _launch`, which starts it, says its process id and leaves at once; the command
then watches the process instead of waiting for a child. An orchestrator that is back after a restart, or with a new session, runs
`kfk exec` on its ticket again. One loop runs the work under a ticket: the loop that is running is on record
(the table `loops`), and the second command waits for it and prints the same summary.

A loop runs for as long as its ticket has work, which can be weeks, and an upgrade puts another file where the
binary is. So **a loop goes on as the kfk that is installed.** It knows which file it was started from (whoever
started it says so, in `KFK_STARTED_AS`), and looks at that path in every round. Another file that has stood there
for two seconds is asked, in the next round in which none of the loop's runners is at work and the fleet is not
held, whether it takes the loop over: `kfk _exec <ticket> <jobs> --fits`, which a kfk answers with
`kfk <version> takes the loop over` once it has opened the store and read the settings. That file is then put in
the place of the loop's process, with what the loop was started with and on the data home the loop has open. The
process stays the same one, by its id and by when it started: its record in `loops` holds, a `kfk exec` that waits
for the loop waits on, and `kfk down` and `kfk up` find it as before. The kfk that took the loop over says so on
the ticket (an `exec-renewed` event, with its version). A file that does not give that answer is not gone on as: a
kfk of before v0.0.28, which does not know the question; one that cannot read the settings file; a file that is no
kfk, also one that ends well. The loop then stays the kfk it was, says why on the ticket (`exec-not-renewed`) and
in its log, and asks again only when yet another file is there. One step has no guard: a kfk that gave the answer
and then stops before its first round (the settings file was changed in that moment) ends the loop. Its log says
why, `kfk status` counts its tasks among those that can start with no loop to run them, and `kfk exec <ticket>`
starts it again. Between a loop and the kfk it goes on as there is only that command line, the data home in
`KFK_HOME`, the file in `KFK_STARTED_AS` and the record in `loops`; so none of them is changed in a way that an
earlier loop would not fit.

What does not go on as the installed kfk: a loop for as long as one of its runners is at work, so one that is
never without a runner stays the kfk it was; a runner, which is the kfk it was started as until its task has its
verdict (one that waits for a settings file it cannot read keeps its loop from going on:
[Troubleshooting](troubleshooting.md#tasks)); a loop that a kfk of before v0.0.28 started, which does none of
this and stays that kfk until it ends; and the keeper, the web view and the nodes, which are started again by hand
after an upgrade ([Development](development.md)).

All of them share state through one SQLite file in WAL mode. There is no server between them. The concurrency gate
and the account choice run inside a single `begin immediate` transaction, which is what makes parallel runners
safe. Settings are not in that file: each process reads them from `settings.json` in the data home, which is the
file or a link to where it is kept ([the settings file](#the-settings-file)).

A node is placed on an account by what the accounts answer when they are asked: one small `claude -p` per account
and model family, 8 at a time, each for at most 30 seconds and all of them for at most 60 (`kfk_engine::probe_many`).
The questions are asked outside any transaction, and each answer is written in one
(`Store::record_probe`); a question that the 60 seconds cut off before it was put is not written. The choice is
`kfk_usage::pick_node`, a pure function of what is on record ([accounts](accounts.md#for-a-node)). Each question
leads a process group of its own, which a Ctrl-C at the terminal does not reach; kfk's handler of SIGINT and
SIGTERM stops the questions that are running (`kfk_engine::stop_questions`), and then kfk ends as it would have.

## Crates

| Crate | One thing | Depends on (kfk crates) |
| --- | --- | --- |
| `kfk-util` | Small helpers: time, formatting, tables, slot lists, the data-home rule | – |
| `kfk-usage` | Usage windows per account; choosing an account: for an agent the one with most headroom, for a node by what the accounts answered (`pick_node`) | – |
| `kfk-route` | Model and effort for an attempt, from a ladder | – |
| `kfk-spend` | Folding a transcript into hourly token spend | – |
| `kfk-roles` | The role prompts in `roles/`, compiled in | – |
| `kfk-stream` | Parsing what a `claude -p --output-format stream-json` run left behind | usage, util |
| `kfk-token` | Reading a token back from a sign-in transcript; the vault (Keychain); which secret may be handed to a session as its token (`secret.rs`) | – |
| `kfk-store` | The SQLite store: accounts, seats, tasks, runs, sessions, events; and the settings file | usage, util, stream |
| `kfk-report` | Delivery and token numbers, and how full the accounts' limits were, over a period | store, usage, util |
| `kfk-engine` | One attempt: worktree, prompt, launch, timeout, check; the task runner; the executor of everything under a ticket; the removal of the worktrees of closed tasks (`tidy.rs`); where every open milestone stands, by the rule a loop starts tasks with (`stand.rs`); the small calls that ask an account whether it works (`ping`) and how full it is (`probe`) | store, stream, route, roles, token, usage, util |
| `kfk-land` | Which finished work is ready to go to the main branch, asked of git on this machine: whether the milestone is done (`judge.rs`), who made its commits, by the logs of the branches (`logs.rs`, `whose.rs`), what they do not show (`content.rs`), what goes along with another milestone (`along.rs`), what has no branch on record (`loose.rs`), as whom it is to be sent (`whom.rs`), and what GitHub has of it (`there.rs`, asked through `gh` by `hub.rs`). Git is asked about all at once (`git.rs`, `history.rs`) | engine, store, util |
| `kfk-logs` | The PostgreSQL archive: find files, sync incrementally, read back | store, util |
| `kfk-diwan` | Nodes in tmux, asking the accounts and placing a node on one (`warm.rs`), account moves, the round, the daemon, the status line, the notices to the owner (`notice.rs`) | engine, logs, spend, roles, store, token, usage, util |
| `kfk-term` | A terminal on a node: who may open one, the wire messages, a tmux client on a pty | – |
| `kfk-web` | View models, Maud pages, Axum routes, the terminal's WebSocket, the server | diwan, engine, logs, report, store, term, usage, util |
| `kfk-cli` | The `kfk` binary: argument parsing and one small file per command group | engine, logs, diwan, web, report, store, token, usage, util |

The lower crates are pure: they take values and return values, which is why they can be held to 100% line
coverage. Code that touches the outside world (tmux, the Keychain, PostgreSQL, sockets, process spawning) is kept
in a few named files; see [Development](development.md).

`kfk-web` reaches tmux, the daemon and PostgreSQL only through a small `Probe` trait, so every page can be rendered
in a test without any of them.

## The data home

```
<data home>/                    default ~/.kfk
├── kfk.db  kfk.db-wal  kfk.db-shm    the store
├── settings.json               kfk's settings: what was set; every other key is at its default. After an
│                               install a link to the file, which is kept in ~/.config/kfk/settings.json
├── runs/<run id>/              one directory per agent attempt
│   ├── prompt.md                 exactly what the agent was given
│   ├── stream.jsonl              everything it printed (stream-json)
│   ├── result.md                 its last words
│   ├── check.log                 the check's output
│   └── kfk.log                   what the attempt's own process had to say (normally empty)
├── wt/T<n>/                    the git worktree of task T-<n> (branch kfk/T<n>); a sub task's is T<n>.<m>; one that
│                               `kfk task new-worktree` gave it is T<n>-2 (branch kfk/T<n>-2), T<n>-3, ...
├── work/T<n>/                  the working directory of a task that has no repository
├── nodes/<seat>.settings.json  the Claude Code settings a node is started with (Claude Code's, not kfk's)
├── log/                        diwan.log, web.log, pg.log, exec-M<n>.log, T<n>.log, T<n>.worktree.log (git's last)
├── done-M<n>.log               the check output from `kfk task done`
├── pg/                         the PostgreSQL cluster of the log archive
├── .s.PGSQL.<port>             its socket
└── diwan.pid  web.pid
```

Nothing in `runs/` is ever deleted by kfk. Worktrees stay until `kfk tidy` removes those of closed tasks
([Tidying](diwan.md#tidying)), or you remove them:

```sh
git -C <repo> worktree remove ~/.kfk/wt/T12 && git -C <repo> branch -D kfk/T12    # and T12-2, if there is one
```

Outside the data home, kfk writes three things: the pointer `~/.config/kfk/home`; the settings file, where the
installer or `kfk config --move-to` keeps it (`~/.config/kfk/settings.json` after an install; `kfk config` says
where); and Keychain entries (service `kfk`). Claude Code keeps its own transcripts in `~/.claude/projects/`.

## The settings file

`<data home>/settings.json` is one JSON object that names the settings that were set. The defaults are in the
binary (`crates/kfk-store/src/defaults.rs`), and a key the file does not name is at its default: so a default that
a later version changes reaches a data home that never set it. What a user sees of the file is in
[Configuration](configuration.md).

The file may be kept somewhere else, and `settings.json` in the data home is then a link to it
(`kept::keep_at`, behind `kfk config --move-to`): the installer keeps it in the config directory. No process
looks for settings anywhere but in its data home, so a data home without such a link reads no other's file, and
a kfk of an earlier version that is still running finds the file as before. Moving it is two steps, in the order
that leaves the settings whole when it is cut short: the file is written at the new place, and then the link
takes the place of the data home's file by one rename. It is done inside a write transaction of the store, as
every change of the file is.

The store reads it. Opening the store reads the file, and fails when the file cannot be understood, one with
nothing in it included: that is what stops a command. A file that is not there, or cannot be understood, is looked
at again for about a tenth of a second before that is taken as so: an editor that saves by renaming the old file
away (vim) leaves no file for a moment, and then an empty one, and a kfk that read either would run on the
defaults, or write a file that names only its own change. A link is followed; one that leads nowhere is an error. After that, every read of a setting first looks at the file
(which file it is, when it was written, how long it is) and reads it again when that has changed, so a process
that runs for days sees a change without a restart. If the file has changed into something that cannot be
understood, such a process goes on with the settings as it last read them and writes one `settings` event; one
that would start another kfk does not start it meanwhile, since it would stop on the file at once: a runner begins
no attempt and the exec loop starts no runner until the file can be read (step 3 of an attempt, below). A file
that names a setting of a later kfk is such a file to an earlier one that is still at work after an upgrade. A
loop of v0.0.28 or later gets over it by itself: once its runners have ended it goes on as the kfk that is
installed ([Processes](#processes)), which reads the file. A loop of an earlier kfk waits until it is ended and
started again, and so does a runner of an earlier kfk that has an attempt still to begin
([Troubleshooting](troubleshooting.md#tasks)). diwan
and the web view open the store anew for each round and each request, so they stop on such a file like a command
does, and take it up again when it is right. So does the process in a node's window when its session has ended:
it tries every five seconds until it can put the exit on record, and keeps the window meanwhile.

A write (`kfk config`, `kfk up` saving the directory, a number set on the Settings page) reads the file as it is at
that moment, changes the one key, writes the whole file under another name, through to the disk, and only then
renames it into place (where the file is a link, beside the file it leads to and onto that file, so the link stays),
all inside one write transaction of the store. Two kfk that write at once take turns, and a reader sees the old file
or the new one, never half of one and never an empty one; after a power cut the file is one of the two as well. A
value is checked against the kind of its setting before it is written, by the same rule the file is read with, and a
number is brought to its one spelling (`settings::value_of`).

A change that the Settings page asks for goes through `tune` in the store, which says what a page may change: one
of the number settings of that page, to a whole number within the limits of that setting (`tunable`), and only
where the switch `web_settings` is on in the file as that transaction reads it (the web view asks the switch
first; a press that then waited for the store while the switch was turned off is refused here). It writes an
event of the kind `config` in that same transaction, before the file: an event that cannot be written leaves the
file as it was, and a file that cannot be written takes the event back with it. (A commit that fails after the
file was written leaves the number in force and unrecorded, and the page then says that an error stopped the
change, and to look. A web view that is ended after it has written the file and before the commit leaves the same;
it has no answer to give, and the row says that the web view is not answering.) A number that is in force already
is neither written nor recorded. `kfk config` does not come this way: it takes every setting and any number, and
records nothing.

Before there was a file, settings were rows of the table `config`. The first open of such a data home carries
them into the file, in a write transaction, and puts a mark in the table (the row `_carried_to_settings_json`).
The mark, not the file being there, says that it was done: an installer or a hand may have made the file first.
Whether the mark is there is looked at once, inside that transaction, which is the store's turn to write: of two
kfk that start at once, the one that waited finds it done. What the file already names stands, and the rows fill
in the rest. A row that is no setting, or does not fit its kind, is not carried and is named in a `settings`
event; a row whose value is NULL, or whose name or value is no text, set nothing and is left without one. The old
rows stay, for a kfk of before that is still running, and this kfk does not read them again. They stay as they
were but for one kind: a row under a name that a setting had before is renamed in the table, at every open
(`schema::RENAMED`), unless a row under the name of now is there already. A new data home goes the same way with
no rows: its first open makes the file, `{}`, and sets the mark.

A setting that was renamed is read under the name it has now, from the file (`schema::RENAMES`) and from the old
rows (`schema::RENAMED`); see [Development](development.md#conventions).

## The store

`<data home>/kfk.db`, created and migrated on open. Open it read-only with `sqlite3` at any time.

| Table | Rows | Notes |
| --- | --- | --- |
| `config` | `k`, `v` | Not where settings are any more: those are in [the settings file](#the-settings-file). The table holds the rows an earlier version wrote (the keys that were changed then), kept as they were but for a row under a name that a setting had before, which is renamed (`schema::RENAMED`), and the row `_carried_to_settings_json`, the mark that they were carried into the file (its value is the file's path). A data home that this kfk made has only that, and `_starts_noted_since`: since when kfk notes where the branches of tasks begin. |
| `accounts` | `slot`, `label`, `minted`, `off`, `windows` (JSON), `asof`, `probed` (JSON), `kind`, `paid_after`, `paid_usd`, `paid_to`, `unpaid` | Slot `-1` is the saved login. No tokens. `kind` is `sub` (a subscription's token); `key` is an account on an API key (`kfk auth --api-key`): it counts as off whatever `off` says, which keeps nodes and questions from it, and agents go to it by its owner's yes alone (`paid_after`, `paid_usd`, `paid_to`), which ends whenever `off` is written; `off` is 1 for it too, so that a kfk from before, which does not know the column `kind`, chooses it for no agent and no node either (its `kfk check`, `kfk as`, `kfk on` and `kfk auth <slot>` do not know the kind: before you go back to one, take the account out with `kfk rm`). A window of one model family is kept as `<name>@<family>`. `probed` is what the account said when it was last asked about each model family: `{"fable": {"at": <time>, "state": "ok", "util": 32}}`, the state one of `ok`, `full`, `auth` (its token was refused) and `failed` (no answer), and `util` how full the account was for the family when it answered (its fullest window that binds the model, in per cent; not there for `auth` and `failed`, nor where a kfk from before wrote it). A new sign-in forgets both. The last four are for a key: its owner's yes to paying for what agents do on it (the last run there was when it was given, up to how many dollars, and the address that the key may be sent to), and why kfk took that yes back. `kfk on <slot> --usd <dollars>` gives it, and a trigger ends it whenever `off` is written, so that `kfk off` and another key in the slot end it also in the hands of a kfk from before. |
| `seats` | `seat`, `role`, `slot`, `sid`, `pid`, `born`, `since`, `ctx`, `model`, `effort`, `state`, `restarts`, `idle_since`, `note`, `pinned`, `stuck`, `compactions`, `compactions_seen`, `renew`, `renew_why`, `handoff`, `handoff_at`, `handoff_sid`, `handoff_old`, `said`, `said_at`, `told`, `told_at`, `turn`, `wound` | One per node name ever used. `pid` is the node's Claude Code and `born` when that process started. `state` is `up`, `stopped`, or `down` for a node that `kfk down` stopped (`kfk up` starts it again if it owns open work). `compactions` counts how often the session the seat has now was compacted, and `compactions_seen` how often it had been when a turn of its node last began or ended (the difference is the turn's own); `renew` is where the replacement of that session stands (0 none, 1 due, 2 the node was asked for its hand-off, 3 it wrote it, 4 its turn has ended and diwan starts the new session) and `renew_why` the reason, which the new session is told; `handoff` is what the last session left for the next (`kfk handoff`), `handoff_sid` the session it was written in, and `handoff_old` 1 once a session was replaced that wrote none; `said` and `told` are the last thing the node said as a turn ended and was told as one began ([Sessions](sessions.md)); `turn` is since when the node has been in the middle of a turn, by what its hooks say (empty between turns), and `wound` the hold on the fleet that the node was told of in the middle of a turn ([Taking the fleet down](shutdown.md)). `slot` is the account for the node's next start; the one it runs on is that of its open session. `pinned` is 1 when its owner named the slot (`kfk swap <seat> <slot>`, `kfk seat set`); `kfk seat auto`, a fresh orchestrator and the removal of its account set it back to 0. `stuck` is when diwan last asked every account for the node at its limit and found no place for it; it is cleared when the node starts or is put on a slot, and when its account answers that it is below the limit. |
| `tasks` | `id`, `parent`, `owner`, `title`, `spec`, `dod`, `chk`, `repo`, `base`, `class`, `model`, `effort`, `timeout_s`, `max_attempts`, `deps`, `status`, `attempts`, `runner`, `result`, `said`, `created`, `updated`, `kind`, `num`, `label`, `old`, `tests`, `eval`, `paused`, `tree`, `reviews` | One row per ticket of any kind. `id` is the store's own key and is never shown; `label` (`G-1`, `M-2`, `T-3`, `T-3.1`) is what people and nodes use, and `old` is the label a v0.0.1 stream had. `deps` holds keys. `tree` counts which worktree of its own the task is on (0: `T3`, 1: `T3-2`). |
| `runs` | `id`, `task`, `attempt`, `slot`, `model`, `effort`, `pid`, `pid_start`, `work`, `runner`, `runner_start`, `mark`, `status`, `started`, `ended`, `dir`, `wd`, `check_rc`, `pending_since`, token counts, `cost`, `turns`, `note`, `kind`, `src`, `allowed` | One per attempt. `kind` is the kind of the account it began on, and `src` where Claude Code said that its session had its key from (`none`: from no key, it ran on a token or a login); empty where that is not known. `allowed` is up to how many US dollars an attempt on an API key may cost. `pid` is the attempt's own process (`kfk _attempt`) and `work` what it has at work, its agent and then its check; each with when it started. Status: `running`, `pass`, `fail`, `limit`, `error`, `lost`, `paused` (stopped when its ticket was paused). |
| `sessions` | `sid`, `seat`, `role`, `slot`, `model`, `effort`, `started`, `ended`, `path`, `bytes_done`, `last`, `kind` | Every Claude session a node has had. `kind` is the kind of the account it began on. |
| `spend` | `sid`, `hour`, token counts, `turns` | Node tokens by hour. |
| `loops` | `task`, `pid`, `born`, `jobs`, `down` | The loop of `kfk exec` that runs the work under a ticket: its process, when that started, and how many runners at a time it was asked for (0: as many as `max_agents` allows). A second `kfk exec` on the ticket joins it. A loop takes its record off when it ends by itself. One that is ended otherwise leaves it: `down` is 1 for a loop that `kfk down` ended, and for one that `kfk up` or `kfk down` found gone with the whole fleet. `kfk up` starts again every loop whose process is gone and whose record has that mark, or whose process started before the machine did; the record of any other loop that is gone is taken off. |
| `hold` | `one`, `since`, `how`, `pid`, `born`, `marks` | At most one row: the fleet is held, since when, and what `kfk down` was told of the agents (`stop`, `finish`, or `idle` when none was at work). While it is there no task is taken and no attempt begins; `kfk up` takes it off ([Taking the fleet down](shutdown.md)). `pid` and `born` name the `kfk down` that last held it (its process, and when that started), for which a `kfk up` that lifts the hold waits; `marks` is 1 where the `kfk down` that set the hold marks the loops it ends, and empty in a hold that a kfk before v0.0.22 set, after which every loop that is gone is started again. |
| `model_windows` | `model`, `slot`, `window` | How many tokens a model takes on an account, under the name the model was started or asked with: as the account answered when it was asked about the model, and as the status line of a node that ran so said. A session is taken up only where it fits that ([Sessions](sessions.md#where-a-session-fits)). |
| `limits` | `slot`, `win`, `hour`, `high`, `last`, `resets` | How full a usage limit of an account was in an hour (`hour` × 3600 is its beginning): the highest and the last reading in per cent, and when the limit begins anew, by the last one. `win` is the name of the window as in `accounts.windows`. Within one window a lower reading than the last one is taken only from an account that was asked: any other can be an old one. A new sign-in in the slot ends what was read before; what still runs there on the token from before goes on reporting under the slot until it has ended or was started again. The rows of an account that is removed go under a number of its own below -1. About 9,000 rows a year for each limit of an account that is in use around the clock. |
| `landings` | `task`, `repo`, `top`, `branch`, `sha`, `at` | The branch a milestone was integrated on, one in each repository (`kfk task branch`): the git directory that the repository's worktrees share, by which it is known; where a person finds it; the branch, the commit it was at, and when that was put on record. |
| `starts` | `task`, `repo`, `branch`, `sha`, `at` | The commit a branch of a task's began at, noted when kfk makes the branch: what it had then did not come with the task. A second branch of a task (`kfk/T1-2`) begins at the work on the first, so there the start of the first one counts. The repository as in `landings`. A branch that somebody else made has none, and one of kfk's can be without (the runner died before it was noted); git's log of the branch has the last word. |
| `notices` | `what`, `since`, `seen`, `sent`, `tried` | What diwan found wrong with the fleet as a whole (`fleet`, `tmux`, `limit`, `node:<seat>`): since when it lasts (empty once a round no longer saw it), when a round last saw it, and when it was said to the owner and last tried. By it a trouble is said once ([Notices](diwan.md#notices)). The webhook is not here: it is in the Keychain. |
| `events` | `id`, `ts`, `task`, `actor`, `kind`, `data` | The append-only log: adds, notes, results, starts, stops, swaps, rotations, sessions that were replaced (`renew`) and what they left (`handoff`), a settings file that could not be read (`settings`), a number setting that was changed on the Settings page (`config`), a branch put on record or taken off it (`branch`), and a loop that went on as the kfk that is installed, or did not (`exec-renewed`, `exec-not-renewed`). |

Times are Unix seconds. Rows in `tasks`, `runs`, `events` and `limits` are never deleted.

```sh
sqlite3 -readonly ~/.kfk/kfk.db \
  "select class, model, count(*), sum(status='pass') from runs join tasks on tasks.id=runs.task group by 1,2"
```

## One attempt, step by step

1. The task is taken (`todo` → `running`), exactly once even if two try, **in the name of its runner**. Whoever
   starts the task (`kfk run`, or the exec loop) starts the runner process first, held at a gate, then writes that
   process's id, and when that process started, into the claim itself, then opens the gate. (An id alone is given
   out again by the system; with the start it names one process for good. The same is recorded for each agent and
   check.) So a running task has a runner from its first moment,
   and a runner that finds the task is not its own (someone else was quicker) leaves. From then on every write the
   runner makes (beginning an attempt, its waiting note, its verdict) is accepted only while the task is still
   running under its name; a verdict that comes late is dropped and put on record as a `late-verdict` event.
2. It asks the store for a slot: if fewer than `max_agents` runs are live and an account has headroom (the saved
   login, where it is the only account, is given as it is), a `runs` row is inserted and the slot returned, in one
   transaction. The row says which account, model and effort.

   Only where no subscription has room, an account on an API key is looked at, in the same transaction: the first that
   its owner said yes to (`accounts.paid_after`), that this task's runner does not leave alone, and that has
   `key_run_usd` left of its amount that is not set aside. Less than that is given out only where nothing else is at
   work on that key: then it is the last of the amount. What the attempt may cost goes on its row (`runs.allowed`),
   and stays when the setting changes. What is spent is the cost that Claude Code gave for each attempt since the yes.
   For one that was cut off before it gave any, it is its tokens, as input-token equivalents at 10 dollars a million
   and with 1000 output tokens added for each message; and a dollar where it had said nothing. For each attempt at
   work what it may cost is set aside, which is where Claude Code ends it (step 5); for one that was stopped, until a
   minute after that, by when what it used is read. The next key takes the task where too little is free of the first
   one's amount; where that holds for all of them, the task says `waiting: what is left of the amount ...`, whatever
   `capacity_wait_s` is, and holds none of `kfk exec`'s places, up to `max_agents` such tasks. Where the amount is
   used, the yes is over, and the store keeps why: at the end of the attempt that used it up, or here. Before a task
   goes to a key, or waits for one, it goes back to an account that had refused it and has room again, which a runner
   that does not wait would not do otherwise (step 8). `kfk on <slot> --usd <dollars>` gives the yes.
3. The runner decides where the attempt works, from the task as it is now, and puts that on record with the attempt:
   the task's worktree, which it creates if it is not there, or a plain directory. This comes before the attempt has a
   process, and the attempt's process makes no worktree itself: a stop reaches that process and all it has started,
   and a `git worktree add` that is stopped half-way leaves half a worktree. A stop does not reach the runner, so git
   is left to finish.

   A worktree that is not whole is not worked in. Git keeps a lock on a worktree while it makes it (a file
   `locked` among the worktree's administrative files, which the `.git` in the worktree names), from before the
   directory is there until the last file is in place; the worktree's index is the last thing it writes, just
   before it takes the lock off. That lock says `initializing`. A git that is killed outright in the middle leaves
   it. A git that is asked to stop in the middle takes apart what it made, the lock first and then the other
   administrative files, and can be cut short over that. So a worktree is whole when git's own lock is off and none
   of `HEAD`, `commondir`, `gitdir` and `index` among its administrative files is missing or empty (any other lock is
   somebody's who wants it kept, and does not matter); when those files are its own (a copy of a worktree has the
   original's); and when they are in the repository the task names (a task that was filed against another one and
   corrected does not go on there). Anything else in its place is not worked in. What this cannot tell: a worktree
   of which some files are gone (a `git worktree remove` that was cut short) from one whose agent deleted them. And
   git takes its lock off before it runs a `post-checkout` hook of the repository: the files are all there, and the
   hook is not waited for.

   Git's words go into a file (`log/T<n>.worktree.log`), not into a pipe to the runner: a git whose runner dies would
   end over the next word it has to say, and take the worktree apart.

   A runner that finds its task's worktree not whole waits, before it asks for a slot, and says what it waits
   for: the git of an earlier attempt's runner may still be at it (the task was stopped and resumed meanwhile, or
   that runner died). It waits `worktree_wait_s`; then the task is set `blocked` and told what to do. Nothing is
   decided while the task is paused or an earlier attempt of it is at work, and the time starts again afterwards;
   it does not run while the machine sleeps. A worktree that turns up unfinished only when the attempt's place is
   decided is waited for in the same way. An attempt that never had a process (no place for it, or kfk could not be
   started) is on record as `error` and is not counted. Neither is one whose process was started and ended before
   it had put itself on record (step 4): the kfk that was started for it could not begin, for example because the
   settings file broke in the moment between the runner's look at it (below) and that start.

   Nor does a runner ask for a slot while it cannot read the settings file: the attempt's process would stop on
   it, as every kfk does that starts then. It waits, and the task says what it waits for (`waiting: ` and the
   error); it looks again every second and a half, after the wait for the worktree and after every other wait,
   and once the file can be read, what it waited for is taken off the task and it goes on, on the rung of the
   ladder the attempt was to have. A task that is taken away meanwhile is left. The exec loop, likewise, starts no
   runner while it cannot read the file: what is ready stays `todo` and nobody's, no death is counted against it,
   and the loop does not end over it.

   Nor while the token store cannot be read, once an attempt of the task found it so: that attempt started no
   agent, is on record as `error`, and is not counted. The runner holds no agent's place meanwhile, and the task
   says `waiting: the token store cannot be read (...)`. The store is looked at again after two seconds, then after
   twice as long each time, up to a minute. With every account off no token is needed, and it goes on at once.

   What cannot be worked in is left as it is, and the task is given another: `kfk task new-worktree` counts up which
   worktree of its own the task is on (`tasks.tree`); the next attempt makes that one (`T<n>-2`), on a branch of its
   own (`kfk/T<n>-2`). Where the work of an earlier attempt is still there (as below: its branch, or what its worktree is
   on), the command makes the branch at once, at that work, so that what is based on it has the work also if the task
   never runs again; what is committed on that branch or in that worktree afterwards is in neither. Otherwise the next
   attempt makes it, at the base as it is then. The branch begins where the branch is that an attempt of the task worked on last, by what is on
   record of the attempts (another data home's tasks have the same names; a worktree that is seen to be of another
   repository does not count); where that branch is gone, at what its worktree is on; where there is neither, at the
   task's base. Open tasks of the same repository whose base was one of the task's branches get the new one where they would
   begin at their base by their own record, not by a branch's name: one whose branch is there already is moved too, and
   that branch is worked on as it is. Those that have begun on work of their own keep the old one. It is refused for a worktree that is whole; a message advises it only where
   something is in the worktree's place, or git has the place or the branch on record for a worktree. This command
   moves or removes no worktree, and changes nothing of what git has on record of one; the one command of kfk's
   that removes worktrees is `kfk tidy`, which has git remove those of closed tasks ([Tidying](diwan.md#tidying)). A passed task's result names what the worktree
   it worked in is on when its check has passed.

   `git worktree add` is tried again for some seconds when it fails, for as long as the attempt is wanted: several at
   once in one repository can fail over one another's first moment. The branch gets no upstream (setting one writes
   the repository's configuration, which several at once contend for).

   What kfk itself said had kept a task from running (what it waited for, why it could not run it) is taken off
   the task when an attempt of it begins; the store marks kfk's own words (`tasks.said`), and what a person or an
   orchestrator wrote stays, until kfk has something to say there itself.

   Nor is a repository taken for a plain directory, in which the agent would work on the repository's own files,
   or for another repository around it: where the repository a task names is not there, git does not accept it
   or passes over it, or git cannot be run, the attempt is ended with that reason and the task set `blocked`. A
   task that has a worktree whose repository has gone does not go on in a plain directory.
4. The runner starts the attempt as **a process of its own**, `kfk _attempt <run>`, and waits for it. That process
   puts itself on record as the attempt's (its process id, and when it started); only the first to do so for a
   run is the attempt, so a second one would leave at once. It leads a process group, and the agent and the check
   run in that group: whoever has to stop the attempt reaches all of it by the one process on record. Everything
   below is done by that process. It writes the prompt to `runs/<id>/prompt.md`: the agent role, the task's
   spec, done-when and check, and, after a failed attempt, the tail of that attempt's check output.
5. `claude -p --model <m> --effort <e> --output-format stream-json --verbose <agent_flags>` runs in the worktree
   with a clean environment, the prompt on standard input, output to `stream.jsonl`. Unless `agent_background` is
   `on`, it runs with Claude Code's background work, scheduled tasks and workflows turned off
   (`CLAUDE_CODE_DISABLE_BACKGROUND_TASKS=1`, `CLAUDE_CODE_DISABLE_CRON=1`, `CLAUDE_CODE_DISABLE_WORKFLOWS=1`): a
   session that background work wakes again after it has answered stays on until its time is up. It starts with no
   MCP server (`--strict-mcp-config`) unless `agent_mcp` is `on`, with the built-in tools a task is done with
   (`--tools`, from `agent_tools`) and with a short list of skills (`agent_skills_list`): what a session starts
   with is sent again with every step
   ([what an agent starts with](configuration.md#what-an-agent-starts-with)).

   On an account that is on an API key, `--settings` comes last, with the helper that hands over the key (`kfk _key
   <slot>`) and the address that its owner said yes to. The same settings name as empty every other credential that
   the settings of a repository could put beside the key (`ANTHROPIC_API_KEY`, `ANTHROPIC_AUTH_TOKEN`,
   `ANTHROPIC_CUSTOM_HEADERS`), so an agent on a key sends no header of its owner's either. Before it comes
   `--max-budget-usd`: what the attempt may cost by its row (step 2), or a smaller one that `agent_flags` name. Claude Code ends the session after the step that reaches it. No agent is started there without
   a yes, nor where `agent_flags` name `--settings` (Claude Code reads the last one only) or no key is kept: the run
   is marked `limit`, uncounted, and in the last two cases kfk takes the yes back. Where the yes was given anew after
   the attempt had begun, the run ends as an `error`, uncounted, and the next one begins at once under the new yes.
6. If it runs past the time limit, it is stopped, with everything it has started (an agent's tools run in sessions of
   their own) and with what has come into the attempt's process group since it started (what a script that has ended
   left in the background has no starter to be found through). They are asked, given ten seconds, and then made to. A
   check that runs past its own limit (step 9) is stopped the same way.
7. The stream is parsed: tokens, cost, turns, usage windows, and whether it ended on a limit or an auth error. The
   windows are stored on the account. A session that was woken again prints one result per turn: the last one's
   `modelUsage` and cost cover the whole session, per model, and the turns add up; what followed the last result (a
   session that was cut short) is counted from its messages, once each, its output as a lower bound.
8. On a limit or auth error (or before step 5, where the account holds no token): the run is marked `limit`; the
   runner does not count the attempt, and step 2 repeats with that account left out. A runner tries each account once.
   When none is left and it waits (`capacity_wait_s`), or when another attempt of the task has failed its check since,
   it goes back to an account once the refusal there is over (15 minutes where the server named no window, an hour
   after an auth error for a model of the same family), and only once to one where the attempt had worked before it
   was refused with no window named. The saved login is left out so too, where it is the only account: then the task
   has none, and is set aside or waits.

   On an API key the end is read from what Claude Code reports of the error (its kind and its status), and not from
   words, but for one: a prompt that is too long, which it reports as it does a limit of the organization. What is the
   task's own goes on to the check: that one, an answer that is too long, a request that is too large, and a session
   that reached `key_run_usd` (one that had the last of the amount, which was less, is marked `limit`, uncounted). No other error of the API does, since the next attempt would run on a dearer model: the run is marked
   `limit`. After too many requests, a server that is busy or is not reached, a model that the key has not, or a key
   that could not be read or handed over, the key is left alone for 15 minutes for models of that family. Anything
   else (a refused key, no credit, a limit of its organization, an error that kfk does not know) turns it off: kfk
   takes the yes back and keeps why. A key has no usage windows; the only one that is kept for it is that mark. A key
   that is repeated in what the attempt printed is covered in its files, and what a run used is read from them also
   where its runner has died.
9. Otherwise the check runs in the worktree, output to `check.log`. It can use what the agent left running.
10. Exit 0: the run is `pass` and the task `done`, in one write, so that a process that dies at this point leaves
    either both or neither. Exit 75, "not yet": the run is marked as waiting (`runs.pending_since`), which frees its
    place among the agents and on its account, and the check alone runs again every `check_retry_s`, in sleeps that
    a stop or the task being taken away ends at once, until it says something else or `check_wait_s` is up. Then,
    and at once on exit 69 ("what it needs is not there"), the run is `fail` with that exit code and the task
    `blocked` with its attempt uncounted, in one write: no dearer model would mend it. An attempt whose task was
    taken away while its check waited ends `lost`, without a word. Anything else: the run is `fail`, and the runner
    goes on one rung up until `max_attempts`.
11. If the attempt left something running, the attempt's note says so (`left running: postgres (4711)`). Nothing
    of it is stopped. See [what an attempt leaves running](#what-an-attempt-leaves-running).

The attempt's process gives the verdict itself, and the runner reads from the store what became of it. One that
ends without a verdict (it was killed, or could not start the agent) is cleared up by its runner: what it left at
work is stopped, the run is marked `error` with the reason, and the task is set `blocked` (but it waits where the
token store could not be read: step 3). One that ended before
it had put itself on record started no agent and left nothing at work. Its run is marked `error` with the last
lines of what it said (five at most, from `runs/<id>/kfk.log`, which the reason names), the attempt is not
counted, so that the next one is on the same rung of the ladder, and the task is set `blocked` with those lines.

Asked to stop (a pause with `--stop`, a recovery), the attempt's process does not end at once. The request goes to
its whole group, so the agent or the check has it too; the attempt's process stays until that one has gone, so that
what the agent started can still be found by who started whom. Then it puts on record what the agent had spent,
gives no verdict, and leaves. An agent that does not go within the few seconds it is given is made to stop, and
the attempt's process with it; what the agent had spent is then put on record by the runner, if there is one. An
agent or a check that the attempt started in the very moment it was ended was not reached by the request: the
attempt's process looks again right after each start, and stops it.

Between a runner and its attempts there is only that command line, the data home in `KFK_ATTEMPT_HOME` (so that
the attempt opens the store its runner has open; the agent and the check are not given it), and the attempt's row
in the store, which has to say where the attempt works (`runs.wd`) before the attempt is started. A runner starts the kfk that is installed when an attempt begins, which after an upgrade is newer
than the runner itself; so none of the three is changed in a way that an older runner would not fit. (A loop
starts its runners the same way, and goes on as the installed kfk itself when it has none at work:
[Processes](#processes).) The other
way round does not work: a runner of this version that finds an older kfk installed (one from before v0.0.9, put
back while it was at work) cannot start its next attempt, and sets its task `blocked`.

### What an attempt leaves running

An agent can start things that outlive it: a database for its tests, a watcher, a search that never ended. kfk
handles them in two ways, depending on how the attempt ended.

**An attempt that ended by itself: said, not stopped.** Every attempt has a random mark (`runs.mark`). Its agent
and its check get it in their environment as `KFK_ATTEMPT`, and a process hands its environment on to whatever it
starts, in whatever session and whoever its parent is by now. After the verdict kfk looks for processes that carry
the mark (with the system's `ps`) and writes them on the attempt. It does not stop them: it cannot tell what was
forgotten from what others use. A tool may start a server once that every agent on the machine then talks to (an
`adb` server, a Gradle daemon); ending it with the attempt that happened to start it would break the others.
What is said is not everything. macOS shows nobody the environment of the programs that come with it (`/bin/sh`,
`/bin/bash`, `/bin/zsh` and every script they run, `sleep`, `tail`, `perl`), nor of a process that rewrote its
title: such a leftover is not listed.

**An attempt that was cut short: stopped.** When an attempt is ended from outside (it ran past its time limit,
its ticket was paused with `--stop`, its runner died), its agent cannot clear up after itself. kfk stops the agent
(or the check) by the attempt's own process, which is the one on record: that process, its process group (the
agent and the check are in it), and everything it has started, which is looked for while it can still be asked
after. They are asked, given a few seconds, and then made to. A process that is asked to stop may start
something yet (a shell runs its handler, which clears up): that is not asked to stop, has the rest of those
seconds to do its work, and is made to stop with the others when they are over. This needs the process on
record to be the very process that was recorded: kfk keeps when each runner, attempt, agent and check started
next to its process id, since an id alone is given out again by the system. A process id that is another
process's by now is left alone. What had put itself in the background before, as nobody's child, is not found
this way and is left.

The attempt's own process may itself have been killed outright. So what it has at work, its agent and then its
check, is on record beside it (`runs.work`, a process id with its start). Where that very process is still there,
it is the attempt's for sure, with what it has started and with the group it is in: they are asked and then made
to stop as above. Only when neither the attempt's process nor what it had at work is left to tell the group by,
and the runner is dead too, is the group asked and not made to; `kfk task pause --stop` and the attempt's note
then say which process is still there. An attempt of which something is surely still there after a recovery has
done what it can is not ended: it stays on record as running, nothing begins beside it, and the next recovery
takes it up again.

A kfk from before v0.0.9 that is still at work in the fleet after an upgrade (an exec loop, a runner) does not
know what an attempt has at work. It stops an attempt of this version by the group on record, which is right
while the attempt's own process is there. If that process was killed outright together with its runner, such an
older kfk only asks the group, and ends the attempt whether or not the agent went: let those older processes
finish, or restart what started them, as for the rule above.

**A dead runner's attempt is ended only after it was stopped.** Recovery takes two steps: the task goes back to
the queue, and its attempt stays on record as `running` while what it had at work is stopped; only then is the
attempt ended as `lost`. In between nothing else begins on the task, whichever runner of this version takes it
(one from before v0.0.8 does not know the rule: let those finish, or restart what started them, after an
upgrade). A recovery that dies between the steps leaves the attempt as it was, and the next one takes it up
again: the keeper's round, a `kfk status`, or a runner that waits for a free place.

One attempt at a time runs on a task. An attempt does not begin while another attempt of the same task is still
running, which happens when a task is put back by hand (reopened, failed, blocked) while its agent works: the new
runner waits, and the task says so. `kfk task pause <id> --stop` ends the attempt that is in the way.

## Messages between sessions

Nodes are started with a settings file that allows inbound cross-session messages, and with `-n <seat>` so they can
be addressed by name. cos sends `M-7` to `o1`; `o1` answers `M-7 done`. kfk itself sends nothing: if a message were
lost, the task state in the store would still be correct, and a restarted node is told to read it.
