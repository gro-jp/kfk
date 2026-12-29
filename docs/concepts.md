# Concepts

## The three kinds of session

| | How many | Lives | Does | Never does |
| --- | --- | --- | --- | --- |
| **cos** (chief of staff) | 1 | As long as the fleet is up; its session is replaced by a new one before it grows old, and the new one picks the work up from the store | Talks to you. Writes goals and cuts them into milestones. Starts orchestrators. Reports results. | Implement. Launch agents. |
| **orchestrator** (`o1`..`o7`) | 0 to 7, started on demand | While it owns open work, in one session after another; stopped after 30 idle minutes | Cuts one milestone into tasks, runs them with `kfk exec`, integrates the result. | Implement tasks itself. Talk to you. |
| **agent** | Up to 8 at once | One attempt at one task: seconds to minutes | Exactly the task in its prompt, then exits. | Ask, report, or remember. |

cos and orchestrators are **nodes**: interactive Claude Code sessions in tmux windows. Agents are headless
`claude -p` processes.

A node outlives its sessions. What it knows that matters is in the store, so kfk gives it a new session once the
one it has has grown (450k tokens of context) or has run for a day, with a short hand-off from the old one and a
page that says where its work stands. No node works from a conversation that was compacted over and over. See [Sessions](sessions.md).

Their instructions are three short files in [`roles/`](../roles): `cos.md`, `orch.md` and `agent.md`. They are
compiled into the binary; edit them and rebuild to change how the fleet behaves.

## Goals, milestones, tasks and sub tasks

Everything kfk does is a **ticket**. There are four kinds, one under the other, and each is named by its label:

| Kind | Label | What it is | Written by |
| --- | --- | --- | --- |
| **goal** | `G-1` | What you want: "a website", "the release". | cos |
| **milestone** | `M-2` | One deliverable on the way: a feature or a fix, on a tested branch. An orchestrator owns it. | cos |
| **task** | `T-3` | One independently verifiable change, sized for 5 to 20 minutes of agent time. | the orchestrator |
| **sub task** | `T-3.1` | A part of a task that proved too large for one agent. | the orchestrator |

A goal holds milestones, a milestone holds tasks, a task holds sub tasks. Numbers count up within a kind (`G-1`,
`G-2`; `M-1`, `M-2`; `T-1`, `T-2`), and a sub task is numbered within its task (`T-2.1`, `T-2.2`). A milestone or a
task may also stand on its own, with nothing above it.

Agents run tasks and sub tasks that hold nothing. A ticket that holds others is never given to an agent: whoever
owns it closes it with `kfk task done` once what it holds is done, and kfk runs its own check first.

A label is accepted however it is typed: `T-3`, `T3`, `t3` and `3` are the same task.

A ticket has:

| Field | Meaning |
| --- | --- |
| `title` | One line. |
| `spec` | What to do and why, with the files, interfaces and constraints an agent with no memory needs. |
| `dod` | "Done when": the observable end state. |
| `check` | A shell command. Exit status 0 means done. |
| `tests`, `eval` | Optional: test cases in words, and what the result is judged on. The agent is given both. The check still decides. |
| `class` | `mech`, `impl`, `hard` or `deep`: how difficult it is. Decides the model. |
| `repo`, `base` | The git repository, and the branch or commit work starts from. |
| `deps` | Tickets that must be done first. What a milestone waits for, every task under it waits for. |
| `owner` | The orchestrator that owns it. |

A task without a spec, a definition of done **and** a check cannot be run. That rule is enforced by the store, not
by convention.

### Status

```
todo ──▶ running ──▶ done
            │
            ├──▶ failed     the check still fails after every attempt
            └──▶ blocked    kfk could not run it (no account with headroom, no binary), or someone marked
                            it as waiting on something outside kfk
cancelled                   dropped; what is todo or blocked beneath it is cancelled with it (a task that is
                            running is not stopped)
```

### Paused

Any ticket can be paused, whatever its status: `kfk task pause M-2`, or the button on the web view. A paused ticket
holds itself and everything beneath it: no task there is given to an agent and no new attempt begins until
`kfk task resume M-2`. Its status is kept, so a resumed ticket is where it was. A `kfk exec` that reaches paused
work waits for it and carries on by itself when it is resumed.

If agents are at work beneath the ticket when you pause it, kfk tells you which, and you choose:

- **stop** them now. Each attempt ends as `paused` and is not counted; the task goes back to `todo` and its
  worktree keeps what the agent had written, for the next agent to continue from.
- let them **finish**. The attempts in flight run to their end and their checks still decide, so a task may even
  be done while paused; a failed one waits, and gets its next attempt when the ticket is resumed (or is
  set `failed` then, if it has none left).

### Lanes

The web view sorts tickets into lanes derived from all this, left to right: **Planned** (a goal or milestone not
yet cut into tasks), **Queued**, **In flight**, **Paused**, **Stuck** (failed or blocked), **Needs you** (blocked
by a node, or by you, with a result that says `needs owner`; not what a check set aside) and **Done**. A ticket that holds others takes the most urgent lane found
beneath it; a paused ticket, and everything under it that is not finished, stands in Paused.

### Tickets from v0.0.1

v0.0.1 had two levels, both written `T<id>`: a stream and its tasks. The first time a later kfk opens such a data
home, each stream becomes a milestone (`M-1`, `M-2`, ... in the order they were made) with no goal above it, and
each of its tasks keeps its number (`T141` is `T-141`, so its branch `kfk/T141` and its worktree keep their names).
A stream is still found by its old label, and its page says what it was called. Put a milestone under a goal with
`kfk task set M-3 parent=G-1`.

