# Web interface

A view of the fleet: what needs you, every goal with what is under it, what is running, what is stuck, what was
done, and every transcript. From the pages you can also [pause and resume](#pausing-and-resuming) a ticket, type
into a node's [live terminal](#terminals) and, once you have turned that on, set the
[number settings](#changing-a-number-from-the-page).
It is one process inside the `kfk` binary (Axum, Maud and HTMX); there is nothing else to install and no build
step. The pages are checked in Chrome on every change ([`tests/browser.sh`](development.md#four-layers)); other
browsers are not part of the checks.

The interface is available in English, Japanese and Turkish. Open the language menu in the navigation and
choose **English**, **日本語** or **Türkçe**. Your choice keeps the current page and its filters and sets a
cookie for later visits. A link with `?lang=ja`, `?lang=tr` or `?lang=en` takes priority. Without a choice,
kfk uses the first supported language the browser prefers, then falls back to English. Live updates and terminal controls
use the language of their tab. Ticket titles, prompts, commands and output keep their original text.
The command line stays in English.

```sh
kfk web start       # also started by `kfk up`
kfk web             # is it running, and where
kfk web stop
kfk web run         # in the foreground, for debugging
```

Default address: <http://127.0.0.1:7878>. Change it with:

```sh
kfk config web_addr 127.0.0.1:9000
kfk web stop && kfk web start
```

`kfk down` leaves the web view running, so history stays browsable while the fleet is down. `kfk down --all` stops
it too, before a restart of the machine.

Which kfk serves the pages stands at the foot of the navigation (in a narrower window, at the foot of the page): the
number that `kfk --version` prints. The web view is the kfk it was started as: one that was running before an upgrade
goes on showing its own number (an earlier kfk's, from before this line: nothing) until it is started again
(`kfk web stop && kfk web start`). A page that was open then keeps the line it was loaded with until you load it again.

> The web view has **no login**. It listens on localhost only by default. If you bind it to another address, anyone
> who can reach that address can read every task, prompt and transcript (terminals turn themselves off there). Put
> it behind something that authenticates, or use an SSH tunnel: `ssh -L 7878:127.0.0.1:7878 your-machine`.

## Pages

The navigation sits on the left on wide screens and above the content on smaller ones. It links to Overview,
Goals, Board, Grid, Agents, Nodes, Terminals, Accounts, Analytics, History and Settings. **Pause updates** holds
automatic refreshes while you read. While they are held, the button reads **Resume updates** in amber, and a notice above the page's title says
so, with its own **Resume updates** button. The setting lasts for the tab, not for a new one. Ticket actions still
work.

On a wide screen, **Collapse side bar** at the foot of the navigation makes it as narrow as its icons, and the page
takes the room: useful on the board and with several terminals. The word of an icon shows beside it while the pointer
or the keyboard is on it (Escape hides it). **Expand side bar** brings the words back. The browser keeps the choice,
in a cookie, for every page and for later visits.

The icon of the tab is kfk's mark, the drawing that stands beside the name in the navigation. Both are one file,
[`docs/images/kfk.svg`](images/kfk.svg). A page names it at an address that carries the release
(`/assets/kfk.svg?v=0.1.4`), so a browser that kept the icon asks for it again after an upgrade. A browser that
draws no SVG icon (Safari before version 26) shows none.

When a refresh changes something, the change is tinted for about two seconds and a changed count ticks to its new
value. Only what you need to hear is announced to a screen reader: a question that now waits for you (or no longer
does), and a ticket that is now stuck or done. At most one announcement comes every ten seconds; what happens in
between is announced then. The routine refresh of a node's page, its context and usage meters, is never announced.

### Overview `/`

Refreshes itself every 4 seconds. While agents are at work, a dot beside their count pulses slowly. **Pause
updates** stops it, together with the refreshes.

- **Needs you.** Milestones blocked on a decision that only you can make, and nodes waiting on a dialog. When this is
  empty, nothing is waiting for you. A task that its check set aside is not here, but under Stuck: it is its
  orchestrator's to mend or to ask about.
- **Goals and milestones.** A bar shows each lane's share, in the lane's colour, and under it the count of each
  lane; the counts lead to the board.
- **Last 24 hours.** Tasks passed, weighted tokens, tokens per passed task, and the coordination share: the figures of
  the 24 hours of [Analytics](#analytics-analytics).

### Goals `/goals`

Every goal on one line. Click a goal to open it and see its milestones; a milestone to see its tasks; a task to see
its sub tasks. Each line shows the ticket's kind and label, its title, its lane, how many of the tickets it holds
are done, and who owns it. **Expand all** and **Collapse all** do what they say. What you opened stays open while
the page refreshes (every 5 seconds) and when you come back to it in the same tab.

The tree does not refresh while you have text selected in the page, nor for a few seconds after you pressed a
button. The page holds what is open and no more: what a ticket holds is fetched when you open it, so the tree is
as quick with thousands of tickets as with twenty. With everything expanded it does hold everything; a tree that takes long
to rebuild is then refreshed less often than every 5 seconds. `/goals?open=G-1,M-2` is the tree with those tickets
open, and `/goals?open=*` with all of them; without the page script, each closed ticket has a link that opens it
this way.

Milestones and tasks that are not under a goal are listed below the goals. Dropped tickets are left out; the grid
has them.

### Board `/board`

Every ticket of the levels you choose, as a card in the lane where it stands. The lanes read left to right:

| Lane | Meaning |
| --- | --- |
| Planned | A goal or milestone not yet cut into tasks |
| Queued | Waiting for a free agent, for a dependency, or to be closed |
| In flight | Agents are working on it now |
| Paused | Held by you until you resume it |
| Stuck | Failed or blocked; an orchestrator or cos has to act |
| Needs you | Waiting for a decision only you can make |
| Done | Its check passed |

A milestone whose tasks are all done stays in Queued until it is closed, and so does a goal whose milestones are all
done. Its card and its page then say so: "all the work under it is done; it waits to be closed". No agent is to come
for it: its orchestrator closes a milestone when the milestone's own check passes, and cos closes the goal.

Above the board you choose how deep it goes: **Goals**, **+ Milestones** (the default), **+ Tasks**, **+ Sub
tasks** (`/board?levels=1` to `4`). A task that stands alone, with no milestone above it, is on the board as soon
as milestones are. A lane shows its 30 most recently changed cards and says how many more there are, with a link
to that lane, whole, in the grid. Refreshes every 5 seconds.

### Grid `/grid`

Every ticket, one per row, with every field in a column, like a spreadsheet: ticket, kind, title, lane, status,
paused, owner, what it is under, its goal and milestone, class, model, effort, tries, attempts, weighted tokens (its
own and those of everything under it), how much of what it holds is done, dependencies, when it was created and
last changed, and the first line of its spec, done-when, test cases, criteria and check (the whole text on hover and
in the drawer).

- It shows 200 rows at a time. **Show 200 more** adds the next 200, **Show all** the rest; the line above the table
  says how many there are.
- Click a column heading to sort by it; click again to reverse. Labels sort as numbers do (`T-9` before `T-10`),
  kinds from goal to sub task, states in the order of the board.
- Type in the filter box to keep the tickets that have every word you typed, in any of their columns, as the
  cells write them (`paused o3`, `M-2 failed`, `2026-11-29`); the filter looks through all the tickets, not only
  the rows that are shown.
- The address follows what you see, so it can be kept or passed on: `/grid?q=paused+o3&sort=0&dir=desc&n=400`.
  `q` is the filter, `sort` the column (0 is the first) and `dir=desc` downwards, `n` the number of rows (`all`
  for every one), and `lane=done` (or `planned`, `queued`, `flight`, `paused`, `stuck`, `needs`, `dropped`) one
  lane's tickets and no others.
- The headings and the first column stay in view while you scroll, and the table stays where you scrolled it to
  when you sort or ask for more rows.
- The grid does not refresh by itself, so you can read, select and copy in peace. **Reload** fetches it again.

The server filters, sorts and cuts the rows, so the grid stays quick with thousands of tickets; without the page
script the headings, the filter (press Enter) and **Show more** are ordinary links and a form.

### The detail drawer

Click the label or the title of a ticket anywhere (a line of the goals, a card, a row of the grid, a link in
another ticket) and its detail opens in a drawer on the right, beside the page you are on: kind and label, what it
is under, its lane and status, the buttons to pause or resume it, owner, class, attempts, dependencies, repository,
spec, done-when, test cases, evaluation criteria, check, result, the tickets it holds, every attempt, and the tail
of the last failing check. The drawer keeps itself up to date, except while you have text selected in the page and
for a few seconds after you pressed a button, so that what the button did can be read. Close it with × or Escape.
Hold Command or Control while you click to open the ticket's own page in a new tab instead.

Opening a ticket moves focus into a dialog named after the ticket. Tab and Shift+Tab stay inside it. Escape
returns focus to the link that opened it. The copy button beside a text block copies its contents and reports
the result.

### A ticket `/task/<label>`

The same detail on a page of its own, with the ticket's history: every state change and the decisions noted on it.
Refreshes every 5 seconds.

### Agents `/agents`

Each running attempt: the task, what it is under, model, account, and for how long.

### An attempt `/run/<id>`

One agent run: outcome, model, account, duration, tokens, the exact prompt the agent started from, the check's
output, and the full transcript.

### Nodes `/nodes` and `/node/<seat>`

cos and each orchestrator: state, model, account, how full that account is, how full the node's context is before it
compacts, its queue, a link to its terminal, and what it has spent since it first started.

For one node: its **terminal**, the open work it owns, its tokens by hour over the last day, and every session it
has had.

### Terminals `/terminals`

The terminals of several nodes on one page. The list on the left has every node, with its state and its open
milestones. Tick the nodes you want: the terminal of each opens on the right, in the order of the list. **All that
are up** ticks every node that is up, and **Clear the selection** closes them all.

- **Size:** the terminals share the window. As many stand beside each other as gives the largest text, from 13
  pixels down to 8, and they are laid out anew when you pick another node or change the window. Where even the
  smallest text leaves no room for 80 columns and 24 rows in each, the right side scrolls, and each terminal has the
  largest text in which it is whole in sight. In a small window (under 960 by 544 pixels) the terminals stand below
  each other, under the list. For larger text, pick fewer nodes, give the terminals the whole window, or zoom in with
  the browser.
- **One at a time:** what you type goes to one terminal, the one with the frame around its screen. The mouse wheel
  goes to it as well; over the others it scrolls the page. Ctrl+Shift+Enter leaves a terminal for its controls.
- **Each terminal has its controls:** type in it, give it the whole window and take that back, open it alone in a
  new tab, and close it. Clearing its box in the list closes it too.
- **Full screen**, above the terminals, gives all of them the whole window together. The list becomes a row on top, so
  you can go on picking there. The same button, now **Exit full screen**, brings the page back; Escape goes to the
  node. A terminal's own full screen button gives the window to that one alone, and then back to all of them. The
  others keep their size meanwhile. What full screen is in your browser is said [below](#terminals).
- The tab remembers which nodes you picked, also when you load the page again. A new tab begins with none.
- When a terminal's connection ends (its node was stopped, say, or the web view was started again), it says so and
  stays. It connects again by itself within seconds of the list saying that the node is up. After three tries, or when
  it ended within five seconds of being connected, it leaves that to **Connect**, until the node has been stopped and
  started. While updates are paused, or the tab is in the background, nothing connects again by itself. If you typed
  into a terminal that was not connected, that is lost, and the terminal gives up the keyboard when it connects again
  by itself: click into it to go on.

What holds for [every terminal](#terminals) holds here: a node takes the size of the terminal that is opened on it,
and keeps it.

## Pausing and resuming

The drawer, and a ticket's own page, have a **Pause** button on any ticket that is not finished. Pausing holds the
ticket and everything under it: nothing there starts until you press **Resume**. It is the same as
[`kfk task pause`](tasks-and-checks.md#pausing) and takes effect at once.

If agents are at work under the ticket, the drawer lists them and offers two buttons instead of one:

- **Pause and stop them now** ends those agents immediately. Their attempts are not counted, and their tasks wait,
  paused, with whatever the agents had written still in their worktrees.
- **Pause when they finish** lets each agent finish the attempt it is on. Nothing new starts. Until they are done,
  the drawer lists the agents still at work.

A task that a runner has taken but not yet begun an attempt on is listed too. Under a paused ticket it is not at
work: its line says which paused ticket it waits for.

A press that gets no answer (the web view was stopped, or is just starting again after an upgrade) says so among the
buttons: `The web view is not answering.` The ticket may have changed all the same; the next refresh shows it.

A paused ticket, and what it holds, moves to the Paused lane. A ticket held by a paused ticket above it says which
one. A ticket that was finished while paused keeps a **Resume** button, since it still holds what is under it.

Who may press them: the same rule as for terminals, and a little stricter. The web view must listen on this
machine; the request must name this machine and must come from one of kfk's own pages (the browser has to say so:
a request that does not say where it comes from is refused). `kfk config web_actions off` removes the buttons;
`on` (the default) brings them back. Otherwise the page shows no button and says why.

## Terminals

Every node has a live terminal: on its page (`/node/<seat>`), beside those of other nodes
([`/terminals`](#terminals-terminals)), and alone on a page of its own (`/shell/<seat>`, linked as **Open** wherever
nodes are listed). It is the node's real session, the same one `kfk attach` shows: what you type goes to it, and
what it prints comes back.

- **Full screen** fills the window with the terminal. In Chrome and Edge it also goes to real full screen with
  Escape still reaching the node. In Safari and Firefox it fills the window only, because there Escape would leave
  full screen instead of interrupting Claude.
- **Keyboard:** Choose **Type in terminal** to send keystrokes to the node. Ctrl+Shift+Enter returns to its controls.
- **Scrolling:** the mouse wheel scrolls back through the node's history; in a box that scrolls up and down itself
  (see Size), while you are typing in the terminal. Scroll back down to the bottom, or press `q`, to type again.
- **Selecting text:** hold Option (macOS) or Shift while dragging. Paste works as usual.
- **Several viewers** can have the same node open, in browsers and in `kfk attach`; they see the same screen, at
  the size of whichever viewer was active last. The node keeps that size when its last viewer leaves. A web terminal
  does not change which window `kfk attach` shows, nor its mouse or status-line settings.
- **Size:** a terminal has as many columns and rows as its box has room for, and never fewer than 80 by 24. A
  smaller viewer would make the node itself that small: Claude Code would have no room, and diwan, which reads a
  node's screen for what it waits for, could miss it. In a window too small for 80 by 24 the box scrolls instead:
  sideways with the trackpad, or with the mouse wheel while you hold Shift; up and down with either while you are not
  typing in the terminal; and with the arrow keys once Tab has reached the box.
- **One terminal, one node.** A terminal shows the node it was opened for, and no other. When diwan starts the
  node again where it is (a new session, a move to another account), the terminal stays and shows what runs there
  now. When the node is stopped, its terminal disconnects; **Connect** opens it again once the node is up. A
  terminal that cannot show its node, because the node was stopped in the moment the terminal opened, ends at once.
  So does one whose node's place in the fleet's tmux session is taken by another window (tmux's window menu can swap
  two); **Connect** opens it on its node again. Only the tmux keys that change the session (the prefix, then `(` or
  `)`) take a terminal away from its node, as in any tmux client: reload the page to come back.
- Closing the page or losing the connection leaves the node running. **Connect** opens the terminal again. On the
  page of [several terminals](#terminals-terminals) it opens again by itself.

Who may type:

- Terminals work only when the web view listens on this machine (`web_addr` on `127.0.0.1`, `localhost` or `::1`).
  On any other address the node page shows the last lines of the screen instead, refreshed every 3 seconds.
- The server refuses a terminal to a page from any other site, and to a request that names another host, so a web
  page you happen to have open cannot type into a node.
- `kfk config web_shell off` turns terminals off; `on` (the default) brings them back. It applies at once.
- To use a terminal from another computer, tunnel to the loopback address:
  `ssh -L 7878:127.0.0.1:7878 your-machine`, then open <http://127.0.0.1:7878>.

There is no password. Any program running as any user on the machine can reach a loopback address; on a machine you
share with people you do not trust, turn terminals off. See [Security](security.md#the-web-view).

### A session `/session/<id>`

The full transcript of one node session.

### Accounts `/accounts`

The pool: each account with its kind, its usage windows as bars, when they reset, and who is on it. With no account on,
the page says that new work uses the saved login. An account on an API key has no windows: its row says what is used of
its amount, what is set aside for agents at work, for which models it is left alone just now, or why kfk turned it off.
A key is turned on and off in a terminal only.

### Analytics `/analytics`

How the work goes over time: 24 hours by the hour, 7 or 30 days by the day, 90 days by the week
(`/analytics?days=30`; 7 without one). The last column is still filling, and is drawn on a tint. The page refreshes
itself once a minute. At its top stands how things are now: the nodes that are up, the agents at work of the most that
may be, what is stuck or waits for you, counted as on the [board](#board-board) (a goal stands in the lane of what is
beneath it), and the accounts at a limit. Each is a link to its page.

Under that are five figures, each with its value for the same stretch of time one period earlier ("Before"), and then
the charts:

- **Tasks passed**, at the first try or after more.
- **Weighted tokens by role**: agents, orchestrators and cos.
- **Agent runs by outcome**: passed; failed; turned away by the account, at its usage limit or because its sign-in or
  key was refused (*Limit*); and set aside or cut short, which counts neither way.
- **Agents at work at once**: at most and on average, with `max_agents` as it is now.
- **Weighted tokens per passed task**, with what cos and the orchestrators used. Not in the view of 24 hours: what an
  hour used and what passed in that hour have little to do with each other.
- **Weekly limits used** and **5-hour limits used**: how much of its usage limit the fullest account had used, at the
  most, and all accounts on average. They begin with the release that brought them (v0.0.75). The second is there once
  an account has named a 5-hour limit: one that has none names none.
- **Weighted tokens by model**, as a table.

Point at a column, or touch it, and its values stand beside it; Escape takes them away. **Values** under a chart opens
the same numbers as a table, which needs neither a pointer nor JavaScript.

What is counted, and how:

- *A period begins with a whole column*: 7 days are today and the six days before it, 90 days this week (from Monday)
  and the twelve before it. Days begin at midnight on the clock of the machine that kfk runs on.
- *An agent run counts when it ends*, its check included, with all its tokens, because only then is it known how it
  went. A node's tokens count in the hour they were used; those are whole hours of UTC, so in a zone that is a
  part of an hour off, the first minutes of a day count for the day before.
- *A task counts once, when an agent run of it passes its check for the first time.* One that is closed by hand
  (`kfk task done`) is not counted, as no run of it passed. Nor is a review that passed. kfk knows a review by the
  ticket it names (`--reviews`, since v0.0.24); one that names none counts as a task.
- *The first try* of a task is the first run of it that its check judged, also when that run was stopped at its own
  time limit. One that its account turned away, that was stopped or lost, or that its check set aside (exit 69 or 75)
  does not use it up.
- *Weighted tokens* are those of the rest of kfk: input is the unit, cache writes count 1.25, cache reads 0.1 and
  output 5.
- *The accounts' limits* are what the accounts said themselves whenever kfk heard of them: from the status line of a
  node, from an agent once it has ended (the last it was told), from an account that was asked. kfk asks none of them
  more often for this. While no node is up it asks none by itself, so hours in which only agents ran can be missing or
  too low. It keeps the highest and the last reading of each whole hour of UTC; in a zone that is a
  part of an hour off, the hour around midnight counts for the new day here.
- *An account counts from its first reading of a limit on*; one that has said nothing of that limit is left out. In an
  hour without a reading the last one holds until the limit begins anew; from then on an account that is on counts as
  unused until it says otherwise, and one that is off or was removed counts no longer. Whether an account is on goes by
  how it stands now, for the past too: turning one on or off changes the average of hours in which nothing was read of
  it. The two charts show the limits that bind every model; those of one model family are kept too (table `limits`, see
  [Architecture](architecture.md#the-store)) and are not drawn.
- A period that reaches back before the first thing on record begins with that. "Before" is there only where the record
  covers the whole stretch one period earlier too: for 7 days, once it is about two weeks old.

Overview, History, `kfk report` and `kfk status` count in the same way, over the same time: a figure that stands in two
of them is the same in both, but for what ended in between. Their tables of agent runs by class and model count every
run that ended, reviews and repeats among them, so what passed there can be more than the tasks that did.

What the page cannot show, because it is not on record: how full the accounts' limits were before v0.0.75, which
`max_agents` applied earlier (only a change made on the Settings page is an event under [History](#history-history)),
and what an agent on a subscription had used when kfk or the machine went down under it.

Two upgrades can look like a change in the work here. Since v0.0.12 kfk counts all the tokens of an agent, and each message
of a node once: before it, agents show fewer tokens than they used and nodes can show more. Before v0.0.24 no review
named its ticket, so each that passed counts as a task.

### History `/history`

Numbers for the last 1, 7, 30, 90 or 365 days (`/history?days=7`), counted as on [Analytics](#analytics-analytics)
(365 days are 53 weeks, this one among them): node spend, agent runs by class and model with
pass rates, the milestones touched, and the event log (starts, stops, rotations, swaps, notes, results, and the
number settings that were changed on the Settings page).

The event log covers everything ever recorded, newest first, 50 events to a page (`/history?days=7&page=2`). The
period applies to the numbers above it, not to the event log.

### Settings `/settings`

The sizes, limits, waits and intervals kfk goes by, 27 of them: every setting that is a number but `pg_port`, which
names a socket. They stand under the headings and in the order of the [configuration guide](configuration.md#keys)
(fleet shape; attempts and time; context size; accounts and limits; worktrees; diwan; and, under the guide's heading
for the flags passed to Claude Code, the room for the two lists of skills). Each row gives the key, the value with
what it counts, whether the settings file names it or it is at its default, what the setting does, and when a change
of it applies: some at once, some only when a node next starts, and those that reach a task that is waiting or a node
that is up say so. A key that the file names is marked as set also where its value is the default: a later kfk with
another default does not move it. The defaults are those of the kfk that serves the page, so start the web view again
after an upgrade (`kfk web stop`, `kfk web start`).

A value is shown as it is written. Where kfk goes by another number, the row says which: the whole part of a
number that is not whole; 1 where less is written for an agent's time limit, for a check's time limit, for the
pause between two runs of a check or for diwan's wait between two rounds; and 0 where less is written for the
time a check may go on saying "not yet". The code that reads such a setting and the page ask the same function
for it. Where a size at which a session compacts, or the room for a list of skills, is not whole, the row says
instead that Claude Code is given the number as it is written; a room below 1 is not handed over, and its row
says the whole part that kfk goes by: 0 for a room of 0.5.

Under `node_fresh` the page works out what the numbers come to, which can be sooner than the setting says
([Configuration](configuration.md#context-size)): by the settings alone for cos and for an orchestrator that start
from now on, and, for each node that is up and goes by other numbers, where its session is in fact replaced,
since a node keeps the size it was started with and no model compacts later than where it ends. A node that is
not up has no line: where its model takes fewer tokens than the size set, the page says so once the node is up.

As kfk is installed the page shows, and changes nothing. A setting is changed with `kfk config <key> <value>` or in
the file, whose path the page gives ([Configuration](configuration.md)). The extra flags that nodes and agents are
started with (`node_flags`, `agent_flags`), tools, models, paths, addresses, ports and the settings that are on or
off are not on the page; `kfk config` lists every setting. The page does not refresh by itself: load it again after
a change that was made elsewhere.

#### Changing a number from the page

`kfk config web_settings on` gives each row a field with its buttons; `off`, the default, takes them away again,
and the page then names the command that brings them. It is a switch of its own, apart from `web_actions`, and it
is not on the page: no page turns it on.

- **Set** writes the number in the field to the settings file at once, and so does Enter in the field. The number
  is whole and in plain digits (no sign, no point, no separators), within the limits that stand under the field
  and in the table below. A number that is in force already is not written. So a default typed into the field of
  a setting that the file does not name stays out of the file, and a later kfk with another default still moves
  that setting. Where the file names the setting at another number, the default is written like any number and
  the file then holds the setting there: **Default (N)** is what takes it out of the file. To hold a setting that
  the file does not name at its default, use `kfk config <key> <value>`.
- **Default (N)** stands where the file names the setting, and takes it out of the file: the setting is then at the
  default of the kfk that runs.
- The answer is the whole list again, so that no other row goes on showing what no longer holds (what `node_fresh`
  comes to, say, after `cos_compact` was set), with one line in the row of the setting: what it is now and what it
  was, that nothing was changed, or why the number was not taken. A number that was typed into another row and not
  set is gone: every field is drawn again, with the number in force where a page may set it and empty where not.
- One press at a time. While the answer to a press is on its way its button is dimmed and no other press on the
  page is sent, and the second click of a double click presses nothing: the first has made the change.
- When the change applies is what the row says, as for a change made with `kfk config`.
- Each change is on record as an event of the kind `config` ("max_agents 12, set in the web view (it was 8)"),
  which [History](#history-history) lists, and `kfk diwan status` among its last ten events. `kfk config` and a
  change in the file leave no event.

Who may press: the rule of the [pause and resume buttons](#pausing-and-resuming), under this switch. The web view
must listen on this machine, and the request must name this machine and come from the page's own script, so the
fields need JavaScript. Otherwise the page has no fields and says why, or the press is refused and says why
([Security](security.md#the-web-view)). The switch is asked again as the change is made: once
`kfk config web_settings off` has answered, a press that was still on its way is refused. A press that gets no
answer, because the web view was stopped, says so in its row; load the page again, once the web view runs, to see
what holds.

The limits bind the page alone. `kfk config` and the file take any number, and a number in the file that a page
could not set (one that is not whole, a 0 that turns a rule off, a size from an earlier kfk) is shown as it is,
over an empty field. Each lower end is on the side where a number does harm by itself. An agent's time limit under
20 minutes, its default, stops agents in the middle of tasks of the size that orchestrators are told to cut, and a
check's limit under 15 minutes, its default, fails checks that take that long. A share of an account under 80%
blocks tasks or moves nodes while a fifth of the account is unused. A `node_fresh` under 250000 replaces a session
soon after it has picked its work up, and the two sizes at which a node compacts start at 360000, where a
`node_fresh` of 250000 still holds beneath them. A 0 that turns a rule off is taken where that does no harm by
itself: for the room of the two lists of skills, where the list is then as Claude Code makes it. The 0 of
`probe_every_s` is not taken: it stops the asking of the other accounts by the clock (the account a node runs on is
still asked), and with it the placing again of a node at its limit that found no place, so it is typed with
`kfk config probe_every_s 0`.

| Setting | A page sets |
| --- | --- |
| `max_orchestrators` | 1 to 32 |
| `max_agents` | 1 to 64 |
| `max_attempts` | 2 to 10 |
| `timeout_s` | 1200 to 7200 seconds |
| `check_timeout_s` | 900 to 7200 seconds |
| `check_retry_s` | 10 to 3600 seconds |
| `check_wait_s` | 600 to 604800 seconds |
| `node_fresh` | 250000 to 1000000 tokens |
| `node_age_h` | 6 to 720 hours |
| `node_compactions` | 2 to 20 |
| `cos_compact` | 360000 to 1000000 tokens |
| `orch_compact` | 360000 to 1000000 tokens |
| `agent_compact` | 200000 to 1000000 tokens |
| `agent_max_util` | 80 to 100% |
| `node_max_util` | 80 to 100% |
| `probe_fresh_s` | 60 to 3600 seconds |
| `probe_every_s` | 600 to 86400 seconds |
| `capacity_wait_s` | 0 to 604800 seconds |
| `key_run_usd` | 1 to 1000 US dollars |
| `worktree_wait_s` | 60 to 86400 seconds |
| `diwan_every` | 5 to 120 seconds |
| `orch_idle_s` | 900 to 86400 seconds |
| `notice_after_s` | 60 to 3600 seconds |
| `tidy_after_days` | 3 to 365 days |
| `down_wait_s` | 30 to 3600 seconds |
| `orch_skills_list` | 100 to 100000 characters, or 0 |
| `agent_skills_list` | 100 to 100000 characters, or 0 |

## Transcripts

Transcripts are shown as a conversation: prompts, Claude's text, tool calls, results. Long or noisy entries
(thinking, tool results, system lines) are folded; click to open. They are paged, 150 lines per page, newest page
first. "Show bookkeeping lines too" adds the lines Claude Code writes for its own use. Times are in this machine's
time zone, like every other time in the web view.

A transcript is read from disk while its file exists and from the [log archive](logs.md) after that, so history
outlives Claude Code's own clean-up.

## Accessibility

- Every page can be read without JavaScript, and every ticket link then leads to the ticket's own page. Scripting
  adds the periodic refresh, the drawer, sorting and filtering in the grid, the memory of what is open in the
  goals, and the buttons.
- The layout targets WCAG 2.2 AA in all three languages. Each page has one main heading, a skip link and
  keyboard focus indicators. Tables have captions and scoped headers. On small screens, wide data tables
  scroll inside the page.
- Each state has a word and an icon. Meters expose their values, and node spend has an hourly breakdown that
  can be opened by keyboard. Each chart of the Analytics page has its values in a table under it, and the parts of a
  chart differ for color-blind readers too.
- Light and dark colors follow the system. Live updates are announced politely, and only what you need to hear
  (see [Pages](#pages)). With reduced motion, nothing moves: no transitions, no pulse, no ticking counts. A change
  is still tinted for about two seconds, without fading in or out. The only thing that moves by itself, the pulse
  beside the agents at work, stops when you press **Pause updates**.
- The browser checks exercise names, headings, landmarks, table structure, the language menu, keyboard focus (also
  that nothing covers it), dialog behavior, text contrast, narrow layouts, what moves with and without reduced
  motion, and what a live update announces, in English, Japanese and Turkish. Automated checks cover only part of
  WCAG. A screen-reader usability review is still needed.

## Machine-readable

There is no JSON API in the web process. For scripts, use the CLI:

```sh
kfk status --json
kfk task ls --json
kfk task show 7 --json
```

A liveness probe: `GET /healthz` returns `ok`.
