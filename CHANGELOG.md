# Changelog

Versions are `v<0-99>.<0-99>.<0-99>`, counting up by one with every release. Newest first. The release job writes
this file, from what the pull requests say under [`changes/`](changes/README.md).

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
