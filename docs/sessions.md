# Sessions

cos and the orchestrators are Claude Code sessions that stay up for as long as there is work. A session is a
**cache** of that work, not its record. The record is the store: tickets, their notes, attempts, events. So kfk does
not keep one conversation alive for weeks. It replaces a node's session with a new one before the session grows
old, and the new one picks the work up from the store.

Agents need none of this: each attempt is a Claude Code call of its own that ends with the attempt.

Each of the three roles has its own rule, because each lives differently:

| Role | How long it lives | Its rule |
| --- | --- | --- |
| cos | for as long as the fleet is up | Holds pointers to the work, not the work. A new session once a day, or sooner when the one it has has grown. |
| An orchestrator | for as long as its milestones are open | The same rule. What it knows of a milestone is on the tickets. |
| An agent | one attempt of one task | None: it is given room enough that a task of the right size never fills it. |

## Why

A conversation that is only ever continued grows until Claude Code compacts it: it writes a summary and goes on
from that. The summary keeps what the earlier ones kept, so each is longer than the one before. In a fleet that had
run for a month on one session per node, the context cos had left after a compaction had grown from 64k to 146k
tokens, with compaction starting near 167k. It compacted every seven calls, for six minutes at a time.

A new session costs one start (the role prompt and one page of state) and holds nothing that is over. Nothing a new
session starts from grows with the age of the fleet: the role prompt is fixed, and the page and the hand-off have a
bound.

## How large a session may grow

Two sizes matter, and kfk sets both:

- **Where a session compacts.** kfk tells each Claude Code it starts (`cos_compact` and `orch_compact`: 650000
  tokens; `agent_compact`: 500000). Claude Code compacts no later than where the model ends, whatever it is asked
  for: a node on a model that takes one million tokens compacts at 650000, one that takes 200000 at 200000. kfk
  reads what the model takes from the node's status line. A setting that is changed reaches a node at its next
  start: a node that runs goes on compacting where it was started to, and says so with its status line too, so
  kfk replaces its session by that and not by the setting.
- **Where a node's session is replaced** (`node_fresh`, 450000 tokens). Never so close to the first size that the
  node has no room to hand over: at most that size less three tenths of it, and less 80000 at least. A session
  that compacts at 650000 is so replaced at 455000 at the latest, one that compacts at 500000 at 350000, and one
  that compacts at 200000 at 120000, whatever the setting says. So the two go together: to have sessions replaced
  later, raise where they compact as well.

These were 120000 and 200000 until v0.0.19, and 350000 and 500000 until v0.0.33, for models that take a million.
Measured in a fleet of eight nodes on the first numbers: a new session reads 40000 to 125000 tokens to pick its
work up (the tickets, its notes, files), so three of the eight were compacted within six minutes of starting. And
of the agents, 36% of all attempts were compacted at least once at 150000, which took 12% of all the time agents
worked.

