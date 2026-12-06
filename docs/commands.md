# Commands

`kfk -h` lists every command; `kfk <command> -h` shows its flags; `kfk --version` prints the version. A ticket is
named by its label: a goal `G-1`, a milestone `M-2`, a task `T-3`, a sub task `T-3.1`. A label is accepted however
it is typed (`T-3`, `T3`, `3`).

Output is plain text in aligned columns, made to be piped. Commands that list things have `--json` where a script
would want it. A closed pipe (`kfk task ls | head -3`) ends kfk quietly.

## Exit status

| Status | Meaning |
| --- | --- |
| 0 | Success. For `run`, `wait`, `exec`: the task, or everything under the ticket, is done. |
| 1 | An error, printed as `kfk: <what and what to do>`. For `check`: at least one account is not ok. |
| 2 | Bad command line. |
| 3 | The work settled but is not done: a task failed or is blocked, or `task done` was refused by the check. |

## Fleet

| Command | Does |
| --- | --- |
| `kfk up [--dir <path>] [--fresh]` | Starts cos, diwan and the web view. `--dir` is the directory to start in: a full path, `~/...`, or a path from where you are (`.`, `./app`, `../other`; refused when the directory you are in has been removed). It is saved as the default (the setting `project_dir`), unless the default is a full path that leads there already, and without `--dir` the default is taken. An empty `--dir ""` is refused. Where there is no directory to take (none is saved yet, or the one named or saved is not there or is not a directory), kfk asks, and offers by number what there is: the default, the directory you are in, making the missing one where one can be made; the path of another directory can be typed instead. With nothing to read an answer from it fails (`no answer: ... kfk up --dir <path>`) and starts nothing. `kfk up` does not move a node that is up: where one stands in another directory than this start is in, kfk says so (`note - cos is up and stays in the directory it was started in; ...`), and the node is in the new one from its next start, whoever starts it (you, with `kfk down` and `kfk up` or with `kfk swap`, or diwan). cos resumes its last conversation unless `--fresh`. Orchestrators that were up when their windows went away (a reboot, a tmux server that ended) are started again; those that `kfk down` stopped stay stopped. See [Getting started](getting-started.md#3-start-the-fleet). |
| `kfk down [--force]` | Stops diwan and every node. Refuses while agents are running unless `--force`; agents then finish on their own. Tasks, accounts and history are untouched. The web view keeps running. |
| `kfk attach` | Opens the tmux session on cos. Detach with `Ctrl-b d`. Other nodes are other windows: `Ctrl-b n`. |
| `kfk status [--json]` | Fleet state, each node with its account, usage, context and queue, running agents, blocked tasks, the last 24 hours. |
| `kfk report [--days <n>]` | Tasks passed, weighted tokens for agents and for nodes, tokens per passed task, coordination share, per-node spend, pass rate by class and model, milestones. Default 1 day. |

## Orchestrators

| Command | Does |
| --- | --- |
| `kfk orch start [--model <m>] [--effort <e>]` | Starts an orchestrator with a fresh session on the best account and prints its name (`o1`..). Normally cos runs this. Fails when `max_orchestrators` are up. |
| `kfk orch stop <name>` | Stops it. Refused while it owns open tasks. |
| `kfk orch ls` | Nodes and their accounts. |

## Tasks

| Command | Does |
| --- | --- |
| `kfk task` | Open tasks. |
| `kfk task add "<title>" [flags]` | Adds a ticket and prints its label (`G-1`, `M-2`, `T-3`, `T-3.1`). Flags below. |
| `kfk task ls [--owner <o>] [--parent <id>] [--kind <k>] [--status <s>] [--open] [--limit <n>] [--json]` | Lists tickets, oldest first, the newest `--limit` (60). `--kind` is `goal`, `milestone`, `task` or `sub`. |
| `kfk task show <id> [--json]` | The ticket, what it holds by status, every attempt, the tail of the last failing check and of the agent's last words, and its notes. |
| `kfk task set <id> key=value ...` | Changes fields: `title spec dod tests eval check repo base class model effort timeout max_attempts owner deps parent`. A value may be `@file`. `deps` takes labels (`deps=T-3,T-4`). `parent` moves a milestone under a goal, or a task under a milestone. |
| `kfk task note <id> "<text>"` | Records a decision or a fact on the ticket. |
| `kfk task done <id> [--result "<text>"] [--force]` | Runs the ticket's check; marks it done only on exit 0. Refuses while anything beneath it is open unless `--force`; what is left open beneath it is then nobody's work: `kfk exec` on a ticket above neither runs nor counts it. |
| `kfk task fail <id> [--result "<why>"]` | Marks it failed. |
| `kfk task block <id> [--result "<why>"]` | Waiting on something outside kfk. A result that starts `needs owner:` puts it under "Needs you". |
| `kfk task cancel <id> [--result "<why>"]` | Drops it and everything still open beneath it. |
| `kfk task reopen <id>` | Back to `todo`, attempts reset. |
| `kfk task new-worktree <id>` | Gives the task another worktree, with a branch of its own (`wt/T7-2`, `kfk/T7-2`), when the one it has cannot be worked in (half-made, not a worktree, another one's) or git will not make it. Its next attempt (after `kfk task reopen <id>`) makes the worktree. The branch begins at the task's earlier work (the branch an attempt of it worked on last, or, where that is gone, what its worktree is on) and is made at once there: what is committed there afterwards is not in it, so commit what you want kept first. Where there is none, the next attempt makes it, at the base. Open tasks based on the old branch are based on the new one, unless they have begun on work of their own (also those with a branch of their own already, which is worked on as it is). Moves and removes nothing. Refused for a worktree that is whole, and while an attempt of the task is running. |
| `kfk task pause <id> [--stop \| --finish]` | Holds the ticket and everything beneath it: nothing there starts until it is resumed. If agents are at work there, it lists them and asks for `--stop` (end them now; their attempts are not counted) or `--finish` (let them finish their attempts). |
| `kfk task resume <id>` | Releases it. A `kfk exec` that was waiting carries on. Says so if a ticket above is still paused. |

In `--json` output, `id`, `parent` and `deps` are labels, so they can be passed straight back to any command.

`kfk task add` flags:

| Flag | Meaning |
| --- | --- |
| `--parent <id>` | The ticket it goes under. Its kind follows: under a goal it is a milestone, under a milestone a task, under a task a sub task. |
| `--kind goal\|milestone\|task\|sub` | Says the kind outright. Needed for a goal. A ticket added on its own is a task, or a milestone when it has an `--owner`. |
| `--owner <seat>` | The orchestrator that owns it. Default: the parent's owner, else the calling node. |
| `--spec <text \| - \| @file>` | What and why. |
| `--dod <text \| - \| @file>` | The observable end state. |
| `--check '<command>'` | Exit status 0 means done. |
| `--tests <text \| - \| @file>` | Optional: test cases, in words. Given to the agent. |
| `--eval <text \| - \| @file>` | Optional: what the result is judged on. Given to the agent. |
| `--class mech\|impl\|hard\|deep` | Default `impl`. |
| `--repo <path>` | Default: the parent's repository, else the default directory (the setting `project_dir`). |
| `--base <ref>` | Where the task's branch starts. Default: the repository's `HEAD`. |
| `--dep <id>` | A ticket that must be done first. Repeatable. It cannot be the ticket itself, one above it or one beneath it. |
| `--model <m>`, `--effort <e>` | Pin them instead of using the class ladder. |
| `--timeout <seconds>` | Per attempt. Default `timeout_s`. |
| `--max-attempts <n>` | Default `max_attempts`. |

## Running

| Command | Does |
| --- | --- |
| `kfk run <id> [--detach]` | Runs one task or sub task until it settles: an agent per attempt, the check after each, escalation on failure. Refuses a goal, a milestone and a task that holds sub tasks. |
| `kfk exec <id> [--jobs <n>] [--detach]` | Runs every `todo` task and sub task under a ticket (a goal, a milestone or a task with sub tasks) in dependency order, in parallel, and prints one summary. A task waits for its own dependencies and for those of every ticket above it. Paused work is waited for: the command returns once it has been resumed and has settled. Refuses if one lacks a spec, a definition of done or a check. |
| `kfk wait <id>` | Blocks until a task settles, then prints its attempts and outcome. |

## Accounts and seats

| Command | Does |
| --- | --- |
| `kfk auth [<slots>] [--paste] [--from-log <file>] [--label <email>]` | Signs in an account and stores its token. With no slot, in the next free one: the lowest that holds no account. `<slots>` is one slot, a list (`3,12`) or a range (`10-20`), and each is written whatever it holds: that is how an account is signed in again, or replaced. It asks for the account's label (its email) unless `--label` gives it; for a slot that holds an account, the label it has is on offer and Enter keeps it. |
| `kfk accounts` (alias `kfk ls`) | The pool with usage windows and who is on each account. |
| `kfk check [<slots>]` | One small call per account: `ok`, `REJECTED`, or a non-auth failure. Refreshes usage windows. |
| `kfk off <slot>` / `kfk on <slot>` | Takes an account out of the choice, or puts it back. |
| `kfk label <slot> <email>` | Gives the account in a slot another label, for one that was mistyped. No new sign-in: the token, the usage windows and the nodes on the account stay as they are. |
| `kfk rm <slot> [--yes]` | Removes the account and its Keychain entry; nodes on it are moved. |
| `kfk swap <seat> [<slot>] [--no-restart]` | Moves a node to another account (default: the best one). A live node is restarted with its session kept. |
| `kfk seat ls` | Nodes and their accounts. |
| `kfk seat set <seat> <slot>` | Puts a seat on a slot at its next start. |
| `kfk as <slot \| seat> <command...>` | Runs a command with that account's token in its environment. |

## Services

| Command | Does |
| --- | --- |
| `kfk diwan [start \| stop \| status \| once]` | The zero-LLM layer. `once` runs a single round and prints what it did. |
| `kfk web [start \| stop \| status \| run]` | The web view. `run` stays in the foreground. |
| `kfk logs [init \| sync \| status \| stop]` | The PostgreSQL log archive. |
| `kfk logs cat <path>` | Prints an archived file to standard output. |

## Configuration

| Command | Does |
| --- | --- |
| `kfk config` | Every key, its value, and the default where it differs (`(default 8)`, or `(empty by default)`); then the path of the settings file, `<data home>/settings.json`. |
| `kfk config <key>` | One value. A key that is not a setting is refused, with exit status 1: `unknown setting "<key>" (kfk config lists them)`. |
| `kfk config <key> <value>` | Sets it: the settings file then names the key. Refused when the value is not of the setting's kind (a number, `on` or `off`, text) or the key is not a setting. A number is kept in one spelling (`1e3` is `1000`). `project_dir` is stored as a full path, with a note when it is not a directory at that moment. A value that begins with a dash goes after `--`. |
| `kfk config <key> --unset` | Takes the key out of the settings file: it is at its default again. Refused for a key that is not a setting. |

The settings file can be edited by hand as well. See [Configuration](configuration.md).

## Recipes

```sh
# what is waiting on me?
kfk status --json | jq -r '.blocked[] | "\(.id) \(.result)"'

# every task that needed more than one attempt this week
kfk task ls --limit 500 --json | jq -r '.[] | select(.attempts > 1) | "\(.id) \(.class) \(.attempts) \(.title)"'

# run a milestone and get notified
kfk exec M-12; osascript -e 'display notification "M-12 settled" with title "kfk"'

# follow one agent while it works
tail -f ~/.kfk/runs/<run id>/stream.jsonl | jq -r 'select(.type=="assistant") | .message.content[]? | .text // .name'

# the cost of one milestone
kfk task ls --parent M-12 --json | jq '[.[].id]'    # then: kfk task show <id> for each
```
