# kfk

**kfk** (*kun fayakoon*, Arabic for "be, and it is") runs a small fleet of [Claude Code](https://claude.com/claude-code)
sessions that delivers checked work instead of conversation.

You talk to one session, the chief of staff (**cos**). It records what you want as a **goal**, cuts the goal into
**milestones**, and starts an **orchestrator** for a milestone only when one is needed. The orchestrator cuts the
milestone into **tasks**, and kfk runs one short-lived **agent** per task in its own git worktree. Every task carries
a check command. A task is done when its check exits 0, and not before.

Underneath sits **diwan**, a layer with no LLM in it. It starts the sessions, restarts what died, stops what is
idle and counts what the work cost. kfk runs on the one login Claude Code already has.
[Further accounts of your own](#more-than-one-claude-account-optional) are an option; with them, diwan also chooses
which account a session runs on.

```
  you ── kfk attach ──▶ cos                 always up; plans, never implements
                         │  kfk orch start  (0 to 7, on demand)
                         ▼
                    orchestrator            one per milestone; cuts it into tasks
                         │  kfk exec <milestone>
                         ▼
        agent   agent   agent   agent       one `claude -p` per attempt, own worktree, exits when done
          │       │       │       │
          ▼       ▼       ▼       ▼
        check   check   check   check       exit 0 = done; a failure retries one model rung up

  diwan (no LLM): restarts · idle stop · token accounting · the choice of account, where you added some
  state: SQLite (tasks, runs, accounts, events)   logs: PostgreSQL (every transcript, kept for ever)
```

## Why

A large standing fleet of agents is good at coordinating and poor at delivering: most of its tokens go into
re-reading long contexts, status messages and hand-off notes. kfk is built on four rules that push the other way:

1. **A check decides, not a report.** Each task has a spec, a definition of done and a shell command. kfk runs the
   command itself after the agent exits.
2. **Agents are short-lived.** One task, one fresh context, then exit. Nothing accumulates.
3. **State lives in a store, not in chat.** Tasks, attempts, results and decisions are rows in SQLite. A message
   between sessions is one line: `M-7`. So no session has to last: kfk replaces the session of cos or an
   orchestrator with a new one before it grows old, and the new one picks the work up from the store
   ([Sessions](docs/sessions.md)).
4. **Everything that can be done without an LLM is.** Restarts, concurrency, retries, accounting and the choice of
   account are plain code.

`kfk report` shows what that costs: tokens per passed task, and the share of all tokens spent on coordination
(cos and orchestrators) rather than on the work.

## Requirements

| Needed | Why |
| --- | --- |
| macOS | Account tokens are kept in the macOS Keychain. Linux is not supported yet; see [the FAQ](docs/faq.md). |
| [Claude Code](https://claude.com/claude-code) CLI, signed in | kfk drives `claude`. Developed against version 2.1.330. |
| Rust, through [rustup](https://rustup.rs) | To build. `rust-toolchain.toml` names the version (1.100.1); rustup fetches it the first time. |
| `git` | Each task runs in its own worktree. |
| `tmux` | cos and the orchestrators live in one tmux session. |
| PostgreSQL (optional) | Only for the permanent log archive. |
| [`gh`](https://cli.github.com) (optional) | Only for `kfk land --github`. |

## Install

```sh
git clone https://github.com/gro-jp/kfk.git kfk && cd kfk
./install.sh
```

The installer builds a release binary, puts it in `~/.local/bin/kfk`, and asks two questions:

- **Data home**: where tasks, runs, logs and the databases go. Default `~/.kfk`. The settings file is kept in
  `~/.config/kfk`, with a link to it in the data home.
- **PostgreSQL bin directory**: for the log archive. Leave it empty to skip the archive for now.

Both can be given as flags (`./install.sh --home /data/kfk --pg-bin /opt/pg/bin --prefix ~/.local --yes`) and
changed later. See [Getting started](docs/getting-started.md).

## Quick start

```sh
cd ~/code/my-repo
kfk up                          # start cos, diwan and the web view
kfk attach                      # talk to cos (a tmux session; detach with Ctrl-b d)
```

The first time, `kfk up` asks where to start and offers the directory you are in. It saves the answer as the
default directory, so later a plain `kfk up` asks nothing. `kfk up --dir ~/code/my-repo` says it outright (a full
path, `~/...`, or `.` and `./app` from where you are). A script should pass `--dir`: with nobody to ask, kfk
starts nothing rather than guess.

Tell cos what you want, in plain words, with the outcome you expect:

> Add rate limiting to the public API: 100 requests per minute per key, a 429 with a Retry-After header when
> exceeded, and tests. Deliver it on a local branch; I will open the PR.

cos creates a stream, starts an orchestrator, and reports back in a few lines when the stream's check has passed.
Meanwhile:

```sh
kfk status                      # nodes, queues, running agents
kfk task ls                     # goals, milestones, tasks and sub tasks
kfk report                      # what passed and what it cost
open http://127.0.0.1:7878      # the same, in a browser, with every transcript
kfk down                        # stop the fleet; tasks and history stay, and kfk up goes on with the work
```

The web view follows your browser language. Its menu offers English, 日本語 and Türkçe. The pages target WCAG
2.2 AA in both light and dark themes. See the [web interface guide](docs/web.md).

### The web view

The overview: what needs you, where every goal and milestone stands, and the last 24 hours.

![The overview: the fleet's state, a question waiting for the owner, the goals and milestones in seven lanes, and
the last 24 hours](docs/images/overview.png)

The board puts every goal, milestone and task in its lane. A click on a card opens the ticket beside the page.

![The board: seven lanes from planned to done, with a card for each ticket](docs/images/board.png)

![The goals tree with a ticket open in the drawer: its state, the Pause button, its spec, its definition of done
and its test cases](docs/images/goals-drawer.png)

The terminals of the nodes you tick, live and side by side. You can type into each, and give one of them, or all of
them together, the whole window.

![The terminals page: four nodes ticked in the list on the left, and the terminal of each on the right, with example
text](docs/images/terminals.png)

The grid has every ticket in one table, filtered and sorted on the server. The accounts page shows each account's
usage windows and who is on it.

![The grid in the dark theme: one row per ticket, with its state, owner, parents and attempts](docs/images/grid-dark.png)

![The accounts page: three example accounts with their five-hour and weekly usage, one at its limit](docs/images/accounts.png)

The analytics page shows how the work goes over a day, a week, a month or three: what passed, what it took and who used
it, and how the runs ended.

![The analytics page: five figures for 30 days beside those of the 30 days before, and charts of the tasks passed and
the tokens by role, a column for each day](docs/images/analytics.png)

<details>
<summary>In Japanese, in Turkish, and on a phone</summary>

![The overview in Japanese](docs/images/overview-ja.png)

![The board in Turkish, in the dark theme](docs/images/board-tr-dark.png)

<img src="docs/images/overview-phone.png" alt="The overview on a phone: the navigation wraps above the page" width="390">

</details>

The pictures come from the demo data that the browser checks use, with example accounts, and for the analytics page
ten weeks of made-up work; `tests/screenshots.sh` takes them again.

You do not need cos to use the engine. A single task can be run directly:

```sh
kfk task add "fizzbuzz script" --class mech --repo . \
  --spec "Write fizzbuzz.py: prints 1..100 with Fizz, Buzz and FizzBuzz." \
  --dod  "python3 fizzbuzz.py prints 100 lines; line 15 is FizzBuzz" \
  --check 'test "$(python3 fizzbuzz.py | sed -n 15p)" = FizzBuzz'
kfk run 1
```

### More than one Claude account (optional)

kfk needs one login: with no accounts added, everything runs on the login `claude` already has, and that is how to
try it. You can add further accounts, if they are yours alone. What kfk does with them is said below. Whether you
may use several accounts in that way is decided by the terms that apply to them, not by kfk: read them before you
add one. A provider can suspend or close an account that is used against its terms, and may do so without notice.

```sh
kfk auth          # a browser sign-in; the token goes into the Keychain, the account into the next free slot
kfk auth          # again, for each further account
kfk accounts      # the pool, with each account's usage windows
```

diwan then puts every new agent on the account with the most headroom. Before a session of cos or an orchestrator
starts, kfk asks every account how it stands for the session's model, with one small call each (about 400 input
tokens; a request on fable reports a window of fable's own, which nothing else shows), and puts the session on the
account that suits it. A session keeps the account it is on while that has room, and is moved to another before
that one reaches a usage limit. A slot you name (`kfk swap cos 4`) pins the session there while the account has
room. The login `claude` already has counts only while no account in the pool is on: once you add one, a session on that
login is put on an account of the pool at its next start.

`kfk auth` with no slot finds the next free one itself. Name a slot to sign its account in again or to put another
one there, and give an account another label without a new sign-in:

```sh
kfk auth 2                      # slot 2 again; the label it holds is on offer
kfk label 2 you@example.com     # another label for the account in slot 2
```

See [Accounts](docs/accounts.md).

### Settings

What you set is kept in one file, `~/.config/kfk/settings.json`, which the data home has a link to. It names
only what you set; everything else is at kfk's default.

```sh
kfk config                        # every key with its value, and where the file is
kfk config max_agents 4           # set one
kfk config max_agents --unset     # back to the default
```

The file can be edited by hand as well. See [Configuration](docs/configuration.md).

## Every command

Every option has a one-letter form and a long form, and they mean the same: `kfk up -d ~/code/my-repo` is
`kfk up --dir ~/code/my-repo`. Every command, however deep, answers `-h` and `--help` (`kfk task add -h`), and
`kfk help <command>` is its `--help` (`kfk help task add`). The help says more than this list: `-h` gives a line
for each argument and option, `--help` what values each one takes, its default and what happens without it.
`kfk -V` or `kfk --version` prints the version. [Commands](docs/commands.md) has the detail and the exit statuses.

**The fleet**

| Command | Does |
| --- | --- |
| `kfk up [-d\|--dir <DIR>] [-F\|--fresh]` | Start cos, diwan and the web view, and the orchestrators that `kfk down` stopped with open work; the directory is kept as the default |
| `kfk down [-s\|--stop \| -F\|--finish] [-a\|--all] [-n\|--nodes]` | Take the fleet down: hold it, stop the nodes between turns, end the agents (`--stop`) or let them finish (`--finish`), end the loops. Tasks, accounts and history are untouched, and `kfk up` goes on with the work |
| `kfk attach` | Open the tmux session on cos (`Ctrl-b d` leaves it running) |
| `kfk status [-j\|--json]` | Nodes, queues, running agents, the last 24 hours |
| `kfk report [-d\|--days <DAYS>]` | Delivery and token numbers, of the last day unless `--days` says otherwise |
| `kfk orch start [-m\|--model <MODEL>] [-e\|--effort <EFFORT>]` | Start an orchestrator and print its name (cos does this) |
| `kfk orch stop <SEAT>` | Stop an orchestrator that owns no open tasks |
| `kfk orch ls` | Every seat and its account, as `kfk seat ls` |
| `kfk fresh <SEAT> [-n\|--now]` | Give a node a new session: it hands over as its turn ends, or at once with `--now` (kfk does this by itself once a session has grown) |
| `kfk handoff [TEXT] [-s\|--seat <SEAT>]` | What a node's session leaves for the one after it; without a text, what the seat's hand-off says |
| `kfk brief [SEAT]` | Where a seat's work stands: the page a new session starts from |

**Accounts and seats**

| Command | Does |
| --- | --- |
| `kfk auth [SLOTS] [-p\|--paste] [-f\|--from-log <FILE>] [-l\|--label <EMAIL>] [-K\|--api-key]` | Sign in an account and keep its token in the Keychain; with no slot, in the next free one. With `--api-key`, take an API key of the Claude Console, billed by use (it is off until `kfk on`) |
| `kfk accounts`, or `kfk ls` | The pool: each account's state, usage windows and who is on it |
| `kfk check [SLOTS] [-m\|--model <MODEL>]` | One small call per slot: does its token still work; with `--model`, how full the account is for that model. An API key is asked only where its slot alone is named |
| `kfk off <SLOT>`, `kfk on <SLOT> [-u\|--usd <DOLLARS>]` | Take an account out of the choice for new agents and seats, or put it back. One on an API key is turned on for agents only, with `--usd`: how much they may spend, by an estimate |
| `kfk label <SLOT> <EMAIL>` | Give the account in a slot another label (its email), without a new sign-in |
| `kfk rm <SLOT> [-y\|--yes]` | Remove an account from the pool, and its token from the Keychain |
| `kfk swap <SEAT> [SLOT] [-n\|--no-restart]` | Move a node to another account, by default the best one; its session is kept. A slot that is named pins it there |
| `kfk seat`, `kfk seat ls` | Which node is on which account |
| `kfk seat set <SEAT> <SLOT>` | Put a seat on a slot and pin it there, from its next start |
| `kfk seat auto <SEAT>` | Take the pin off: kfk chooses the seat's account again from its next start |
| `kfk as <SLOT\|SEAT> <COMMAND>...` | Run a command on a slot's account, or on the account a seat is on |

**Tickets and running**

| Command | Does |
| --- | --- |
| `kfk task` | The open tickets, as `kfk task ls --open` |
| `kfk task add <TITLE> [options]` | Add a goal, a milestone, a task or a sub task, and print its label; the options are below |
| `kfk task ls [-o\|--owner <SEAT>] [-p\|--parent <ID>] [-s\|--status <STATUS>] [-k\|--kind <KIND>] [-O\|--open] [-j\|--json] [-n\|--limit <N>]` | List tickets, oldest first; of more than 60 (or `--limit`), the newest |
| `kfk task show <ID> [-j\|--json]` | The ticket, what it holds, its attempts, the last failing check |
| `kfk task set <ID> <KEY=VALUE>...` | Change fields of a ticket (`class=hard`, `spec=@brief.md`, `deps=T-3,T-4`) |
| `kfk task note <ID> <TEXT>` | Record a decision or a fact on the ticket |
| `kfk task branch <ID> <BRANCH> [-r\|--repo <DIR>]` | Put on record on which branch a milestone was integrated |
| `kfk task done <ID> [-r\|--result <TEXT>] [-f\|--force]` | Mark it done; kfk runs its check first and refuses a failure |
| `kfk task fail <ID> [-r\|--result <TEXT>]` | Mark it failed, with the reason |
| `kfk task block <ID> [-r\|--result <TEXT>]` | Mark it blocked: it waits on something outside kfk |
| `kfk task cancel <ID> [-r\|--result <TEXT>]` | Drop it and what is todo or blocked beneath it; no agent is stopped |
| `kfk task reopen <ID>` | Put it back to todo, its attempts counted from none |
| `kfk task new-worktree <ID>` | Give a task another worktree, with a branch of its own |
| `kfk task pause <ID> [-s\|--stop \| -F\|--finish]` | Hold a ticket and everything beneath it; `-s` stops the agents at work there, or `-F` lets them finish (one or the other) |
| `kfk task resume <ID>` | Release a paused ticket |
| `kfk run <ID> [-d\|--detach]` | Run one task or sub task until it settles: an agent per attempt, the check decides |
| `kfk exec <ID> [-j\|--jobs <N>] [-d\|--detach]` | Run every todo task under a ticket, in dependency order, in parallel |
| `kfk wait <ID>` | Wait until a task settles, and say how it ended |
| `kfk land [ID] [-a\|--all] [-g\|--github] [-j\|--json]` | Which finished milestones are ready to go to the main branch, and what speaks against the others; with `--github` also what GitHub has of them. It sends nothing |

The options of `kfk task add`:

| Option | Is |
| --- | --- |
| `-p\|--parent <ID>` | The ticket it goes under; its kind follows from that |
| `-k\|--kind <KIND>` | `goal`, `milestone`, `task` or `sub`; a goal needs it |
| `-o\|--owner <SEAT>` | The orchestrator that owns it |
| `-s\|--spec <TEXT>` | What and why: text, `-` for standard input, or `@file` |
| `-d\|--dod <TEXT>` | The observable end state |
| `-c\|--check <COMMAND>` | A shell command; exit status 0 means done |
| `-t\|--tests <TEXT>` | Test cases, in words (optional) |
| `-E\|--eval <TEXT>` | What the result is judged on (optional) |
| `-r\|--repo <DIR>` | The repository to work in |
| `-b\|--base <REF>` | The branch or commit the work starts from |
| `-C\|--class <CLASS>` | `mech`, `impl` (the default), `hard` or `deep`: which models the attempts climb |
| `-m\|--model <MODEL>` | The model of every attempt, instead of the class's |
| `-e\|--effort <EFFORT>` | The effort of every attempt, instead of the class's |
| `-T\|--timeout <SECONDS>` | Seconds an agent may run per attempt |
| `-a\|--max-attempts <N>` | Attempts before it is failed |
| `-D\|--dep <ID>` | A ticket that must be done first; give it once for each |

A task runs once it has a spec, a definition of done and a check.

**The background parts**

| Command | Does |
| --- | --- |
| `kfk diwan [start\|stop\|status\|once]` | The process that keeps the nodes up; without an action, `status` |
| `kfk notify [status\|slack\|test\|off]` | One line to your Slack webhook when the fleet as a whole is in trouble; off until you turn it on |
| `kfk tidy [-y]` | Say how many worktrees of closed tasks are due and name those that hold work nobody committed; with `-y` have git remove the others (never forced; the branches stay) |
| `kfk web [start\|stop\|status\|run]` | The web view; without an action, `status` |
| `kfk logs [init\|sync\|status\|stop]` | The PostgreSQL log archive; without an action, `status` |
| `kfk logs cat <PATH>` | An archived file, back on standard output |

`kfk up` starts diwan and the web view. `kfk down` stops diwan and leaves the web view running (`--all` stops it
too).

**Settings**

| Command | Does |
| --- | --- |
| `kfk config` | Every key with its value, and the path of the settings file |
| `kfk config <KEY>` | One value |
| `kfk config <KEY> <VALUE>` | Set it |
| `kfk config <KEY> -u\|--unset` | Put it back at its default |
| `kfk config -m\|--move-to <FILE>` | Keep the settings file there, with a link to it in the data home |

## Documentation

| | |
| --- | --- |
| [Getting started](docs/getting-started.md) | Install, first run, first goal, first task by hand |
| [Concepts](docs/concepts.md) | cos, orchestrators, agents, streams, tasks, checks, classes, diwan |
| [Tasks and checks](docs/tasks-and-checks.md) | Writing tasks that pass first time; dependencies; escalation |
| [Accounts](docs/accounts.md) | The single login, the optional pool, sign-in, usage windows |
| [diwan](docs/diwan.md) | What the zero-LLM layer does each round |
| [Sessions](docs/sessions.md) | How a node's session is replaced before it grows old, hand-offs, the pick-up page |
| [Taking the fleet down](docs/shutdown.md) | `kfk down` before a restart of the machine, and how `kfk up` goes on with the work |
| [Web interface](docs/web.md) | Fleet pages, keyboard controls and live terminals |
| [Log archive](docs/logs.md) | Keeping every transcript in PostgreSQL |
| [Commands](docs/commands.md) | Every command, option and exit status |
| [Configuration](docs/configuration.md) | The settings file, every key and environment variable |
| [Architecture](docs/architecture.md) | Crates, the data home, the database tables |
| [Security](docs/security.md) | Tokens, permissions, what agents can do |
| [Troubleshooting](docs/troubleshooting.md) | Symptoms and fixes |
| [FAQ](docs/faq.md) | Short answers |
| [Development](docs/development.md) | Building, testing, the coverage gate |
| [Contributing](CONTRIBUTING.md) | How to send a change |

## How kfk is written

kfk is written with [Claude Code](https://claude.com/claude-code): of the 127 commits up to v0.0.27 that are
neither merges nor releases, 126 carry its `Co-Authored-By` line. What holds the code to account is the gate that
every change passes in CI before it reaches `main`: no lint warning, 100% line coverage of the core logic, an
end-to-end suite against a fake `claude`, and checks of the web view in a real browser
([Development](docs/development.md#test)). The gate shows that the lines ran, not that kfk behaves well with a
real Claude Code: that is shown by [checks that are run by hand](tests/manual/README.md) with real sessions, and
by a fleet that has run on kfk since November 2026. What that fleet found is in the [changelog](CHANGELOG.md).

## Status

What each version changed is in the [changelog](CHANGELOG.md); `kfk --version` says which one you have. kfk is
young, and what is known of it under load comes from one fleet: the one it is developed on, on macOS, with a pool
of its owner's own accounts. In the 24 hours to 12:17 UTC on 2026-12-26, with cos, seven orchestrators and at most
24 agents at once, `kfk report` said there:

- **403 tasks passed, 385 of them on the first attempt, in 499 agent runs.** 5.3 agents were at work at once on
  average and 17 at the most, so a place for an agent was free the whole time.
- **A third of the tokens went to coordination.** The agents took 916k weighted tokens per passed task; with cos
  and the orchestrators it was 1.4M, and their share of the whole 33%.
- **No session of cos or of an orchestrator was compacted in the middle of a turn**, in 51 sessions: kfk replaces
  a session with a hand-off before it is full ([Sessions](docs/sessions.md)).

That is one fleet on one day, on the versions up to v0.0.34, and no benchmark: the tasks, the models and the
accounts decide such numbers, and `kfk report` gives yours. (It counted a review that passed as a task then, and no
longer does.) Known gaps:

- **macOS only.** The token vault is the Keychain.
- **The web interface acts little beyond its terminals.** Each node has a live terminal in the browser, alone or
  beside those of other nodes, a ticket can be paused and resumed there, and the number settings can be set there
  once you turn that on; there are no other buttons for tasks, and none for accounts, yet. Those go through cos or
  the CLI.
- **Nothing restarts kfk after a reboot.** Run `kfk up` again: cos and the orchestrators that own open work start
  again, and so do the loops of `kfk exec` that were running, and they go on from the store. `kfk down --stop`
  before the restart makes it a clean one ([Taking the fleet down](docs/shutdown.md)).
- **Coordination is the larger share of tokens on small streams.** cos and the orchestrators are long sessions,
  and what they cost does not shrink in step with the work. In the first pilots, eight tasks all passed on the
  first attempt, at about 24k weighted tokens each for the agents, while cos and the orchestrators spent roughly
  three times that in total; on the fleet above it was a third of the whole. Measure your own with `kfk report`.

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in kfk by you, as
defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.

kfk bundles two libraries in `crates/kfk-web/src/assets/`, each distributed under its own license:
[htmx](https://htmx.org) (`htmx.min.js`, Zero-Clause BSD) and [xterm.js](https://xtermjs.org) 6.0.0 (`xterm.js`,
`xterm.css`; MIT, see `XTERM-LICENSE`).

kfk is an independent project. It is not made or endorsed by Anthropic. Claude and Claude Code are products of
Anthropic.