`kfk report` says how it goes in your fleet ([below](#what-the-numbers-say)).

## When a session is replaced

| What kfk sees | What happens |
| --- | --- |
| A tool call ends in a turn, and the node's context has reached `node_fresh` (450000 tokens, or less for a model that takes less) | The node is told, once, to finish the step it is in, write its hand-off and end the turn. |
| A turn ends, and the context has reached `node_fresh` | The node is asked for its hand-off; when its turn ends again, diwan starts it with a new session. |
| A turn ends, and the session has run for `node_age_h` (24) hours | The same, however small the session is. |
| The session was compacted in the middle of a turn: its context was full | The summary is asked to be short, the node is told that the session ends with its turn, and it is asked for its hand-off as the turn ends. |
| The session was compacted `node_compactions` (3) times in one turn, which has not ended | diwan starts the node with a new session in the middle of the turn, without a hand-off. Compactions of earlier turns do not count for this. |
| The session was compacted between two turns | Nothing: the session goes on from the summary, which is asked to be short ([Compaction](#compaction)). |
| `kfk fresh <seat>` | The node is asked for its hand-off as its turn ends; `--now` does not wait, and asks for none. |
| A node is started (`kfk up`, or diwan after its Claude Code has exited) and the session it had has grown, or had handed over | It starts with a new session, not with the one it had. |
| A node is started, and the session it had does not fit what its model takes on the account it starts on | The same ([Where a session fits](#where-a-session-fits)). |
| A node exits for the third time within the hour | The third start is with a new session. |
| `kfk up --fresh` | cos starts with a new session, however small the one it had. |

A session that is small is taken up again when its node starts (`claude --resume`), as before; so is one that has
only aged, however long the fleet was down: it is asked for its hand-off as its next turn ends, which a session
that is given up at the start is not.

A session is not replaced for its size before it has done some work with it: grown by 20000 tokens since its
first step on the work (`kfk task add`, `kfk task note`, `kfk exec`, ...). What it read to pick the work up is not
what it has grown by: replaced as soon as it had read that, it would leave the same reading to the next one, and
the node would get nowhere. One that takes no such step is replaced once it has grown by 130000 tokens since kfk
first saw it. On a model that takes 200000 such a session is compacted before that, and is replaced for the
compaction, with its hand-off.

### Where a session fits

A session of 300000 tokens cannot be taken up by a model that takes 200000. That happens where a seat is given
another model, and where one account gives a model less than another does. So kfk keeps what each model takes on
each account, under the name the model is started with (two models of one family can take different sizes). The
account says it when kfk asks it about the model, which it does before it starts a node
([Accounts](accounts.md#for-a-node)), and so does the status line of a node that runs there. As a node starts,
when the account it starts on is decided, kfk looks once more: a session that would leave the node no room there
(three tenths of what the model takes, 80000 at least) is not taken up, and the node starts a new one.

Where neither has said it (the account gave no answer, its Claude Code does not report it, or kfk was upgraded
while the fleet was down and has asked nobody yet), kfk goes by what the session's own node last said, if the
session ran this model on this account: it fitted there. (A new sign-in for the slot is another account: what
was said before it counts no longer.) Where that is not on record either, kfk assumes the least a model takes,
200000: a session above 120000 is then not taken up.

```
renew o3: new session (its context of 300k leaves no room in the 200k that opus takes on its account)
renew o4: new session (its context had reached 300k, and what opus takes on its account is not known yet)
```

A node that moves to another account at a usage limit keeps its session where that leaves it room in what its
model takes there; where it does not, the node starts there with a new one, as above. A session that is kept and
has grown is replaced at the end of the node's next turn, with a hand-off, like any other.

## How it goes

1. **kfk learns of it from Claude Code**, through hooks in the node's settings file
   (`<data home>/nodes/<seat>.settings.json`): a turn that begins, a tool call that ended, the end of a turn, a
   compaction. Each runs `kfk _hook <event>`, which reads and writes the store and calls no model. The size of the
   context is read from the end of the node's transcript (what its last answer was given with), or is the one its
   status line last gave.
2. **The node is asked for its hand-off.** At the end of the turn Claude Code is told not to stop yet, with kfk's
   request as the reason: put lasting facts on their tickets (`kfk task note`), then write the hand-off
   (`kfk handoff`), then stop. A node in the middle of a long turn is told the same after a tool call, so that it
   hands over while it has room. A node is asked once in a turn; if it stops without a hand-off, the session is
   replaced all the same. A node whose turn was cut short after it was asked (you interrupted it, or its node was
   started again on another account) is asked again as its next turn ends.
3. **diwan starts the new session** in its next round: the node's window is started again without `--resume`. It
   waits while someone is typing in that window, with `kfk attach` or in the web view (a key within the last three
   minutes), so that a line you are writing to cos is not lost. A turn that begins before diwan gets there is not
   cut: the session is replaced when that turn ends, and what the node was told and what it answered are kept for
   the new one. It waits as well while the new session could not start (the token store cannot be read, or no account
   that is on holds a token): the node goes on with the one it has. When a turn begins more than ten minutes after the
   hand-off was written, the node is asked for a new one as that turn ends.
4. **The new session picks the work up.** Its first prompt says that it takes over from a session that was
   replaced, and why, and tells it to run `kfk brief`.

`kfk diwan` lists each replacement among its events (`renew o3: new session (its context had reached 123k)`).

## The hand-off

```sh
kfk handoff "M-12: T-40 runs, merge kfk/T40 when it passes. cos asked for the importer before the report."
kfk handoff -            # the text from standard input
kfk handoff              # a node: what its seat's hand-off says now
kfk handoff -s o2        # what the hand-off of o2 says
```

The hand-off says what no ticket holds: what the node is in the middle of and its next step, what it waits for and
from whom, what it was last told. It is at most 6000 characters, and a longer one is refused: what a ticket or a
note holds does not belong in it. It takes the place of the one before.

A node that writes its hand-off in a session that is due for a new one ends that session with the turn. In a
session that is small the text is kept and the session goes on. Written for another seat (`-s`), it is what that
seat's next new session is given, and ends nothing.

A session can be replaced without having written one: in the middle of a turn after three compactions, with
`kfk fresh --now`, or after its node exited three times. The hand-off on record is then from a session before it,
and `kfk brief` says so above the text: what it asks for may be done by now, and where it and the tickets differ,
the tickets are right.

## The pick-up page

```sh
kfk brief          # a node: its own
kfk brief cos
kfk brief o2
```

One page of plain text, at most 24000 characters, made from the store each time it is asked for:

- what the session before left (the hand-off, or an older one, said to be older), and what the node was told and
  said after it;
- **for cos:** every open goal with its open milestones and their orchestrators, the milestones that closed since
  the session before, the blocked tickets that wait for the owner, and the orchestrators with what they own;
- **for an orchestrator:** its open milestones, each with what is running, blocked and failed beneath it and the
  last note on it, the tickets that their own check set aside with 69 and that nobody has changed or noted for two
  days ([Reviews](tasks-and-checks.md#reviews)), and its other open tickets;
- a line that says what to do next.

Anyone can read it at any time; it changes nothing.

## What ends with a session, and what does not

- **Work goes on.** Agents, their checks and the loops of `kfk exec` are processes of their own. A new session of
  an orchestrator runs `kfk exec <milestone>` again: it joins the loop that is running and ends with its summary.
  There is one loop for a ticket, however many times `kfk exec` is called on it.
- **Background commands and scheduled wake-ups of the session end with it.** When a session has some, kfk's request
  says how many, so that the hand-off names what the next session has to start again.
- **The seat keeps its account**, its pin, and its place in `kfk status`. Spend is accounted per session, as before.

## Compaction

A node's session is compacted in two ways, and kfk treats them differently. It tells them apart by whether a turn
of the node is open, as the node's hooks say, and by how large the context was before (below).

**In the middle of a turn: the context is full.** That is the brake for a turn that grows past everything in one
go (`cos_compact` and `orch_compact`, 650000); a session is replaced long before it. When it does happen, kfk asks
for a short summary (800 words: what the turn in progress needs, nothing that a ticket holds), counts it, and
replaces the session at the end of the turn. A turn that is compacted three times before it ends
(`node_compactions`) does not get that far: its session is replaced in the middle of it.

**Between two turns: the conversation was left alone.** Claude Code compacts a conversation of 200000 tokens or
more that has waited for about an hour, a little before what the model provider keeps of it for a fast and cheap
next call runs out. It reads the conversation once more while that is cheap, and the node's next turn starts from
a summary and not from all of it. kfk lets it: the session goes on. It asks for the summary to be short (800
words, the same rule: what the node is in the middle of and waits for, nothing that a ticket holds), and tells the
node where the rest is (`kfk status`, `kfk task ls`, `kfk task show`). `/compact` typed into a node's window
between two turns is the same. Such a session does not live for ever on summaries of summaries: it is replaced
after `node_age_h` hours.

kfk tells the two apart by the node's hooks and by the size of the context before the compaction. A turn that is
open does not say by itself that the context was full: a turn that you interrupted with Esc has no end that
Claude Code tells kfk of, so the node counts as in a turn while it only waits. A context that was full had grown
into the room that is kept below where the session compacts (455000 of 650000). A compaction below that is one of
a conversation that was left alone, whatever the hooks said last.

Each compaction is an event (`kfk diwan` lists `compact o3: between turns, at 231k`), and `kfk report` counts both
kinds for every node.

With `node_fresh` at `0` kfk does none of this, and a node compacts as Claude Code has it.

## What the numbers say

`kfk report` has a table of the nodes' sessions in the period, and one line for the agents:

```
node  sessions  compacted in a turn  between turns  starts with  reads before its first step
cos   2         0                    3              52k          31k
o1    3         0                    1              49k          64k
agent runs that were compacted: 4 of 310 (5 compactions)
```

- **sessions**: how many the node had. One a day, and one more each time a session reached `node_fresh`.
- **compacted in a turn**: should be 0. If it is not, sessions fill up before they are replaced: lower
  `node_fresh`, or look at what one turn of that node reads (`kfk logs`).
- **between turns**: how often a conversation was compacted while it waited. Each one is a session that went on
  from a short summary where it would otherwise have been sent whole again.
- **starts with**: what a new session holds before it has done anything (the role, the tools, the first page).
- **reads before its first step**: how much a new session reads before the first command with which it changes or
  starts work (`kfk task add`, `kfk task note`, `kfk exec`, ...). This is what a replacement costs; `node_fresh`
  has to leave room for it many times over.
- **agent runs that were compacted**: an attempt that fills its context is a task that is too large for one agent.
  Split such tasks; raising `agent_compact` only hides them.

All of these are counted from v0.0.20 on. A session that was running when kfk was upgraded shows no start size.

## `kfk down` and `kfk up`

`kfk down` stops every node between two turns: one that is in the middle of a turn is told to end it, and waited
for ([Taking the fleet down](shutdown.md)). Nothing of the work is in the sessions alone, so nothing is lost.
`kfk up` starts cos again and, with it, every orchestrator that `kfk down` stopped while it owned open work. Each
takes its session up again if that is small, and starts with a new one if it has grown. kfk says which do. A fleet
is not brought back onto conversations that have grown old.

## By hand

```sh
kfk fresh cos        # cos hands over as its turn ends, then starts with a new session
kfk fresh o2 --now   # o2 starts with a new session at once, without a hand-off
kfk seat ls          # the context size of every node
```

## Settings

| Key | Default | Meaning |
| --- | --- | --- |
| `node_fresh` | `450000` | A node's session is replaced once its context has reached this many tokens, or it was compacted in the middle of a turn. kfk takes less where the session compacts sooner ([How large a session may grow](#how-large-a-session-may-grow)). `0`: no session is replaced for what it has grown to (only `kfk fresh`, and its age, replace one). |
| `node_age_h` | `24` | A node's session is replaced once it has run for this many hours, as a turn ends. `0`: a session is kept for any time. |
| `node_compactions` | `3` | A session compacted this many times in one turn is replaced in the middle of that turn, without a hand-off. `0`: never for that. Not with `node_fresh` at `0`. |
| `cos_compact`, `orch_compact` | `650000` | Where the session of cos, and of an orchestrator, compacts. A node gets it as it starts: after a change, `kfk fresh <seat>`. |
| `agent_compact` | `500000` | Where the session of an agent compacts. |
