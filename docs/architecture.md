# Architecture

kfk is one binary built from a workspace of small crates. Each crate does one thing; no source file is longer than
about 160 lines.

## Processes

```
kfk up
 ├─ tmux session "kfk"
 │   ├─ window cos   kfk _node cos ──▶ claude (interactive)
 │   ├─ window o1    kfk _node o1  ──▶ claude (interactive)
 │   └─ ...
 ├─ kfk _diwan       the round loop, every 30 s
 └─ kfk _web         the web view

kfk exec <ticket>    (run by an orchestrator, or by you; it watches the loop, it does not own it)
kfk _exec            nobody's child; starts runners as dependencies allow
 ├─ kfk _runner T8  ──▶ claude -p ... ──▶ bash -c '<check>'      (repeat per attempt)
 └─ kfk _runner T9  ──▶ ...

PostgreSQL           started by `kfk logs init|sync`; a private cluster in the data home
```

Every long-running piece is the same `kfk` binary started with a hidden subcommand (`_node`, `_diwan`, `_web`,
`_exec`, `_runner`, `_statusline`); one short-lived one, `_launch`, starts an exec loop or a runner. The exec loop,
and a runner started by `kfk run`, are started in a session of their own and as nobody's child, so they outlive the
terminal, the orchestrator and `kfk down`. Being nobody's child matters: Claude Code, when it ends, ends every
process its commands started, however far down, and finds them by who started whom. So `kfk exec` and `kfk run`
start the process through `kfk _launch`, which starts it, says its process id and leaves at once; the command
then watches the process instead of waiting for a child. An orchestrator that is back after a restart runs
`kfk exec` on its ticket again; that loop joins the work the first one still has in hand, and ends with it.

All of them share state through one SQLite file in WAL mode. There is no server between them. The concurrency gate
and the account choice run inside a single `begin immediate` transaction, which is what makes parallel runners
safe.

## Crates

