# Commands

`kfk -h` lists every command, `kfk <command> -h` what it takes, and `kfk -V` prints the version. A ticket is named
by its label: a goal `G-1`, a milestone `M-2`, a task `T-3`, a sub task `T-3.1`. A label is accepted however it is
typed (`T-3`, `T3`, `t3`, `3`).

Output is plain text in aligned columns, made to be piped. Commands that list things have `--json` where a script
would want it. A closed pipe (`kfk task ls | head -3`) ends kfk quietly.

## The command line

- **Every option has a one-letter form and a long form**, and both mean the same. This page writes them as the help
  prints them, the letter first: `-d, --dir <DIR>`. An option has the same letter in every command that has it
  (`-j, --json`, `-r, --result`, `-f, --force`). Where the small letter is taken in a command, or would be read as
  another option, the letter is a capital: `-E, --eval` beside `-e, --effort`, `-C, --class` beside `-c, --check`,
  `-T, --timeout` beside `-t, --tests`, `-D, --dep` beside `-d, --dod`, `-R, --reviews` beside `-r, --repo`,
  `-O, --open` beside `-o, --owner`, and
  `-F` for `--fresh` and `--finish`, since `-f` is `--force` (in `kfk auth` it is `--from-log`).
- **Letters can be written together, and a value can follow its letter at once**: `kfk task ls -Ojn5` is
  `kfk task ls --open --json --limit 5`. A long option takes its value after a space or after `=` (`--limit=5`).
- **`--` ends the options.** What follows it is an argument, even where it begins with a dash:
  `kfk config agent_flags -- "--permission-mode acceptEdits"`. The value of an *option* that begins with a dash is
  joined to the option instead: with `=` to the long form (`--spec=-x`), or straight to the letter (`-s-x`). After
  a space it is taken for another option, and `--` does not help there (`--spec -- -x` is refused). A dash alone
  is a value, standard input: `--spec -`.
- **`kfk as` hands on everything after the name of the command as it is**, options included, with no `--`:
  `kfk as o1 claude -p 'say hi'`.
- **`-h` and `--help`** work on every command, however deep (`kfk task add -h`). `-h` is the summary, a line for
  each argument and option; `--help` also says what values each one takes, its unit, its default and what happens
  without it. `kfk help <command>` prints the same as `--help` (`kfk help task add`). Commands whose form is not
  obvious end their help with examples, and `kfk --help` also says where the data home is and what each exit status
  means. `kfk` alone prints the help on standard error, with exit status 2.
- **The version** is `kfk -V` or `kfk --version`. A small `-v` is refused; it is kept free.

## Exit status

| Status | Meaning |
| --- | --- |
| 0 | Success. For `run`, `wait`, `exec`: the task, or everything under the ticket, is done. |
| 1 | An error, printed as `kfk: <what and what to do>`. For `check`: at least one account is not ok. |
| 2 | A command line that kfk does not accept, printed as `error: ...` with the usage: an unknown command or option, an argument missing or one too many, a value that is not a number where a number is due, options that cannot go together; and `kfk` alone. |
| 3 | The work settled but is not done: a task failed or is blocked, or `task done` was refused by the check. |

A value that kfk checks itself, once the command line is read, is refused with status 1 and a `kfk: ...` line: an
action that `kfk diwan`, `kfk logs` or `kfk web` does not know (`kfk diwan bogus`), a kind or a class of
`kfk task add`, a ticket or a setting that kfk does not have, a label that is not shaped as an email.

`kfk as` ends with the exit status of the command it runs.

## Fleet