## The check

The check is the only judge.

- kfk runs it itself, in the task's worktree, after the agent has exited. The agent's own claim of success is not
  consulted.
- A check should fail before the change and pass after it: a test, a build, a `grep`, a script.
- `kfk task done <id>` runs the task's check too, and refuses to mark it done on a non-zero exit.
- A check has its own time limit (`check_timeout_s`, 15 minutes). Running past it counts as exit 124.

## Attempts, classes and the ladder

Each try at a task is an **attempt**, recorded as a **run**. The model and reasoning effort of an attempt come from
the task's class:

| Class | For | Attempt 1 | Attempt 2 | Attempt 3 |
| --- | --- | --- | --- | --- |
| `mech` | Mechanical edits, renames, config | haiku / low | sonnet / medium | opus / high |
| `impl` | A well-specified change (the default) | sonnet / medium | opus / high | fable / high |
| `hard` | Cross-module changes, tricky debugging | opus / high | fable / high | fable / xhigh |
| `deep` | Design-level work, unknown root causes | fable / high | fable / max | fable / max |

When a check fails, the next attempt climbs one rung. It works in the same worktree and is shown the tail of the
failing check, so it fixes rather than starts over. After `max_attempts` (3) the task is `failed`.

The ladders are configuration (`ladder_mech` and so on); a task can also pin `--model` and `--effort`.

An attempt that hits a usage limit or an auth error is not counted. kfk marks that account as unavailable for a
while and repeats the attempt on another. With one account, the task is set aside, or waits if `capacity_wait_s`
is set.

## Worktrees

For a task in a git repository, kfk creates a worktree at `<data home>/wt/T<n>` on a new branch `kfk/T<n>` (for a
sub task, `T<n>.<m>`), cut
from the task's `base` (default: the repository's `HEAD`). Agents commit there. Parallel agents never share a
working directory. The orchestrator integrates the task branches the way the stream's spec says (merge, rebase), on
a branch it does not push, and puts it on record (`kfk task branch`): landing (push, PR, merge) is yours until kfk
lands branches itself. `kfk land` lists what is ready ([Landing](tasks-and-checks.md#landing)).

kfk does not work in a worktree that is not whole (its `git worktree add` is still at work, or was killed in the
middle) or not this task's (of another repository, a copy): the task waits for it where that can help, and is then
set `blocked` with what to do: `kfk task new-worktree` gives it another one, `T<n>-2` on a branch `kfk/T<n>-2` that
begins where the task's branch is, and leaves the first as it is.

A task whose `repo` is a plain directory runs in that directory (plain: no `.git` in it or above it; a repository
that git cannot open, or a bare one, is not taken for one). A task with no repo runs in
`<data home>/work/T<n>`.

## Accounts, slots and seats

- An **account** is a Claude account you signed in with `kfk auth`.
- A **slot** is its number in the pool (0, 1, 2, ...). The slot named `login` is the login Claude Code itself has
  saved; it is used while no account in the pool is on.
- A **seat** is a node's place: `cos`, `o1`, ... Each seat sits on one slot at a time.

Each account has **usage windows** (a five-hour window, a weekly window, sometimes per-model windows). kfk learns
their utilisation from what the sessions themselves report as they work, and by asking: before it places a node,
and now and then while nodes run, it makes one small call on the node's model to each account (about 400 input
tokens), whose answer has the windows of that model, its own window among them
([accounts](accounts.md#how-usage-is-learned)).

## diwan

*diwan* (Arabic: the register, and the office that keeps it) is the layer with no LLM. Every 30 seconds it:

- puts tasks whose runner died back in the queue;
- restarts a node whose process or window is gone, resuming its session;
- stops an orchestrator that has owned no open task for 30 minutes;
- moves a node to another account when its account passes 95% of a usage window for its model, keeping its
  session (it asks the account first, and goes by the answer);
- asks the accounts how full they are while nodes run, so that the next node to start is placed on what is true;
- notes when a node is stuck on a dialog only you can answer;
- adds up the tokens each node spent, from its transcript;
- copies new transcript lines into the log archive.

It also decides, at the moment an agent starts, which account that agent uses. See [diwan](diwan.md).

## Messages

Sessions talk through Claude Code's own cross-session messages, and the protocol is deliberately tiny:

| From | To | Message |
| --- | --- | --- |
| cos | orchestrator | `M-7`, or `M-7: <decision>` |
| orchestrator | cos | `M-7 done`, `M-7 failed: <why>` or `M-7 ask: <question>` |

A message wakes the session that gets it, which reads its whole conversation again for it, so its length hardly matters
and the number of messages does. Each role is told to collect what one session has to act on into one message
(`M-7 done; M-9 ask: <question>`), and to send nothing that asks for no action. Orchestrators write to each other only what
changes the other's open work now, or an answer.

Everything else is in the store, where it costs nothing to keep and nothing to re-read.

## Weighted tokens

kfk reports cost in **weighted tokens**: input-token equivalents.

```
weighted = input + 1.25 × cache write + 0.1 × cache read + 5 × output
```

`kfk report` splits them into **agents** (the work) and **nodes** (cos and orchestrators: the coordination), and
gives the coordination share. That one number tells you whether the fleet is delivering or talking.