| Crate | One thing | Depends on (kfk crates) |
| --- | --- | --- |
| `kfk-util` | Small helpers: time, formatting, tables, slot lists, the data-home rule | – |
| `kfk-usage` | Usage windows per account; choosing the account with most headroom | – |
| `kfk-route` | Model and effort for an attempt, from a ladder | – |
| `kfk-spend` | Folding a transcript into hourly token spend | – |
| `kfk-roles` | The role prompts in `roles/`, compiled in | – |
| `kfk-stream` | Parsing what a `claude -p --output-format stream-json` run left behind | usage, util |
| `kfk-token` | Reading a token back from a sign-in transcript; the vault (Keychain) | – |
| `kfk-store` | The SQLite store: config, accounts, seats, tasks, runs, sessions, events | usage, util, stream |
| `kfk-report` | Delivery and token numbers over a period | store, util |
| `kfk-engine` | One attempt: worktree, prompt, launch, timeout, check; the task runner; the executor of everything under a ticket | store, stream, route, roles, token, usage, util |
| `kfk-logs` | The PostgreSQL archive: find files, sync incrementally, read back | store, util |
| `kfk-diwan` | Nodes in tmux, account moves, the round, the daemon, the status line | engine, logs, spend, roles, store, token, usage, util |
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
├── runs/<run id>/              one directory per agent attempt
│   ├── prompt.md                 exactly what the agent was given
│   ├── stream.jsonl              everything it printed (stream-json)
│   ├── result.md                 its last words
│   └── check.log                 the check's output
├── wt/T<n>/                    the git worktree of task T-<n> (branch kfk/T<n>); a sub task's is T<n>.<m>
├── work/T<n>/                  the working directory of a task that has no repository
├── nodes/<seat>.settings.json  the Claude Code settings a node is started with
├── log/                        diwan.log, web.log, pg.log, exec-M<n>.log, T<n>.log
├── done-M<n>.log               the check output from `kfk task done`
├── pg/                         the PostgreSQL cluster of the log archive
├── .s.PGSQL.<port>             its socket
└── diwan.pid  web.pid
```

Nothing in `runs/` is ever deleted by kfk. Worktrees stay until you remove them:

```sh
git -C <repo> worktree remove ~/.kfk/wt/T12 && git -C <repo> branch -D kfk/T12
```

Outside the data home, kfk writes two things: the pointer `~/.config/kfk/home`, and Keychain entries (service
`kfk`). Claude Code keeps its own transcripts in `~/.claude/projects/`.

## The store

`<data home>/kfk.db`, created and migrated on open. Open it read-only with `sqlite3` at any time.

| Table | Rows | Notes |
| --- | --- | --- |
| `config` | `k`, `v` | Only keys you changed; defaults live in the binary. |
| `accounts` | `slot`, `label`, `minted`, `off`, `windows` (JSON), `asof` | Slot `-1` is the saved login. No tokens. |
| `seats` | `seat`, `role`, `slot`, `sid`, `pid`, `since`, `ctx`, `model`, `effort`, `state`, `restarts`, `idle_since`, `note` | One per node name ever used. |
| `tasks` | `id`, `parent`, `owner`, `title`, `spec`, `dod`, `chk`, `repo`, `base`, `class`, `model`, `effort`, `timeout_s`, `max_attempts`, `deps`, `status`, `attempts`, `runner`, `result`, `created`, `updated`, `kind`, `num`, `label`, `old`, `tests`, `eval`, `paused` | One row per ticket of any kind. `id` is the store's own key and is never shown; `label` (`G-1`, `M-2`, `T-3`, `T-3.1`) is what people and nodes use, and `old` is the label a v0.0.1 stream had. `deps` holds keys. |
| `runs` | `id`, `task`, `attempt`, `slot`, `model`, `effort`, `pid`, `status`, `started`, `ended`, `dir`, `wd`, `check_rc`, token counts, `cost`, `turns`, `note` | One per attempt. Status: `running`, `pass`, `fail`, `limit`, `error`, `lost`, `paused` (stopped when its ticket was paused). |
| `sessions` | `sid`, `seat`, `role`, `slot`, `model`, `effort`, `started`, `ended`, `path`, `bytes_done`, `last` | Every Claude session a node has had. |
| `spend` | `sid`, `hour`, token counts, `turns` | Node tokens by hour. |
| `events` | `id`, `ts`, `task`, `actor`, `kind`, `data` | The append-only log: adds, notes, results, starts, stops, swaps, rotations. |

Times are Unix seconds. Rows in `tasks`, `runs` and `events` are never deleted.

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
2. It asks the store for a slot: if fewer than `max_agents` runs are live and an account has headroom, a `runs`
   row is inserted and the slot returned, in one transaction.
3. A worktree is created or reused; the prompt is written to `runs/<id>/prompt.md`: the agent role, the task's
   spec, done-when and check, and, after a failed attempt, the tail of that attempt's check output.
4. `claude -p --model <m> --effort <e> --output-format stream-json --verbose <agent_flags>` runs in the worktree
   with a clean environment, the prompt on standard input, output to `stream.jsonl`, in its own process group.
5. If it runs past the time limit, it is stopped, with its process group and everything it has started (an
   agent's tools run in sessions of their own). They are asked, given ten seconds, and then made to.
6. The stream is parsed: tokens, cost, turns, usage windows, and whether it ended on a limit or an auth error. The
   windows are stored on the account.
7. On a limit or auth error: the run is marked `limit`, the account is set aside, the attempt is not counted, and
   step 2 repeats with that account excluded.
8. Otherwise the check runs in the worktree, output to `check.log`. It can use what the agent left running.
9. Exit 0: the run is `pass` and the task `done`, in one write, so that a runner that dies at this point leaves
   either both or neither. Anything else: the run is `fail`, and the loop continues one rung up until
   `max_attempts`.
10. If the attempt left something running, the attempt's note says so (`left running: postgres (4711)`). Nothing
    of it is stopped. See [what an attempt leaves running](#what-an-attempt-leaves-running).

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
(or the check), its process group, and everything it has started, which is looked for while the agent can still
be asked after. They are asked, given a few seconds, and then made to. A process that is asked to stop may start
something yet (a shell runs its handler, which clears up): that is not asked to stop, has the rest of those
seconds to do its work, and is made to stop with the others when they are over. This needs the process on
record to be the very process that was recorded: kfk keeps when each runner, agent and check started next to its
process id, since an id alone is given out again by the system. A process id that is another process's by now is
left alone. What had put itself in the background before, as nobody's child, is not found this way and is left.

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