| Command | Does |
| --- | --- |
| `kfk up [-d, --dir <DIR>] [-F, --fresh]` | Starts cos, diwan and the web view. `--dir` is the directory to start in: a full path, `~/...`, or a path from where you are (`.`, `./app`, `../other`; refused when the directory you are in has been removed). It is saved as the default (the setting `project_dir`), unless the default is a full path that leads there already, and without `--dir` the default is taken. An empty `--dir ""` is refused. Where there is no directory to take (none is saved yet, or the one named or saved is not there or is not a directory), kfk asks, and offers by number what there is: the default, the directory you are in, making the missing one where one can be made; the path of another directory can be typed instead. After five answers that name no directory, or with nothing to read an answer from (`no answer: ... kfk up --dir <path>`), it fails and starts nothing. `kfk up` does not move a node that is up: where one stands in another directory than this start is in, kfk says so (`note - cos is up and stays in the directory it was started in; ...`), and the node is in the new one from its next start, whoever starts it (you, with `kfk down` and `kfk up` or with `kfk swap`, or diwan). A node that is started takes its session up again while that is small; one whose session has grown (its context has reached `node_fresh`, or it was compacted), or does not fit what its model takes on the account it starts on, starts with a new one and picks its work up from `kfk brief`, and kfk says so ([how](sessions.md)). A session that has only run for long (`node_age_h`) is taken up, and asked for its hand-off as its next turn ends. `--fresh` gives cos a new session however small the one it had, and only touches a cos that this command starts: one that is running keeps its session (`kfk fresh cos` gives it a new one). Before it starts a node, kfk asks every account that is on and holds a token about the node's model, with one small call (an answer younger than `probe_fresh_s` is taken as it is; 8 at a time, each for at most 30 s, all for at most 60 s), says what they answered (`kfk: asked 3 accounts about fable: 2 have room, 1 is full`), and puts the node on the account that suits it: it keeps the account it is on while that has room, leaves one that is full for its model, and says where it went and why. When no account answers, nothing is moved, and kfk says why ([how](accounts.md#for-a-node)). The saved login counts only while the pool is empty, so a cos on it that this command starts is put on an account of the pool, unless every account there is off. An orchestrator whose node is gone though nothing stopped it (a reboot, a tmux server that ended, its Claude Code exited) is started again, and so is one that `kfk down` stopped while it owned open work; one that was stopped by `kfk orch stop`, or by diwan for being idle, stays stopped. A fleet that `kfk down` took down is held: `kfk up` lifts the hold and says so. And it starts again every loop of `kfk exec` that `kfk down` ended or that went with the machine, or with the whole fleet (nothing took the fleet down and nothing of it is left: after a logout, say), so the work under its ticket goes on; a loop that ended by itself (it was killed, or it crashed) is not started again, and kfk says so ([how](shutdown.md)). Not while the token store cannot be read, or no account that is on holds a token: then no node is started, the hold stays and no loop is started, and kfk says so. A node that runs `kfk up` while the fleet is held is refused. What is running already is left as it is. See [Getting started](getting-started.md#3-start-the-fleet). |
| `kfk down [-s, --stop \| -F, --finish] [-a, --all] [-n, --nodes]` | Takes the fleet down so that `kfk up` goes on with the work where it was. It holds the fleet first: from then on no task is taken, no attempt begins, and `kfk run` and `kfk exec` are refused. It stops diwan, and then every node between two turns: a node in the middle of a turn is told to end it, and is waited for up to `down_wait_s`. Then the agents. While attempts are running, a plain `kfk down` names them, changes nothing and asks for `--stop` (they are ended once the nodes are down; their attempts are not counted, and their tasks go back to `todo`) or `--finish` (they are waited for, however long they take). Then a runner that holds a task with no attempt lets go of it, and the loops of `kfk exec` are ended: their records stay, and `kfk up` starts them again. `--all` stops the web view and the PostgreSQL of the log archive as well; without it they keep running. `--nodes` stops diwan and the nodes at once, and nothing else: the fleet is not held, and agents, checks and loops go on by themselves; it goes with none of the other options (`--force`, `-f`, was its name before v0.0.19 and is still taken). Tasks, accounts and history are untouched, and nothing of the work is lost: it is on record in kfk, not in the sessions. Interrupted, it leaves the fleet held: `kfk down --stop` finishes it, `kfk up` goes on. A `kfk up` that is run while it still waits ends it: it takes nothing more down, and its exit status is 1; what it took down in the moment before it saw so, `kfk up` starts again. A node that runs it is refused. See [Taking the fleet down](shutdown.md). |
| `kfk attach` | Opens the tmux session on cos. Detach with `Ctrl-b d`; the fleet keeps running. Other nodes are other windows: `Ctrl-b n`. From inside the tmux server the fleet is on, the client is switched to cos; from inside another tmux server, kfk says so and does nothing (detach first, or use a terminal outside tmux). |
| `kfk status [-j, --json]` | Fleet state (`up`, `down`, or `unknown` while tmux gives no answer; in the JSON `fleet_up` is `null` then): each seat with the state of its node (`up`; `dead`: its window is there, its Claude Code is not; `down`: no window; `stopped`; `unknown`: its process is alive and tmux shows no window of it, or tmux gives no answer), its slot (`4 pinned` for a slot its owner named), usage, model and context size, and what it owns that is running, waiting or blocked; how many orchestrators are up, of how many at the most; how each API key stands that is on or that kfk turned off, and while one is on, which subscriptions were refused at sign-in; the attempts that are running; each ticket that waits for you (`needs you:`), with what it asks, and how many other tickets are blocked, by the node that owns them; where the open milestones stand, and why the tasks that are to do beneath them have not begun ([Where the work stands](tasks-and-checks.md#where-the-work-stands)); what the last 24 hours delivered and cost. A task whose runner died is put back in the queue first. While the fleet is held (`kfk down`), a line says so and since when. `--json` gives one object: `fleet_up`, `held_since` (when the fleet was held, in seconds since 1970, or null), `diwan` (its process id, or null), and the arrays `seats` (`state` is what kfk has on record, `up` for each node that is to run; `node` is how the node is now, one of the states above), `running` and `blocked` (the 200 newest blocked tickets; `asks_owner` says of each whether it waits for you). |
| `kfk report [-d, --days <DAYS>]` | Tasks passed and agent runs, weighted tokens for agents and for nodes, tokens per passed task, coordination share, per-node spend, the sessions of each node (how many, how often compacted, what a new one reads before its first step: [Sessions](sessions.md#what-the-numbers-say)), how many agent runs were compacted, how many ran on an API key and what these cost by Claude Code's estimate at list price (only where there are any; what a run that is at work or was cut short has used may be missing from it, and what is billed stands in the Claude Console), what the reviews took (the tasks added with `--reviews`: their runs and share, the piece of work with the most rounds, the pieces sent back three times or more), pass rate by class and model, milestones. Also how many agents were at work at once, on average and at the most (by the attempts that began in the period; the time a check waited for something outside is not counted), and where the open work stands now, whatever the period: the open milestones by how they stand, with how many, the one that has stood still the longest and their owners, the tasks that are to do beneath them by why they have not begun, and the milestones under which a task can start and no loop runs ([Where the work stands](tasks-and-checks.md#where-the-work-stands)). Default 1 day; `0.5` is twelve hours. |

## Orchestrators

| Command | Does |
| --- | --- |
| `kfk orch start [-m, --model <MODEL>] [-e, --effort <EFFORT>]` | Starts an orchestrator with a new session on the account that suits it best, by what every account says when it is asked about the orchestrator's model ([how](accounts.md#for-a-node)), and prints its name. Refused, and nothing is started, while the token store cannot be read or no account that is on holds a token. The name is the lowest from `o1` on that no orchestrator has had; once each name up to `max_orchestrators` (`o1` to `o7`) has been used, the lowest that is stopped. Refused while the fleet is down, and while every name up to `max_orchestrators` is up. Without `--model` and `--effort`, the settings `orch_model` and `orch_effort`. Normally cos runs this. |
| `kfk orch stop <SEAT>` | Stops it. Refused while it owns open tasks (`kfk task ls --owner <seat> --open` lists them). |
| `kfk orch ls` | Every seat and its account, cos included: the same list as `kfk seat ls`. |

## Sessions

A node's session is replaced by a new one before it grows old, and the new one picks the work up from the store.
[Sessions](sessions.md) says when and how.

| Command | Does |
| --- | --- |
| `kfk fresh <SEAT> [-n, --now]` | Gives a node a new session. As the node's turn ends it is asked for its hand-off; diwan then starts it again with a new session, which reads `kfk brief` and goes on. A node that is doing nothing gets there when its next turn ends. `--now` does not wait: the node is started again at once, in the middle of what it does, and no hand-off is asked for. A node that is not running is given its new session when it is next started. Refused for a seat that has no session, and `--now` for a node that is up while a new session could not start: the token store cannot be read, or no account that is on holds a token. kfk does this by itself once a session has grown (`node_fresh`, `node_compactions`). |
| `kfk handoff [TEXT] [-s, --seat <SEAT>]` | What a node's session leaves for the one after it: what it is in the middle of, what it waits for, what it was last told. `TEXT` is the text, `-` for standard input, or `@file`. At most 6000 characters: a longer one is refused, and so is an empty one. It takes the place of the one before. Written by a node whose session is due for a new one (kfk asked, or the session has grown), it ends that session with the turn; in a session that is small it is kept and the session goes on. With `--seat` it is written for another seat and ends nothing. Without `TEXT`: the hand-off the seat has now. Without `--seat`: the node that calls (`KFK_SEAT`); outside a node the seat has to be named. |
| `kfk brief [SEAT]` | Where a seat's work stands, on one page of at most 24000 characters: what the session before left, then the open tickets as the store has them. For cos: the open goals with their open milestones (each with its branch on record), the milestones that closed since, what waits for the owner, the orchestrators. For an orchestrator: its open milestones with the branch on record (and which tasks were done since), and what is running, blocked and failed beneath each, and the tickets that their own check set aside with 69 and that were neither changed nor noted for two days (how many, and the first twenty by name). A new session is told to read it in its first prompt. It changes nothing. Without `SEAT`: the node that calls. |

## Tasks

| Command | Does |
| --- | --- |
| `kfk task` | The open tickets, as `kfk task ls --open`. |
| `kfk task add <TITLE> [options]` | Adds a ticket and prints its label (`G-1`, `M-2`, `T-3`, `T-3.1`). A task or sub task that cannot run yet (it lacks a spec, a definition of done or a check) has a note after its label. A sub task added under a task that is blocked or failed puts that task back to `todo`; under one that is running it is refused. Options below. |
| `kfk task ls [options]` | Lists tickets, oldest first; of more than `--limit` (60), the newest. Each with the ticket it is under, its status, owner and class, its attempts, how long ago it last changed, and its title. Options below. |
| `kfk task show <ID> [-j, --json]` | The ticket, what it holds by status, what it reviews or by which tasks it is reviewed (with the rounds of review so far: [Reviews](tasks-and-checks.md#reviews)), every attempt, the tail of the last failing check and of the agent's last words, where its worktree is and on which branch, with the commit that branch began at, the branch a milestone was integrated on (with where it is now, and the tasks that were done since), and its notes. `--json` gives one object: the ticket, with its attempts as `runs`, the branches on record as `branches`, and as `starts` the commits its own branches began at (`git_dir` is the git directory that the repository's worktrees share). |
| `kfk task set <ID> <KEY=VALUE>...` | Changes fields: `title spec dod tests eval check repo base class model effort timeout max_attempts owner deps parent reviews result`. A value is text, `@file` for what a file holds, or `-` for standard input. `deps` takes labels (`deps=T-3,T-4`). `parent` moves a milestone under a goal, or a task under a milestone. `reviews` takes the label of the ticket whose work the task reviews, and no value makes it no review (`reviews=`). `timeout` (seconds) and `max_attempts` take a whole number and refuse anything else; no value puts the ticket back to the setting (`timeout=`). `result` is what the ticket says of how it stands (what was delivered, why it is blocked); the commands that change a status write it, and here it is put right by hand, or taken off with no value (`result=`). What it said before is kept as a note on the ticket, and a closed ticket keeps the time it was closed at. A question taken off a blocked ticket this way leaves the owner's lists while the ticket stays blocked: `kfk task reopen` is the command that answers one. |
| `kfk task note <ID> <TEXT>` | Records a decision or a fact on the ticket; `kfk task show` lists the notes. |
| `kfk task branch <ID> <BRANCH> [-r, --repo <DIR>]` | Puts on record on which branch a milestone's work was integrated, and the commit that branch is at now; `kfk task show` says it, and whether the branch has moved since. One branch in each repository (`--repo`: another than the milestone's own); said again, the new one takes the place of the old, and `''` takes it off. On stderr it names tasks whose commits the branch does not hold, tasks that left commits in a repository without a branch on record, and a branch that has no commit of its own ([more](tasks-and-checks.md#writing-the-check)). Refused for what the work lands on (`main`, `master`, the default branch of `origin`, and in its own repository the milestone's `base`). Pushes nothing. |
| `kfk task done <ID> [-r, --result <TEXT>] [-f, --force]` | Runs the ticket's check and marks it done only on exit 0; otherwise it exits 3. The check runs in the repository of the ticket, not in a task's worktree, so what was done there is seen once its branch is in that checkout; where the ticket has no repository, or it is not there, in the directory kfk is called from. A ticket with no check is marked done unchecked. Refused while kfk is running the ticket, and while anything beneath it is open unless `--force`; what is left open beneath it is then nobody's work: `kfk exec` on a ticket above neither runs nor counts it. `--result` is what was delivered; without it the ticket keeps the result it has. |
| `kfk task fail <ID> [-r, --result <TEXT>]` | Marks it failed; `--result` is the reason. |
| `kfk task block <ID> [-r, --result <TEXT>]` | Waiting on something outside kfk; `--result` says what. A result that says `needs owner` puts it under "Needs you", in the web view and in `kfk status`. |
| `kfk task cancel <ID> [-r, --result <TEXT>]` | Drops the ticket and what is `todo` or `blocked` beneath it. It stops no agent: a task beneath it that is running stays running, and the agent of a ticket that was itself running works on. `kfk task pause <id> --stop` stops the agents first. |
| `kfk task reopen <ID>` | Back to `todo`, attempts counted from none. What the ticket had asked you (`needs owner`) is taken off it and stays in its notes; so too when it is closed without a new result. A review that runs once more is one more round of review of what it reads: kfk says where that work stands, once that matters ([Reviews](tasks-and-checks.md#reviews)). |
| `kfk task new-worktree <ID>` | Gives the task another worktree, with a branch of its own (`wt/T7-2`, `kfk/T7-2`), when the one it has cannot be worked in (half-made, not a worktree, another one's) or git will not make it. Its next attempt (after `kfk task reopen <id>`) makes the worktree. The branch begins at the task's earlier work (the branch an attempt of it worked on last, or, where that is gone, what its worktree is on) and is made at once there: what is committed there afterwards is not in it, so commit what you want kept first. Where there is none, the next attempt makes it, at the base. Open tasks based on the old branch are based on the new one, unless they have begun on work of their own (also those with a branch of their own already, which is worked on as it is). Moves and removes nothing. Refused for a worktree that is whole, for a task that is done or cancelled, and while an attempt of the task is running. |
| `kfk task pause <ID> [-s, --stop \| -F, --finish]` | Holds the ticket and everything beneath it: nothing there starts until it is resumed. If agents are at work there, it lists them, changes nothing, and asks for `--stop` (end them now; their attempts are not counted) or `--finish` (let them finish their attempts). |
| `kfk task resume <ID>` | Releases it. A `kfk exec` that was waiting carries on. Says so if a ticket above is still paused. |

In `--json` output, `id`, `parent` and `deps` are labels, so they can be passed straight back to any command; `key`
is the store's own number of the ticket. The `kind` of an attempt is that of the account it ran on (`sub`, a
subscription, or `key`, an API key), not the ticket's. `asks_owner` is true for a ticket that waits for you: it is blocked, and a
node or you said `needs owner`. A task that its check set aside (exit 69) is its orchestrator's, and does not.

The options of `kfk task add`:

| Option | Meaning |
| --- | --- |
| `-p, --parent <ID>` | The ticket it goes under. Its kind follows: under a goal it is a milestone, under a milestone a task, under a task a sub task. It takes its owner and repository from there unless it names them. |
| `-k, --kind <KIND>` | `goal`, `milestone`, `task` or `sub`: says the kind outright. Needed for a goal. A ticket added on its own is a task, or a milestone when it has an `--owner`. |
| `-o, --owner <SEAT>` | The orchestrator that owns it. Default: the parent's owner, else the calling node (nobody, from your own shell). |
| `-s, --spec <TEXT>` | What and why: text, `-` for standard input, or `@file`. |
| `-d, --dod <TEXT>` | The observable end state; text, `-` or `@file`. |
| `-c, --check <COMMAND>` | Exit status 0 means done; 75 says not yet, 69 that what it needs is not there ([Writing the check](tasks-and-checks.md#writing-the-check)). |
| `-t, --tests <TEXT>` | Optional: test cases, in words. Given to the agent. |
| `-E, --eval <TEXT>` | Optional: what the result is judged on. Given to the agent. |
| `-r, --repo <DIR>` | A directory that is there. Default: the parent's repository, else the default directory (the setting `project_dir`); with neither, the agent works in `<data home>/work/T<n>`. |
| `-b, --base <REF>` | Where the task's branch starts: a branch, a tag or a commit. A branch that is not here is taken from the remote that has it, as it was fetched last: the one in git's setting `checkout.defaultRemote`, then `origin`, and another only where no two of them have it. Default: the repository's `HEAD`. |
| `-C, --class <CLASS>` | `mech`, `impl`, `hard` or `deep`. Default `impl`. |
| `-m, --model <MODEL>` | The model of every attempt, instead of the class ladder's. |
| `-e, --effort <EFFORT>` | The effort of every attempt, instead of the class ladder's. |
| `-T, --timeout <SECONDS>` | Per attempt. Default `timeout_s` (1200). |
| `-a, --max-attempts <N>` | Attempts before it is failed. Default `max_attempts` (3). |
| `-D, --dep <ID>` | A ticket that must be done first. Repeatable. It cannot be the ticket itself, one above it or one beneath it. |
| `-R, --reviews <ID>` | The ticket whose work this task reviews. kfk counts the rounds of review of that work, and says when it has its two full reviews or was sent back three times ([Reviews](tasks-and-checks.md#reviews)). The check of a review says 0 when it approves, 69 when it asks for changes. |

The options of `kfk task ls`:

| Option | Meaning |
| --- | --- |
| `-o, --owner <SEAT>` | Only tickets that this seat owns (`o1`, ..., or `cos`); `''` lists those that nobody owns. |
| `-p, --parent <ID>` | Only tickets directly under this one. |
| `-s, --status <STATUS>` | Only tickets with this status: `todo`, `running`, `done`, `failed`, `blocked` or `cancelled`. A paused one keeps the status it had. |
| `-k, --kind <KIND>` | Only tickets of this kind: `goal`, `milestone`, `task` or `sub`. |
| `-O, --open` | Only open tickets: todo, running or blocked. |
| `-j, --json` | A JSON array of the tickets instead of the table. |
| `-n, --limit <N>` | At most this many, the newest. Default 60; `0` is taken as 60. |

## Running

| Command | Does |
| --- | --- |
| `kfk run <ID> [-d, --detach]` | Runs one task or sub task until it settles: an agent per attempt, the check after each, and after a failure the next attempt one rung up the ladder of its class. A task that is `todo`, `blocked` or `failed` is run; a failed one begins at the first rung again. Refused, with exit status 1, while the fleet is held (`kfk down`; `kfk up` lifts the hold), for a task that is paused, running, done or cancelled, for one that lacks a spec, a definition of done or a check, and for a goal, a milestone and a task that holds sub tasks (`kfk exec` runs what they hold). `--detach` starts it and returns at once; `kfk wait <id>` waits for it. |
| `kfk exec <ID> [-j, --jobs <N>] [-d, --detach]` | Runs every task and sub task under a ticket (a goal, a milestone or a task with sub tasks) that is `todo`, in dependency order, in parallel, and prints one summary. One loop runs the work under a ticket: a second `kfk exec` on it while that loop runs starts none of its own, waits for it, and prints the same summary. A task waits for its own dependencies and for those of every ticket above it. A task that is `blocked` or `failed` is left as it is: `kfk run <id>` runs it, or `kfk task reopen <id>` makes it `todo` again for the next `kfk exec`. Paused work is waited for: the command returns once it has been resumed and has settled. Refuses if one lacks a spec, a definition of done or a check. `--jobs` is how many of its tasks run at once (default: as many as `max_agents`, which bounds the agents of all commands together); with `--jobs`, a task whose check only waits (exit 75) holds a place. `--detach` starts it and returns at once; `kfk task ls --parent <id>` follows it. Refused while the fleet is held (`kfk down`). A loop that `kfk down` ends leaves its record, and `kfk up` starts it again: a `kfk exec` that was waiting for it ends with the summary and says that the fleet was taken down. After an upgrade a loop that v0.0.28 or later started goes on as the kfk that is installed, by itself, once none of its runners is at work; it is the same process, and whoever waits for it waits on ([Architecture](architecture.md#processes)). |
| `kfk wait <ID>` | Blocks until a task settles, then prints its attempts and how it ended, as `kfk run` does. A ticket that is not running is answered for at once; of one that is `todo` while the fleet is held, it says that it waits for `kfk up`. |
| `kfk land [ID] [-a, --all] [-g, --github] [-j, --json]` | Which finished work is ready to go to the main branch of its repository ([Landing](tasks-and-checks.md#landing)): every milestone with a branch on record, by repository, as `ready`, `held`, `not yet`, `no remote` or `in main`, with the reason; then the finished milestones without a branch on record whose work is in no main branch, each with the `kfk task branch` command for it (those finished before kfk noted where tasks begin are counted, and listed with `--all`). With a milestone: that one alone, with its commits (at most 50) and who wrote them. Git is asked about what was fetched last: kfk fetches nothing, sends nothing and changes no repository. `--github`: GitHub is asked as well, through `gh` and as the login that the setting [`land_as`](configuration.md#landing) names, whether the branch is there and how its pull request stands ([what GitHub has of it](tasks-and-checks.md#what-github-has-of-it)). |

## Accounts and seats

| Command | Does |
| --- | --- |
| `kfk auth [SLOTS] [-p, --paste] [-f, --from-log <FILE>] [-l, --label <EMAIL>] [-K, --api-key]` | Signs in an account and stores its token. With no slot, in the next free one: the lowest that holds no account and no token. `SLOTS` is one slot, a list (`3,12`) or a range (`10-20`), and each is written whatever it holds, but for an API key, which is refused: that is how an account is signed in again, or replaced. It asks for the account's label (its email) unless `--label` gives it; for a slot that holds an account, the label it has is on offer and Enter keeps it. `--paste` takes a token that `claude setup-token` has given already, from standard input, with no browser sign-in. `--from-log` takes the token from the transcript of a sign-in that kfk kept (it names the file, and this command, when it keeps one); it is not looked at with `--paste`. `--api-key` takes [an API key](accounts.md#an-api-key) of the Claude Console, billed by use, into one slot: kfk asks for it without showing it (or reads one line of standard input), tries it with one small call, and stores it if it works. Nothing runs on it until `kfk on <slot> --usd <dollars>`. Without a slot it goes into the next free one, on which nothing still runs; a slot that is named must be empty, or hold an API key, which the new one replaces once it has been tried. It is refused in a node, an agent and a session of Claude Code, and goes with neither `--paste` nor `--from-log`. |
| `kfk accounts` (alias `kfk ls`) | The pool: each slot with its label, the day it was signed in, its state (`ok`, `off`, `NO TOKEN`; of an API key `on`, `off`, `NO KEY`), its kind (`sub`: a subscription; `key`: an API key, with what agents have used of its amount below the table), its usage windows and when the fullest resets, and the seats and agents on it now. |
| `kfk check [SLOTS] [-m, --model <MODEL>]` | One small call per slot: `ok`, `REJECTED`, or `call failed`; or `not asked: <why>`, where the slot holds no token or the token store cannot be read. Refreshes the usage windows. Without a slot, or with `all`: the pool; with none in it, or none but accounts on an API key, the saved login. Exit status 1 when one is not ok. An account on an API key is asked only where its slot is the one that is named, without `--model`, and not from a node, an agent or a session of Claude Code: each question to it is paid for, and nothing of the answer is kept. Otherwise it is `not asked: ...`, which is not ok only where its slot is named. `--model` asks on that model as kfk asks before it places a node, keeps the answer under the model's family, and says `ok | <windows>`, `full for <family> until <time>`, `REJECTED`, `call failed (<why>)`, or `not asked: <why>` (the slot holds no token, the token store cannot be read, or the 60 seconds for all the questions were over before its turn; nothing is kept for it); a slot that is full or was not asked is not ok. A request on fable reports fable's own window, which the plain call (on haiku) does not. |
| `kfk off <SLOT>` / `kfk on <SLOT> [-u, --usd <DOLLARS>]` | Takes an account out of the choice for new agents and seats, or puts it back. An account on [an API key](accounts.md#what-agents-may-spend-on-it) is turned on for agents only, with `--usd`: how many US dollars they may spend on it, by an estimate, before kfk turns it off. It is asked one small question first, and stays as it was if that fails; given again, the amount begins anew. This is refused in a node, an agent and a session of Claude Code; `kfk off` is not. A subscription takes no `--usd`. A node that runs on an account that is off stays there until its next start, and is then put on another. With every account off, new agents and nodes run on the saved login, which the command says; nodes start there also while the token store cannot be read. |
| `kfk label <SLOT> <EMAIL>` | Gives the account in a slot another label, for one that was mistyped. No new sign-in: the token, the usage windows and the nodes on the account stay as they are. |
| `kfk rm <SLOT> [-y, --yes]` | Removes the account and its Keychain entry; the token itself stays valid until it expires, and an API key until it is revoked in the Claude Console. Asks for the word `yes` unless `--yes`. Its seats are pinned no longer, and are moved to the account that suits them best among the others, after the accounts are asked (the saved login when no other account is on); a node that is running is restarted there with its session kept. When no other account will do, the account is removed all the same and the command ends with an error; its seats get an account at their next start. |
| `kfk swap <SEAT> [SLOT] [-n, --no-restart]` | Moves a node to another account. A slot that is named must hold an account that is on, with its token, and **pins** the seat there: kfk leaves it on that account while the account has room for it, and moves it when the account is full. Without a slot the accounts are asked about the node's model, and the node goes to the best of the others (tiers 1 to 4 of [the choice](accounts.md#for-a-node): one that answered with room and has no other node on it first, then one with fewer other nodes, then one with more room), and the pin is taken off; when none will do, the command fails and nothing changes, the pin included. A live node is restarted with its session kept, unless `--no-restart`: then it moves at its next start, yours or diwan's, and diwan starts it there when it is at a usage limit on the account it runs on. |
| `kfk seat`, `kfk seat ls` | Each seat with the state of its node, its slot (`4 pinned` for a slot its owner named) and account, that account's usage, its model and effort, its context size, and how long ago it was last started or put on its slot. |
| `kfk seat set <SEAT> <SLOT>` | Puts a seat on a slot at its next start, and pins it there (`kfk swap` moves a node that is running). The slot must hold an account that is on, with its token. A node that runs on another account goes there when diwan finds it at a usage limit where it runs, while the slot has room for it ([how](accounts.md#limits-in-mid-flight)). |
| `kfk seat auto <SEAT>` | Takes the pin off a seat: kfk chooses its account again from the node's next start. A node that runs is not moved for it. |
| `kfk as <SLOT\|SEAT> <COMMAND>...` | Runs a command with that account's token (`CLAUDE_CODE_OAUTH_TOKEN`) and its slot (`KFK_SLOT`) in its environment; the `CLAUDE_CODE_*` settings and `ANTHROPIC_API_KEY` of the caller are not passed on. A seat stands for the account it is on; on the saved login the command gets no token. A number that is no account of the pool is refused. kfk becomes the command, so its exit status is the command's. |

## Services

| Command | Does |
| --- | --- |
| `kfk diwan [start \| stop \| status \| once]` | The zero-LLM layer that keeps the nodes up. Without an action, `status`: whether it runs, and its last ten events. `once` does one round now, in this command, and prints what it did; it does not copy transcripts into the log archive, which the process in the background does after each round (`kfk logs sync` does it by hand). |
| `kfk notify [status \| slack \| test \| off]` | Where diwan says that the fleet as a whole is in trouble: one line to a Slack webhook of yours ([Notices](diwan.md#notices)). Without an action, `status`: whether notices are on, and the last five. `slack` turns them on: it asks for the webhook without showing it (or reads it from standard input), keeps it in the Keychain and sends a line to try it. `test` sends one line now. `off` turns them off and forgets the webhook. |
| `kfk tidy [-y, --yes] [-d, --days <DAYS>]` | The worktrees of closed tasks ([Tidying](diwan.md#tidying)). Without `--yes` it says how many worktrees are under `<data home>/wt`, how many are due (their task was closed, done or cancelled, `tidy_after_days` (3) ago or longer, and no open review reads it), and why the others stay, by reason. With `--yes` it asks git to remove those that are due, one after the other and at low priority (`git worktree remove`, never forced), and says each by name: removed, or why it stays. Git refuses a worktree with changes or files that were not committed; kfk keeps one whose HEAD is on no branch at a commit that is on none either, and one that is not whole. What git ignores in a worktree goes with it. The branches stay. `--days` takes the place of the setting for this once (`0.5` is twelve hours). One tidy at a time works on a data home. |
| `kfk web [start \| stop \| status \| run]` | The web view. Without an action, `status`. `run` serves from this command until it is stopped. |
| `kfk logs [init \| sync \| status \| stop]` | The PostgreSQL log archive. Without an action, `status`. `stop` stops its PostgreSQL; while diwan runs, it starts it again after its next round. |
| `kfk logs cat <PATH>` | Prints an archived file to standard output, each line as PostgreSQL keeps it (the same JSON, not the same bytes). `PATH` is the full path the file was archived under. The archive's PostgreSQL has to be running (`kfk logs sync` starts it). |

## Configuration

| Command | Does |
| --- | --- |
| `kfk config` | Every key, its value, and the default where it differs (`(default 8)`, or `(empty by default)`); a key that the settings file names at its default is marked `(set; the default too)`; then where the settings file is, and through which link if it is kept outside the data home. `--move-to <file>` (`-m`): keep the file there, with a link to it in the data home; where a link in the data home already leads to another file, nothing is moved and the exit status is 1 ([Configuration](configuration.md#where-the-file-is)). |
| `kfk config <KEY>` | One value. A key that is not a setting is refused, with exit status 1: `unknown setting "<key>" (kfk config lists them)`; for a name that a setting had before, kfk says the name it has now. |
| `kfk config <KEY> <VALUE>` | Sets it: the settings file then names the key. Refused when the value is not of the setting's kind (a number, `on` or `off`, text) or the key is not a setting. A number is kept in one spelling (`1e3` is `1000`). `land_as` is refused where it names a repository or an owner that kfk does not know, and answered with what it means for each that it does. `project_dir` is stored as a full path, with a note when it is not a directory at that moment. A value that begins with a dash goes after `--`. |
| `kfk config <KEY> -u, --unset` | Takes the key out of the settings file: it is at its default again, and kfk says what that is (`max_agents = 8 (the default)`, `pg_bin is empty (the default)`). It takes no value. Refused for a key that is not a setting. |

The settings file can be edited by hand as well. See [Configuration](configuration.md).

## Recipes

```sh
# what is waiting on me?
kfk status --json | jq -r '.blocked[] | select(.asks_owner) | "\(.id) \(.result)"'

# which nodes are to run and are not up?
kfk status --json | jq -r '.seats[] | select(.state == "up" and .node != "up") | "\(.seat) \(.node)"'

# every task that needed more than one attempt this week
kfk task ls --limit 500 --json | jq -r '.[] | select(.attempts > 1) | "\(.id) \(.class) \(.attempts) \(.title)"'

# run a milestone and get notified
kfk exec M-12; osascript -e 'display notification "M-12 settled" with title "kfk"'

# follow one agent while it works
tail -f ~/.kfk/runs/<run id>/stream.jsonl | jq -r 'select(.type=="assistant") | .message.content[]? | .text // .name'

# the cost of one milestone
kfk task ls --parent M-12 --json | jq '[.[].id]'    # then: kfk task show <id> for each
```
