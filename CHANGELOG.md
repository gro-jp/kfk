# Changelog

Versions are `v<0-99>.<0-99>.<0-99>`, counting up by one with every release. Newest first. The release job writes
this file, from what the pull requests say under [`changes/`](changes/README.md).

## v0.0.14 (2026-12-05)

- **`kfk label <slot> <email>` gives an account another label.** For a label that was mistyped at the sign-in:
  no new sign-in is needed. Only the label changes, in the pool and on the Keychain entry (its comment); the token
  is not written again, and the usage windows, the day of the sign-in and the nodes on the account stay as they
  are (a node that is running shows the new label from its next start). To put another account into a slot, sign
  in as before: `kfk auth <slot>`.

## v0.0.13 (2026-12-05)

- **A slot that is signed in again keeps its label.** `kfk auth <slot>` on a slot that holds an account offers the
  label it has (`account label (its email) [you@example.com]:`): Enter keeps it, anything typed replaces it, and
  `--label` still answers in advance. A new account is asked for its email as before: a token from
  `claude setup-token` cannot say whose it is, and kfk leaves the sign-in to Claude Code
  ([why](docs/faq.md#why-does-kfk-auth-ask-for-the-accounts-email)).
- **`kfk auth` finds the slot itself.** With no slot named, the account goes into the next free slot: the lowest
  number that holds no account (a slot that `kfk rm` emptied is filled again before the pool grows).
  `kfk auth <slot>` still writes the slot it is given, whatever it holds: that is how an account is signed in again,
  or replaced. A slot that holds a token without an account (another data home's, or what a deleted one left in the
  Keychain) is passed over and named, never written over; and when another `kfk auth` fills the chosen slot during
  the sign-in, the account goes into the next free one, so two that are added at once never share a slot.
- When storing fails after a browser sign-in, `kfk auth` now says where the kept transcript is and how to retry
  from it, as it did for the failures before that point.

## v0.0.12 (2026-12-04)

- **A check can say "not yet"** (exit 75): the agent's work is done, and what the check waits for outside (a build or
  a service elsewhere) has not settled. kfk runs the check again every `check_retry_s` (120 s) without an agent and
  without holding an agent's place, for up to `check_wait_s` (3600 s); then the task is set `blocked`, uncounted,
  with no dearer model. Exit 69 ("what it needs is not there", a tool, a licence, a login, or what is the owner's to
  decide) sets the task aside for the owner at once. Before, an agent waited for CI inside its attempt until it was
  killed, and the next attempt ran on a dearer model.
- **Agents run without Claude Code's background work** (`agent_background`, default `off`): a session that background
  work woke again after it had answered stayed on until its time limit.
- **kfk counts all of an agent's tokens**: it read only the last turn of a session that was woken again, about half of
  the agents' tokens in a week of a real fleet. The orchestrators' meter no longer counts twice a message whose lines
  come between another's. `kfk report` counts attempts set aside apart from failures, and their wait apart from the
  agent's time.
- The role pages: an agent runs the check, fixes what it shows, stops at 0, 75 or 69, and never waits for CI. An
  orchestrator keeps task checks local and integrates the tasks' branches as the milestone's spec says, without
  pushing or opening a PR: landing (push, PR, merge) is the owner's until kfk lands branches itself. A change whose
  files and interfaces are named is `impl`. `kfk task add` and `kfk task set` say on stderr what looks wrong with a
  task's check.

## v0.0.11 (2026-12-02)

- **`kfk task new-worktree <id>`** gives a task another worktree, with a branch of its own (`kfk/T7-2`), when the one it
  has cannot be worked in or made. The branch begins at the task's earlier work and is made at once there (commit in the
  old worktree first what you want kept: what is committed there afterwards is not in it); where there is none, the next
  attempt makes it at the task's base. Open tasks based on the old branch are based on the new one, unless they have
  begun on work of their own. Nothing is moved or removed. Tasks no longer carry git commands that
  remove or prune worktrees (those of v0.0.10 could cost you another task's worktree).
- A passed task's result names the branch its work is on, also where that is not `kfk/T<n>`: integrate that one.
- A worktree that is a copy of another one, or of another repository than the task names now (its `repo` was
  changed), is not worked in; nor is a plain directory in place of a repository that has gone, when the task has a
  worktree already whose repository has gone. An empty administrative file counts as a missing one. A `git worktree
  lock` of yours does not keep its task from running.
- A task is not set `blocked` over its worktree while an earlier attempt is at work in it, at once when the worktree
  turns up unfinished just before an attempt, or because the machine slept.
- Several worktrees can be made at once in one repository, also from a branch of a remote's (`--base origin/main`): a
  `git worktree add` that fails is tried again for some seconds, and a task's branch has no upstream any more. A git
  whose runner dies finishes the worktree it is making.
- An attempt that never had a process (no place for it to work) does not count against the task's attempts. A task
  that has no attempt left is not set failed while it is paused, but when it is resumed: you can give it more meanwhile.
- `git worktree add` says why it failed; a `post-checkout` hook that fails once everything is in place is not a
  failure.
- What kfk said had kept a task from running, v0.0.10's advice included, is taken off it when it runs, whatever the words
  ("no account has headroom ..." too), and not what a person or an orchestrator wrote there since.
- A directory below `GIT_CEILING_DIRECTORIES`, or below one that only looks like part of a bare repository, is a plain
  directory again; a repository whose `.git` is a link to a volume that is away is not taken for one. A kfk that was
  started from inside a git hook does not hand that repository on to its agents and checks (`GIT_DIR` and the like).

## v0.0.10 (2026-12-01)

- **A worktree that git has not finished making is not worked in.** A task that was stopped while its worktree
  was being made and then resumed, or whose runner died over it, used to get an agent in the half-made
  directory, and could end `done` on a fraction of the repository's files. Its runner now waits until git has
  finished (the task says what it waits for), and after `worktree_wait_s` (ten minutes; new setting) sets the
  task `blocked` and says what to do. The same for what a `git worktree add` leaves that was asked to stop and
  did not get to the end of taking its work apart, for a worktree whose repository was moved (the message names
  `git worktree repair`), and for a directory in a worktree's place that git did not make. What a task said had
  kept it from running is taken off it when it runs.
- **A repository is not taken for a plain directory.** Where the repository a task names is not there (a volume
  that is not mounted), git cannot be run, git does not accept the repository, or it is a bare one, the task is
  set `blocked` with the reason. It used to run in an empty directory, or on the repository's own files. kfk's
  own git commands act on the repository a task names whatever `GIT_DIR` says in its environment.
- The result of a passed task names its branch only where the attempt worked in the task's worktree; `kfk task
  show` no longer looks for the files of an attempt that was never given a place.

## v0.0.9 (2026-12-01)

- **Each attempt is a process of its own.** A task's runner now starts `kfk _attempt` for every attempt and waits
  for it; the agent and the check run under it, in its process group. That one process is on record for the whole
  attempt (it used to be the agent, then the check), so a pause with `--stop` or a recovery stops all of an
  attempt by it, and it stays until its agent has gone so that what the agent started is still found. It gives
  the verdict itself. Nothing changes in how tasks are run or counted; `ps` shows one more process per agent at
  work, and `runs/<run>/kfk.log` holds what an attempt's own process had to say.
- What an attempt has at work, its agent and then its check, is on record beside the attempt's own process
  (`runs.work`). If that process is killed outright, its agent is still known for sure and is stopped with
  everything below it and with its group, as before.
- An agent or a check that runs past its time limit is stopped with what it started and with what has come into
  the attempt's process group since: also what a script that has ended left in the background.
- An attempt whose own process is killed from outside, or cannot be started, is cleared up by its runner: what it
  left at work is stopped, the run is marked `error`, and the task is set `blocked` with the reason.
- `tests/manual/upgrade.sh <old kfk> <new kfk>` rehearses an upgrade without a stop, with a stand-in for the
  agent: work in flight under the old kfk, the binary replaced, both versions at work side by side.
- Where an attempt works is decided by its runner before the attempt's process is there, and the worktree made
  then: a stop does not end git in the middle of making it.
- **Upgrading:** runners that are at work keep running their attempts the old way, inside themselves; runners
  started after the new kfk is installed start `kfk _attempt`. Nothing needs to be stopped. Two things hold only
  once the processes of the older kfk have finished or been restarted: an attempt whose own process was killed
  outright together with its runner is stopped for sure (an older kfk only asks it to stop); and going back to
  the older kfk while runners of this one are at work sets their tasks `blocked` at the next attempt
  (`kfk task reopen` once the newer kfk is installed again).

## v0.0.8 (2026-12-01)

- **What an attempt left running is said on the attempt.** An agent can start things that outlive it: a database
  for its tests, a watcher, a search that never ended. They used to go unnoticed for hours. Every attempt now has
  a mark that all it starts inherits (`KFK_ATTEMPT`), and after the verdict the attempt's note lists what still
  carries it: `left running: postgres (4711)`. Nothing of it is stopped, since kfk cannot tell what was forgotten
  from what other agents use (an `adb` server, a Gradle daemon). Not listed: a program that comes with macOS
  (a shell and the scripts it runs, `sleep`, `tail`), whose environment the system shows to nobody.
- **An attempt that is cut short is stopped with everything below it.** At a time limit, on `pause --stop`, and
  when its runner died, kfk used to stop the agent's own process group, and Claude Code runs every tool command
  in a session of its own. It now also stops everything the agent (or the check) has started: asked together,
  and made to stop when the grace is over. What a process starts on the request to stop (a shell's handler that
  clears up) is left to work until then.
- **A dead runner's agent is stopped for good, and nothing starts beside it meanwhile.** It used to be asked only,
  and the task was put back and could be started again while the old agent was still there. It is now made to
  stop after five seconds, where it is the very process that was recorded, and its attempt stays `running` until
  it is gone: no other attempt of the task begins before that. What could only be asked and stayed is said, on
  the attempt and in the answer of `kfk task pause --stop`.
- **A runner, an agent and a check are known by process id and start.** An id alone is given out again by the
  system: a dead runner whose id had gone to another process kept its task `running` for good.
- **One attempt at a time on a task.** An attempt does not begin while another attempt of the same task is still
  running (the task was reopened, failed or blocked by hand while its agent worked). The new runner waits, and the
  task says what it waits for.
- **Three runner deaths without a verdict in between set a task aside, whoever notices them.** The count was kept
  by one exec loop in memory and was lost when the keeper or `kfk status` recovered the task first. Restart the
  keeper after upgrading (`kfk diwan stop; kfk diwan start`): one from before does not count.
- **"Check passed" and "task done" are one write.** A runner that died between the two left an attempt that had
  passed under a task still running; recovery took that for lost work and ran the task again.
- **A database that cannot be brought up to the new version is refused with the reason.** A column that could
  not be added used to be passed over in silence, and showed later as an unrelated error.

## v0.0.7 (2026-11-30)

- **A click on a ticket right after the page refreshed no longer leaves the page.** For a moment after the goals
  tree (or any part that refreshes itself) was replaced, its links were not yet wired up: a click then followed
  the plain link to the ticket's own page instead of opening the drawer. What is new now works from the moment it
  is shown.
- **A page that refreshes itself no longer takes the keyboard's place away.** The place was kept only for things
  with a name of their own; on the agents page, and in other tables that are rebuilt every few seconds, each
  refresh threw the focus back to the top of the page. It now stays where it was.
- **The web pages are checked in a real browser on every change.** The page script ran only in a browser and had
  no test in the repository; the checks that found its bugs lived outside it. `tests/browser.sh` now drives
  headless Chrome through the goals tree, the drawer, the board, the grid (also with 5,000 tickets) and an
  accessibility pass, and CI runs it on every pull request. The checks that need a real Claude Code session
  (work outliving the session that started it; a pilot with real agents) are in `tests/manual/`, run by hand.

## v0.0.6 (2026-11-30)

- **Runs outlive the node that started them.** When an orchestrator's node ended while its `kfk exec` was running
  (a restart by the keeper, an account rotation, `kfk down --force`), the exec loop, its runners and their agents
  ended with it: Claude Code ends every process its commands started, and the loop was one of them. The docs said
  otherwise; the tests used a stand-in node that does not do this. `kfk exec` and `kfk run` now start the loop or
  the runner as nobody's child and watch it instead of owning it, so the work goes on. `kfk exec --detach` and
  `kfk run --detach` were not affected.
- **`kfk exec` joins work that is going on.** A second `kfk exec` on a ticket, which is what an orchestrator runs
  when it is back after a restart, waits for the tasks another loop or a `kfk run` has in hand and ends with the
  true summary. It used to end at once, with those tasks still running and the ones behind them "waiting on a
  dependency that did not finish".
- **Upgrading:** loops started by v0.0.4 or before are still children of their orchestrator and end with its node.
  Install this version when none is at work, or expect what they had in hand to start again.

## v0.0.5 (2026-11-30)

- **The web view stays quick with thousands of tickets.** Measured in Chrome with 5,000:
  - *Goals*: the page holds what is open and no more; what a ticket holds is fetched when it is opened. It loads
    in 0.2 s (it took 2 s, and froze for seconds at every refresh once anything was open), and a goal opens in
    0.1 s. A refresh that changes nothing rebuilds nothing. With everything expanded the tree does hold
    everything, and is then refreshed less often.
  - *Grid*: the server filters, sorts and cuts the rows, 200 at a time, with **Show 200 more** and **Show all**.
    It loads in 0.3 s (it took 9 s) and sorts in 0.3 s (it took 2.5 to 4.5 s). The filter looks through every
    ticket, and the address follows the view (`/grid?q=...&sort=...&dir=desc&n=...`), so it can be kept or passed
    on. Kinds now sort from goal to sub task and states in the order of the board.
  - Reading every ticket from the store is three times as quick.
  Both pages still work without the page script, through ordinary links and a form.
- **The pages can be read without seeing them.** Every table has a name; headings go down one level at a time (the
  lanes of the board and the blocks of a ticket's page were a level too deep); and a ticket that opens in the
  drawer takes the keyboard focus, so that a screen reader says what opened and the next Tab is inside it (before,
  the drawer could only be reached by tabbing through the rest of the page). An automated pass in Chrome
  (accessibility tree, keyboard order and visible focus, contrast in the light and the dark scheme) finds nothing
  else; nobody has listened with a screen reader yet.
- The pages no longer ask for an icon that is not there.

## v0.0.4 (2026-11-30)

- **The same build everywhere.** `rust-toolchain.toml` names the one Rust version that every machine and the
  release runner use, so a new Rust can no longer fail a build that changed nothing. The runner now has
  PostgreSQL, and runs the log-archive checks too.
- **`main` and the version tags are protected.** Changes reach `main` only through a pull request whose build
  passed; `main` cannot be force-pushed or deleted, and a version tag cannot be moved or deleted. The release job
  pushes with a deploy key of its own, which only runs for `main` can read, and no longer needs Rust: it writes
  the version into `Cargo.lock` itself.
- **Log archive.** Tested with PostgreSQL 19. `docs/logs.md` says how to build it from source (the way to go on an
  Intel Mac) and how to move an existing archive to a newer PostgreSQL without losing a line.
- **Web view.** The docs say what the pages are checked in: Chrome.

## v0.0.3 (2026-11-30)

- **A running task always has its runner.** A task is now taken in the name of the process that will run it, in
  the same step. Before, the runner wrote its own name a moment later, and one that died in between left its task
  `running` for ever, with nothing to requeue it and `kfk wait` never returning. `kfk exec` also notices at once
  when a runner dies, puts the task back and starts it again (it used to end early with the task still marked
  running); after three such deaths the task is set to `blocked` with the reason. `kfk run` says so when its
  runner died.
- **Whoever finds a dead runner also deals with its agent.** `kfk status` and `kfk wait` used to requeue the task
  and leave the agent at work in the same worktree, spending tokens. They, the keeper, `kfk run` and `kfk exec` now
  share one recovery: it asks the agent to stop and waits up to five seconds for it to go, so that the next
  attempt does not find it still writing. It also ends an attempt whose runner died after its task was dropped
  or closed by hand (such an attempt used to count against `max_agents` for ever; attempts begun by kfk up to
  v0.0.2 do not name their runner and are not found this way), and it no longer un-counts an attempt that had
  already finished.
- **Only the runner a task belongs to can change it.** Beginning an attempt, the waiting note and the final verdict
  are refused once the task has been requeued, paused and stopped, dropped or given to another runner. A verdict
  that comes late is put on record (`late-verdict`) instead of closing the task under its new runner. A recovery
  that was overtaken by another one changes nothing either.
- **Work left open under a closed ticket no longer counts.** After `kfk task done <id> --force`, `kfk exec` did not
  run what was left open beneath the ticket, but still counted it, so the ticket above read "7/10 done" and
  "not finished" for ever. Now one rule holds everywhere: the summary of `kfk exec` (which lists the rest as
  `closed above`), `kfk task done` on a ticket above, the web view's lanes, and the idle stop of an orchestrator.
  What an agent is still on counts wherever it is; nothing else under a dropped ticket does.
- `kfk exec` takes only tasks that are still queued when it gets to them: one that was blocked or failed in the
  meantime is left as it is.
- **Upgrading:** let `kfk exec` loops started by v0.0.2 or before finish, or stop them, before installing. One
  that is still running afterwards keeps working, but a task it has just claimed can be put back in the queue
  once before its runner has started; nothing is lost, the loop starts it again.

## v0.0.2 (2026-11-29)

- **Four levels of ticket.** A goal (`G-1`) holds milestones (`M-2`), a milestone holds tasks (`T-3`), and a task
  can be split into sub tasks (`T-3.1`). Each kind is numbered on its own. `kfk task add` takes the kind from
  `--parent`, or from `--kind`; `kfk exec` runs every task and sub task under whatever ticket it is given, and a
  dependency set on a goal or milestone holds back everything beneath it. A ticket is named by its label
  everywhere, however it is typed (`T-3`, `T3`, `3`), including in `--json`, where `id`, `parent` and `deps` are
  now labels.
- **Tickets from v0.0.1 are adopted** when the data home is first opened: each stream becomes a milestone
  (`M-1`, ... in order, with no goal) that is still found by its old label, and each of its tasks keeps its number
  and so its branch and worktree. Before installing over a running fleet, let agents finish and run `kfk down`;
  afterwards `kfk up` starts cos and the orchestrators with the new role prompts.
- **Test cases and evaluation criteria.** Two optional fields on a ticket (`--tests`, `--eval`), shown with it and
  given to the agent. The check still decides.
- **Pause and resume.** `kfk task pause <ticket>` holds a ticket and everything beneath it; `kfk task resume`
  lets it go on, and a `kfk exec` that was waiting carries on by itself. With agents at work beneath it, pause
  says which and asks: `--stop` ends them now without counting their attempts, `--finish` lets them finish. The
  web board gains a **Paused** lane and now reads left to right: Planned, Queued, In flight, Paused, Stuck, Needs
  you, Done.
- **Web view: a page for each view.** The top navigation now has Overview, Goals, Board, Grid, Agents, Nodes,
  Accounts and History. **Goals** opens level by level, from a goal down to its sub tasks. **Board** shows the
  levels you choose (goals; with milestones; with tasks; with sub tasks). **Grid** lists every ticket with every
  field, sorted by a click on a heading and filtered as you type. Clicking a ticket anywhere opens its detail in a
  **drawer** beside the page. The overview keeps what needs you, the count per lane and the day's numbers.
- **Pause and resume from the web view.** The drawer and a ticket's page have the buttons; with agents at work
  they show which and offer to stop them now or let them finish. Requests are accepted only from kfk's own pages
  on this machine, and `kfk config web_actions off` removes the buttons.
- A dependency that could never be met is refused: a ticket cannot wait for itself, for a ticket above it or for
  one beneath it. `kfk task cancel` now drops everything still open beneath a ticket, at every level.
- **mizan is now diwan.** The layer with no LLM has a new name (Arabic: the register, and the office that keeps
  it). `kfk mizan` is `kfk diwan`, the config key `mizan_every` is `diwan_every`, `kfk status --json` reports
  `diwan`, and the daemon writes `diwan.pid` and `log/diwan.log`. A value set for `mizan_every` is carried over,
  and a daemon started by v0.0.1 is still found: after installing, `kfk diwan stop && kfk diwan start` replaces it.
- **Web view.** A browser tab is titled `kfk: <page>` (it was `<page> · kfk`).
- **Every change is released.** A change that reaches `main` is built, linted and tested on a macOS runner, and
  then released as the next version in sequence (`v0.0.2`, `v0.0.3`, ... `v0.0.99`, `v0.1.0`): the version is
  written into the tree, tagged, and published with its section of this file as the release notes. Changes that
  arrive while a release is being built go out together in the next one. Pull requests are built and tested the
  same way, and say what they change in a file of their own under `changes/`.

## v0.0.1 (2026-11-24)

The first release. macOS only; built from source with `./install.sh`.

- **The fleet.** `kfk up` starts cos, a chief of staff, as an interactive Claude Code session in tmux. cos starts
  orchestrators on demand; orchestrators split a goal into small tasks and run short-lived agents on them.
- **Tasks with checks.** Every task has a shell check. An agent's work counts only when the check exits 0; a
  failed attempt is retried one rung up the model ladder. Each task gets its own git worktree and branch.
- **A pool of accounts.** `kfk auth` adds Claude subscription logins; tokens are kept in the Keychain. Each agent
  runs on the account with most headroom, and a run that hits a limit moves to another without losing an attempt.
- **mizan.** A daemon with no LLM in it: it watches nodes, restarts them, moves them between accounts, and
  records what they spend.
- **One local store.** Tasks, runs, sessions and events are in one SQLite file. Nothing is ever deleted.
- **Reports.** `kfk report` shows delivered work, tokens and the share spent on coordination.
- **Log archive.** `kfk logs` keeps every transcript in a private PostgreSQL cluster, synced incrementally.
- **Web view.** `kfk web start` serves an overview, nodes, tasks, accounts and a paginated history on
  `127.0.0.1:7878`, with a live two-way terminal for every node (this machine only; `web_shell` turns it off).
- **`kfk --version`.**

Known gaps are listed in the [README](README.md#status).
