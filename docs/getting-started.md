# Getting started

This page takes you from nothing to a finished, checked task. It assumes macOS.

## 1. Prerequisites

```sh
claude --version      # Claude Code CLI; run `claude` once and sign in if you have not
cargo --version       # Rust, from https://rustup.rs
git --version
tmux -V
```

PostgreSQL is optional. Without it everything works except the permanent log archive
([Log archive](logs.md)).

## 2. Install

```sh
git clone https://github.com/gro-jp/kfk.git kfk && cd kfk
./install.sh
```

The installer asks:

| Question | Default | Meaning |
| --- | --- | --- |
| Data home | `~/.kfk` | Where kfk keeps its SQLite database, agent runs, worktrees, logs and the PostgreSQL cluster. Put it on a fast disk with room to grow. |
| PostgreSQL bin directory | wherever `initdb` is on your `PATH` | Used only by `kfk logs`. Empty means "later". |

Flags do the same without questions:

```sh
./install.sh --prefix ~/.local --home /data/kfk --pg-bin /opt/homebrew/opt/postgresql@19/bin --yes
```

What it does:

1. Builds `target/release/kfk`.
2. Copies it to `<prefix>/bin/kfk` (default `~/.local/bin/kfk`). Make sure that directory is on your `PATH`.
3. Records the data home in `~/.config/kfk/home` (or `$XDG_CONFIG_HOME/kfk/home`).
4. Makes the settings file by running `kfk config` once. In a data home of an earlier version, that carries
   over what was set in the database ([Configuration](configuration.md#coming-from-an-earlier-version)).
5. Keeps that file in your config directory, `~/.config/kfk/settings.json` (or `$XDG_CONFIG_HOME/kfk/`), with a
   link to it in the data home (`kfk config --move-to`; [Configuration](configuration.md#where-the-file-is)). An
   install that is there has its file moved; one whose file is a link already is left as it is. A file that is
   in the config directory already is not written over. At a first install (no data home on record, and a data
   home that no kfk has used) the new data home takes it as its settings. Everywhere else the installer leaves a
   file that this data home does not go by, at every run, and says so: a second data home does not take the
   first one's file, and a file you brought back into the data home stays there.
6. Stores the PostgreSQL directory with `kfk config pg_bin`, which writes it into that file.

It ends by saying where everything is and what to do next:

```
installed: /Users/you/.local/bin/kfk
data home: /Users/you/.kfk   (recorded in /Users/you/.config/kfk/home; $KFK_HOME overrides it)
settings:  /Users/you/.config/kfk/settings.json (moved there; /Users/you/.kfk/settings.json is a link to it)
           (the file names what you set; kfk config lists every key, and sets one)
PostgreSQL: not set; the log archive is optional (kfk config pg_bin <dir>, then kfk logs init)

next:  kfk auth              # optional: add an account to the pool (again for each further one)
       kfk up                # start cos, diwan and the web view; asks where the first time (or: --dir <repo>)
       kfk attach            # talk to cos
```

The settings file names only what you set; a new one holds `{}`, or the PostgreSQL directory if you gave one.
`kfk config` lists every setting, and [Configuration](configuration.md) explains them.

Run the installer again at any time to upgrade or to change the answers. The environment variable `KFK_HOME`
overrides the recorded data home for one command or one shell. After an upgrade, restart the keeper and the web
view (`kfk diwan stop && kfk diwan start`, `kfk web stop && kfk web start`); the nodes stay up through both and
take the new kfk at their next start, agents take it with their next attempt, and the loops of `kfk exec` that
v0.0.28 or later started go on as it by themselves once none of their runners is at work (one that an earlier kfk
started is ended and started again: [Troubleshooting](troubleshooting.md#tasks)).

## 3. Start the fleet

```sh
cd ~/code/my-repo
kfk up
```

The fleet needs a directory to start in: the repository cos and its orchestrators work in, which new tasks take
as theirs. The first time there is none yet, and kfk asks:

```
kfk: no directory to start in is set yet. cos and the orchestrators work in it, and new tasks take it as their repository.
  1  start here: /Users/you/code/my-repo
a number, or the path of another directory: 1
kfk: /Users/you/code/my-repo is the default directory from now on (/Users/you/.config/kfk/settings.json)
diwan started (pid 32696; log /Users/you/.kfk/log/diwan.log)
web started (pid 32697): http://127.0.0.1:7878
seat  node  slot   account      usage  model       ctx  since
cos   up    login  saved-login  -      fable/high  -    10s

project dir: /Users/you/code/my-repo
data: /Users/you/.kfk
talk to cos: kfk attach   (orchestrators appear as cos starts them)
```

`1` takes the directory you called kfk from. Instead of a number you can type the path of another directory, in
any of the forms below; quotes around it and a backslash before a space are read as a shell reads them, so a
folder dragged into the terminal works. Enter alone asks again. After five answers that name no directory, kfk
starts nothing and says so.

The directory is saved as the default (`project_dir` in the settings file), so from then on a plain `kfk up`
starts there, from wherever you call it, and asks nothing.

To say where without being asked, name the directory with `--dir`, or `-d` for short:

```sh
kfk up --dir ~/code/my-repo
```

| `--dir` | Means |
| --- | --- |
| `/Users/you/code/my-repo` | A full path. |
| `~/code/my-repo` | A path in your home directory. kfk reads the `~` itself where the shell does not: in `--dir=~/code/my-repo`, and at the question. |
| `.`, `./app`, `../other`, `app` | A path from the directory you call kfk from. (Refused when that directory has been removed under your shell: give one of the other two forms.) |

A directory given this way is saved as the default too, and kfk says so when that changes it; a default that is
a full path and leads there already, by a link or in another spelling, is left as you wrote it. One written by
hand as `~/...` or as a path from here is written out in full at the next `kfk up`. An empty `--dir ""` names no
directory and is refused. `kfk up` does not move a node
that is up, and says that as well:

```
kfk: /Users/you/code/other is the default directory from now on (/Users/you/.config/kfk/settings.json)
kfk: note - cos is up and stays in the directory it was started in; a node starts in /Users/you/code/other when it is next started (cos: kfk down, then kfk up)
```

"When it is next started" is every start of the node, not only one of yours: diwan starts a node again by itself,
for example to move it to another account, and that start is in the new default too
([Troubleshooting](troubleshooting.md#starting)).

kfk asks again only when it has no directory it can use: `--dir` names something that is not there or is not a
directory, or the saved default is not there any more. What it offers depends on what there is: the default, when
one is saved and is still a directory; the directory you are in, while it is there; and making the directory that
is missing, where one can be made (not under a file, and not at or under a link that leads nowhere).

```
kfk: the default directory /Users/you/code/my-repo is not there any more.
  1  start here: /Users/you/code
  2  make /Users/you/code/my-repo and start there
a number, or the path of another directory:
```

kfk never answers this question itself: a fleet that starts somewhere else than was meant works in the wrong
repository. Where there is nothing to read an answer from (a scheduled job, `kfk up </dev/null`, a pipe that has
ended), it starts nothing and says what to do:

```
kfk: no answer: there is nothing to read one from. Say where to start: kfk up --dir <path>
```

The answer is read from standard input, whatever that is: in a script, a line of a pipe or of a file that stands
there is taken for it. A script names the directory with `--dir`
([Troubleshooting](troubleshooting.md#starting)).

`kfk up` starts three things:

- **cos**, in a tmux session named `kfk`;
- **diwan**, the background process that looks after sessions and accounts;
- the **web view** at <http://127.0.0.1:7878>.

The first time Claude Code is started in a folder it asks whether you trust the folder. kfk never answers that for
you. `kfk up` and `kfk status` tell you when cos is waiting on it:

```
cos: waiting for the owner: accept the folder trust dialog (kfk attach)
```

## 4. Talk to cos

```sh
kfk attach
```

You are now in the tmux session, in front of cos. Detach with `Ctrl-b d`; the fleet keeps running.

Give cos a goal. Good goals name the outcome and how you will know it is there:

> In this repo add a module `textkit/stats.py` with mean, median and mode for a list of numbers, stdlib only,
> ValueError on empty input, with pytest tests. Deliver on a local branch `stats`; no push.

What happens next, without you:

1. cos writes the goal into kfk (`G-1`), and under it a milestone (`M-1`) with a spec, a definition of done and a
   check command.
2. cos starts an orchestrator (`o1`) and sends it one line: `M-1`.
3. The orchestrator reads `M-1`, cuts it into tasks (`T-1`, `T-2`, ...), each with its own check, and runs
   `kfk exec M-1`.
4. kfk starts one agent per task, in parallel where the dependencies allow, each in a worktree on branch
   `kfk/T<n>`. When an agent exits, kfk runs the task's check.
5. The orchestrator merges the task branches as the spec says and marks the milestone done. kfk runs the
   milestone's own check first and refuses if it fails.
6. cos tells you, in three lines or fewer, what was delivered.

If cos needs a decision that only you can make, it asks you a question with options, and the stream appears under
**Needs you** in the web view.

## 5. Watch

```sh
kfk status
```

```
fleet: up | diwan: on | project: /Users/you/code/my-repo | data: /Users/you/.kfk
seat  node  slot   usage  model        ctx  running  todo  blocked
cos   up    login  12%    fable/high   51k  0        0     0
o1    up    login  12%    sonnet/high  38k  2        1     0

orchestrators up: 1 of at most 7 (max_orchestrators)
agents running: 2 of 8
  T-4 run 3 | haiku/low slot login | 9s | stats.mean + tests
  T-5 run 4 | sonnet/medium slot login | 9s | stats.median + tests
open milestones: 1 | 1 at work
tasks to do beneath them: 1 | 1 wait for a ticket that is at work
```

```sh
kfk task ls --open       # every open ticket (-O for short)
kfk task show T-4        # one task: brief, attempts, the tail of a failing check
kfk report               # what passed, what it cost, how much was coordination
```

Or open <http://127.0.0.1:7878>. Every goal, milestone, task, attempt and transcript is one click deep.

## 6. A task by hand

cos and orchestrators are optional. The engine underneath is a queue of tasks with checks:

```sh
cd ~/code/my-repo
kfk task add "fizzbuzz script" --class mech --repo . \
  --spec "Write fizzbuzz.py: prints 1..100, Fizz for multiples of 3, Buzz for 5, FizzBuzz for both." \
  --dod  "python3 fizzbuzz.py prints 100 lines; line 15 is FizzBuzz" \
  --check 'test "$(python3 fizzbuzz.py | wc -l)" -eq 100 && test "$(python3 fizzbuzz.py | sed -n 15p)" = FizzBuzz'
```

```
T-1
```

The options have short forms as well (`-C, --class`, `-r, --repo`, `-s, --spec`, `-d, --dod`, `-c, --check`);
`kfk task add -h` lists them all.

```sh
kfk run 1
```

```
  run 1 try 1: PASS | haiku/low slot login | 0m08s | 2 turns | out 1k, weighted 24k | check passed
T-1 DONE | branch kfk/T1, check passed on attempt 1 (haiku/low, slot login)
```

The work is committed on branch `kfk/T1` in your repository. Merge it when you like.

## 7. Add accounts (optional)

```sh
kfk auth
```

kfk needs none: everything above ran on the login `claude` already has. Add an account only if it is yours alone,
and read first what kfk does with a pool and what is at stake ([Accounts](accounts.md)).

A browser window opens. Sign in as the account you want to add, and type its email when asked for a label. It goes
into the next free slot: 0 for the first. Run `kfk auth` again for each further account. From then on diwan spreads
sessions and agents over the pool.

## 8. Stop

```sh
kfk down            # stops diwan and every node; tasks, accounts and history are untouched
kfk down --stop     # with agents at work: ends them too; their attempts are not counted
kfk down --finish   # with agents at work: lets them finish the attempts they are on
kfk web stop        # the web view is a separate service and keeps running (kfk down --all stops it too)
```

While agents are at work a plain `kfk down` names them and asks which of the two you mean. After any of them the
machine can be restarted ([Taking the fleet down](shutdown.md)).

Next time, `kfk up` starts cos again, and with it every orchestrator that `kfk down` stopped while it owned open
work, and every loop of `kfk exec` that was running. The work goes on where it was: it is on record in kfk, not in
the sessions. A node takes its session up again
while that is small, and starts with a new one once it has grown; the new one reads `kfk brief`, which says what
the session before left and where every ticket stands ([Sessions](sessions.md)). `kfk up --fresh` (`-F`) gives cos
a new session however small the one it had.

## Where to go next

- [Concepts](concepts.md) for the model behind all this.
- [Tasks and checks](tasks-and-checks.md) for writing tasks that pass on the first attempt.
- [Configuration](configuration.md) to change models, limits and timeouts.
