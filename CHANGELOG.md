# Changelog

Versions are `v<0-99>.<0-99>.<0-99>`, counting up by one with every release. Newest first. The release job writes
this file, from what the pull requests say under [`changes/`](changes/README.md).

## v0.0.76 (2026-12-30)

- **The Analytics page shows "5-hour limits used" only where an account has such a limit.** Where no account had ever
  named one, the chart stayed empty and said that nothing was known of the period, as if figures were still to come.

## v0.0.75 (2026-12-30)

- **The Analytics page shows how much of the accounts' usage limits was used over time**: the weekly and the 5-hour
  limits, each with the fullest account and the average of all accounts. Until now each reading replaced the one before.
  kfk now keeps the highest and the last reading of each hour, in its own database on your machine. It asks no account
  more often for it. The two charts begin with this release: nothing is known of the time before.

## v0.0.74 (2026-12-30)

- **Every page counts the same way.** Overview, History, `kfk report` and `kfk status` now give the figures of the
  Analytics page: a review that passed is no task, a task that was opened again counts once, its first try is the first
  that its check judged, and an agent run counts when it ends. They also begin a period where Analytics does: 1 day is the
  hour under way and the 23 before, 7 days are today and the six before. So their figures change with this release, also for days gone by: on
  a fleet with many reviews fewer tasks passed, and each took more tokens. Nothing on record has changed.

## v0.0.73 (2026-12-30)

- **`kfk tidy` names the worktrees that are due and stay all the same.** The worktree of a closed task stays when it
  holds what nobody committed, when its commit is on no branch, or when it is not whole. Only `kfk tidy --yes` and
  the log of the day's tidy named those. Now `kfk tidy`, which removes nothing, lists each with why, and with how
  many files are changed and new (a new directory counts as one).
- **New files no longer go unseen with a worktree.** In a repository that is set not to show new files
  (`status.showUntrackedFiles=no`), git removed the worktree of a closed task with the uncommitted new files in it,
  without a word. kfk now has git look for them whatever the repository is set to.

## v0.0.72 (2026-12-30)

- **The board says when a milestone waits only to be closed.** A milestone whose tasks were all done stood in Queued,
  "waiting for a free agent or a dependency", though no agent was to come for it. Its card and its page now say that
  all the work under it is done and that it waits to be closed; a goal whose milestones are all done says the same.

## v0.0.71 (2026-12-29)

- **The web view has an Analytics page.** It shows how the work goes over 24 hours, 7, 30 or 90 days: the tasks that passed,
  the weighted tokens by role, how the agent runs ended, how many agents were at work at once, what a passed task took, and
  the tokens by model. Five figures at the top stand beside their value for the period before. Point at a column for its
  numbers, or open the table under each chart. It counts from what kfk has always kept, so the days before the upgrade are
  there too. [How it counts](docs/web.md#analytics-analytics) says where its figures differ from those of the Overview.
- **A refresh no longer moves the page under the keyboard.** With the keyboard on a link in a page that was scrolled, the
  Overview jumped at each refresh that brought something new.

## v0.0.70 (2026-12-29)

- **The side bar of the web view can be collapsed.** *Collapse side bar* at its foot makes it as narrow as its icons, and the
  page takes the room: the board, the grid and the terminals get wider. The word of an icon shows beside it under the
  pointer or the keyboard. The browser keeps the choice, and the next page opens with it.

## v0.0.69 (2026-12-29)

- **The web view says which kfk it is.** The number of the release stands at the foot of the side bar, and in a narrower window
  at the foot of the page. After an upgrade it shows at a glance whether the web view was started again.

## v0.0.68 (2026-12-29)

- **`kfk rm` says when the token of the account may still be in the Keychain.** Where the Keychain did not delete the entry,
  because it is locked for one, kfk said `slot 2 removed` and nothing else, and the token worked on until it expired. It now
  names the command that takes it away, and ends with status 1. `kfk notify off` says the same of the webhook.

## v0.0.67 (2026-12-29)

- **Sessions are told to send one message where they sent several.** A message wakes the session that gets it, and that one
  reads its whole conversation again, whatever the message says. cos and the orchestrators now collect what another session
  has to act on into one message, and send none that asks for no action. An orchestrator puts a question on its ticket
  at once, so that it is not lost before the message goes. A node that is up gets this at its next start.

## v0.0.66 (2026-12-29)

- **`kfk check` and `kfk auth` no longer wait without end for Claude Code.** The small call that says whether a token works
  has 60 seconds; then it is stopped, with everything it started. It could also wait for something that Claude Code had left
  running. A call that fails now says why, as in `slot 2: call failed (no answer in 60s)`, where it said only that it was
  not an auth error.

## v0.0.65 (2026-12-28)

- **The History page names every kind of event in Japanese and Turkish.** Six were left in English: `compact`, `handoff`,
  `hold`, `notice`, `renew` and `tidy`.

## v0.0.64 (2026-12-28)

- **`kfk land` can ask GitHub, and knows as whom.** The new setting `land_as` says, by the owner of the repositories or
  by one of them, as which GitHub login a repository's work is to go there, and what stays out: `kfk config land_as
  'acme=me acme/secret=no'`. Nothing is named at first. A name that is no repository or owner that kfk knows is refused,
  so that a slip of the pen keeps out what you meant to keep out; and a session can keep more out, but not let more go.
  `kfk land` lists each repository with it. `kfk land --github` (`-g`) then asks GitHub, through `gh` and as that login,
  whether the branch of a finished milestone is there and how its pull request stands: open (`in review`), merged, closed,
  or without the commit on record. A public repository has to be named by itself. It asks, and sends and changes nothing.

## v0.0.63 (2026-12-28)

- **A task whose `base` is a branch that only a remote has works on a branch of its own.** Git made a local branch of
  that name instead and put the worktree on it, so the agent committed there, the branch `kfk/T12` was never made, and
  kfk looked for the work where there was none. The branch now begins at the remote's. A local branch that came about
  that way stays, and later tasks with that `base` begin at it: delete it once its work is where it belongs.

## v0.0.62 (2026-12-28)

- **`kfk land` is quick, and says what is current.** Milestones without a branch on record that were finished before kfk
  noted where the branches of tasks begin are only counted; `kfk land --all` lists them as before. On one fleet with
  about a hundred of them the list took four minutes and had nothing else in it. Git now also merges in up to four
  processes at once, and work is recognised in the main branch where one of its files was renamed there later.

## v0.0.61 (2026-12-28)

- **kfk notes the commit at which the branch of a task begins.** A task's branch begins at what was checked out at the
  time, or at the task's `base`, and only git's log of the branch said so, for as long as git keeps that. `kfk task show`
  says it behind the worktree, and with `--json` as `starts`. Branches made before this version, or by hand, have none.

## v0.0.60 (2026-12-28)

- **`kfk land` lists the finished work that is ready to go to the main branch.** By repository, every milestone with a
  branch on record: `ready`, `held`, `not yet`, `no remote` or `in main`, with the reason. Every commit on the branch has
  to be one that the milestone's tasks made. Others hold it and are named, such as unpushed ones of yours that a task
  began on, or the work of a milestone that is not to land yet. Squash merges are recognised. Finished milestones without
  a branch on record come with the command that puts it there. It only lists: kfk fetches nothing, sends nothing and
  changes no repository.

## v0.0.59 (2026-12-28)

- **kfk knows which branch a milestone was integrated on.** `kfk task branch M-12 feat/currency` puts the branch and its
  commit on record, one in each repository the work is in; orchestrators do it once they have integrated a milestone. It
  names the tasks whose commits the branch does not hold. `kfk task show` says when the branch has moved since, and it and
  `kfk brief` name the tasks that were done after that, so a new session sees what is still to be merged. Until now the
  branch was only named in words, in the milestone's result. Nothing is pushed: this is the first step towards kfk
  landing finished work.

## v0.0.58 (2026-12-28)

- **Pause and Resume say when the web view gives no answer.** Pressed while the web view was stopped, or in the seconds
  in which it starts again after an upgrade, the buttons of a ticket did nothing and said nothing. They say now that the
  web view is not answering, in the drawer and on the ticket's own page, until the page gets its next refresh.

## v0.0.57 (2026-12-28)

- **`kfk status --json` says how each node is.** A seat there had only `state`, what kfk has on record: `up` for each node
  that is to run, also for one that had died. It has `node` beside it now, the state that the table shows (`up`, `dead`,
  `down`, `stopped`, `unknown`).

## v0.0.56 (2026-12-28)

- **A tmux that hangs no longer holds up kfk.** kfk waited for every answer of tmux without a limit, so a tmux server that
  hangs (on macOS that happens when the system opens no new terminals) hung diwan, `kfk status` and the web view with it.
  A question to tmux now has 10 seconds, and one that starts or ends a window 30; a process that got no answer sends no
  other question while that one waits, so a status over many nodes waits once. That tmux does not answer is never taken for a fleet that
  is down or a node that is gone: `kfk status` and the web view say `unknown`, diwan looks at no node in that round and
  goes on with the rest, the commands that would start, stop or move a node change nothing and say why, and a notice,
  where you have set a place for it, says that tmux gives no answer. A window that tmux was told to open when it stopped
  answering comes up once it goes on (tmux carries the order out), so that node counts as one that starts and is not
  started twice.

## v0.0.55 (2026-12-28)

- **A node that is at work is not started a second time where tmux does not show it.** kfk took a node for gone as soon
  as tmux showed no window of it. That is so for a moment where the machine can start no process, and for as long as kfk
  asks another tmux than the one the fleet is on (another `tmux_session` or `KFK_TMUX_SOCKET`): diwan or `kfk up` then
  started a second node on the same session, and `kfk down` put nodes on record as stopped that went on working. Now kfk
  looks at the node's process as well, known by its id and when it started. While that is alive the node counts as
  `unknown`: diwan leaves it as it is and says so once, `kfk up` starts it no second time, `kfk down`, `kfk swap` and
  `kfk rm` change nothing and name its process, and a notice, where you have set a place for it, says that and not that
  the fleet is down. A node that kfk stops has ended before it is on record as stopped, and a Claude Code that did not
  end when its window was closed is ended, so that nothing of it is left beside the node that is started after it.

## v0.0.54 (2026-12-28)

- **An account that gives no answer is left alone when the screen of its node says that it is at a limit.** diwan asks
  the account under a node that shows a limit, and what it answers goes on record. When it gave no answer (no network, a
  Claude Code too old to be asked), nothing did: the node left the account, the next agent was sent there and refused,
  and with two such accounts a node went to and fro between them, up to three times an hour. Now diwan takes the reset
  from the screen ("resets Jan 3, 2027 at 6:18am") and marks the account as full for the family of the node's model until
  then, or for 15 minutes where no time can be read. `kfk accounts` shows the mark (`blocked@fable FULL`), diwan's log says
  it, and the account's next answer about the family takes it off.
- An account that was refused at sign-in long ago and has been signed in since is not named as refused while it is only at
  a limit.

## v0.0.53 (2026-12-28)

- **diwan no longer takes words that a node prints for a usage limit or a refused sign-in.** It read "You've hit your
  limit" and "Please run /login" anywhere on a node's screen: in the output of a command, in an answer, in a message,
  typed in the input box. The node was then noted as at a limit and its account asked, and where the account gave no
  answer the node was restarted on another; or it stood under "Needs you" for a sign-in that nothing was wrong with,
  and after three minutes in Slack where notices are on. Now they count only as Claude Code draws them, a line of
  their own, and only while the node has not gone on. The words of a dialog (folder trust, bypass-permissions mode,
  sign-in) count only while the input box is not there.
- diwan sees a limit also when something is typed below it and not sent. Claude Code writes the node's name on the rule
  above the input box, which diwan did not know for the box: it took what was typed for a message that was sent, and
  the limit for one that was over. A full context ("Context limit reached") is no longer taken for a limit of the
  account.

## v0.0.52 (2026-12-28)

- **A node that tmux does not start holds up no other, and is started again.** Where tmux refused to start the window
  of a node, diwan's whole round ended there, and the other nodes were not looked after for a minute; a node that was
  to get a new session could be left without one; and `kfk up` ended before it had started the rest of the fleet, diwan
  among it. Now both go on with the other nodes and say what tmux said, and a later round of diwan starts the node.
  Such a refusal is not counted as one of the three restarts within the hour.

## v0.0.51 (2026-12-28)

- **Agents can run on an API key when no subscription has room: `kfk on <slot> --usd <dollars>`.** A key of the Claude
  Console that you entered (`kfk auth --api-key`) stays off until you turn it on with an amount. From then on a task that
  every subscription is too full for, or has refused, goes to the key instead of waiting, and so does the work of a
  subscription whose sign-in is refused or gone; nodes never do. Claude Code ends one agent at 10 dollars by its own
  estimate (the setting `key_run_usd`), kfk sets as much aside for each that is at work, and turns the key off once the
  amount is used. An estimate is no bill: **set a spend limit in the Console, which is the one that holds**. Only you
  can turn a key on, in a terminal of your own; anyone can turn it off.
- `kfk accounts`, `kfk status` and the Accounts page say what is used of the amount, or why kfk turned a key off. A task
  that finds no account says so too.
- After an upgrade, a runner that is still at work from v0.0.49 or earlier does not use a key; one from a later kfk does, as
  soon as the key is on. Before you go back to an earlier kfk, turn the key off.

## v0.0.50 (2026-12-28)

- **An agent can run on an API key inside kfk, though nothing gives it one yet.** This is groundwork: no command says
  yes to paying for a key, and no agent is started on one. What is there: the store keeps an owner's yes, up to an
  amount in dollars, and counts what agents have cost since, by their tokens where Claude Code gave no cost. An agent
  on a key is given it by the helper alone, and sends it to the address that was agreed to, whatever your shell or the
  repository it works in names. A busy server leaves the key alone for a while; a key that is refused is turned off, and
  the task is not failed for it.
- `kfk check <slot>` asks an API key the way an agent on it would: without your `ANTHROPIC_CUSTOM_HEADERS`.
- **Work would go to an API key when no subscription has room, though no key can be turned on yet.** The second half of the
  groundwork: a task is given to a key only where every subscription is full or has refused it. One agent may cost up to
  `key_run_usd` there, a new setting (10 US dollars): Claude Code ends its session at that, and as much of the agreed
  amount is set aside for it while it is at work, so agents that run together stay within the amount but for the last
  step of each. A task waits until that much is free of the amount; one that finds the amount used says why the key was
  turned off. No node ever runs on a key.

## v0.0.49 (2026-12-27)

- **A task goes back to an account that has room again.** An account that refused one attempt of a task for a limit was
  left alone for the rest of that task, also after the limit was over, unless the task had come to wait for an account
  (`capacity_wait_s`). Now, once another attempt of the task has failed its check, the next one may go there again when
  the refusal is over.
- **kfk says which agent runs were on an API key, and what they cost.** `kfk status` and `kfk task show` name the account as
  `3 (API key)`, and the web (the Agents page, and the pages of a task and of an attempt) as `3 · API key`; `kfk report`
  gives the number of such runs and their cost, by Claude Code's estimate at list price. No agent runs on a key yet: that
  comes with a later release. Until then only `--json` looks different: each attempt there now has `kind` (`sub`, `key` or
  null: the kind of its account, not of the ticket) and `src` (where Claude Code said its session had its key from, or
  null).

## v0.0.48 (2026-12-27)

- **`kfk auth --api-key` takes an API key of the Claude Console**, for a pool that is not on subscriptions alone. kfk
  asks for the key without showing it, says who pays, tries it with one small call, and keeps it in the Keychain.
  `kfk check <slot>` asks it again. **Nothing runs on a key yet**: agents on one come next, and nodes after them. Both
  commands are for you alone: a node, an agent or a session of Claude Code is refused.
- **A key or a token that is typed as a word of a command is refused and not repeated**, in `kfk auth`, `check`,
  `label`, `on`, `off` and `rm`: it would stay in your shell's history.
- Upgrading: a kfk whose `kfk accounts` has no column `kind` does not know what kind of account a slot holds. Before you
  go back to such a version, take an account on an API key out with `kfk rm`.

## v0.0.47 (2026-12-27)

- **kfk says when no account of the pool is on.** All new work then runs on the login that Claude Code has saved, which
  is easy to miss and may be another account. `kfk off` and `kfk rm` say so when they take the last account out of the
  choice, `kfk accounts` and the Accounts page while it lasts, and `kfk accounts` then lists that login as well.
- **`kfk accounts` and the Accounts page show the kind of each account** (`sub`: a subscription). In `kfk accounts` it
  is a new column after `state`: a script that counts columns has one more. kfk also knows accounts on an API key of
  the Claude Console, which no command adds yet. It starts nothing on one, asks it nothing, and hands its key to no
  command, and a slot does not change its kind.

## v0.0.46 (2026-12-27)

- **An API key is never handed to a session as an account's token.** A key of the Claude Console that was put by hand
  where kfk keeps a token was given to Claude Code as one, and refused at every start. Now that account counts as one
  that holds no token (`NO TOKEN` in `kfk accounts`), and its work goes to the others. Groundwork for accounts on an
  API key, which kfk does not have yet: the store records of what kind an account is, and of every attempt where its
  session said it had its key from.

## v0.0.45 (2026-12-27)

- **A node, too, runs only with the token of its account.** Where an account had no token (its entry in the Keychain was
  gone), cos or an orchestrator could be started on it all the same, and ran on the login Claude Code has, on record
  as that account's. Now such an account gets no node, and another that holds a token does, also one that is nearly
  full. While none of the accounts that are on holds one, `kfk up` starts no node and no loop and leaves the hold of
  `kfk down` on, `kfk orch start` is refused, and diwan restarts no node that is gone; each says `no account that is on
  holds a token (kfk auth <slot>: 0, 1)`. With every account off, or none in the pool, nodes start on the saved login as
  before.
- **A node that works is not ended for a session that cannot start.** While the token store cannot be read (a Keychain
  that has locked itself), or no account that is on holds a token, a node whose session was due for a new one was
  stopped, and waited in its window. Now it goes on with the session it has, diwan's log says why, and the new one
  comes once it can start; `kfk fresh <seat> --now` is refused meanwhile. A node whose hand-off is more than ten
  minutes old when a turn begins in it is asked for a new one, so that the next session is not given an old one.
- **A node at its usage limit looks for a place again as soon as an account is signed in or turned on** (`kfk auth`,
  `kfk on`). It waited for up to half an hour (`probe_every_s`).
- `every account's token was refused` no longer names one command for several slots: `kfk auth 0,1` puts one account
  into both.

## v0.0.44 (2026-12-27)

- **An agent runs only with the token of its account.** Where the token of an account of the pool could not be read
  as an agent was started (a Keychain that had locked itself, or an entry that was gone), the agent was started all
  the same, with no token, and ran on the login Claude Code has: outside the choice of accounts, and on record as
  the account's. Now none is started without it. While the token store cannot be read the task waits: it says
  `waiting: the token store cannot be read (...)`, holds no agent's place, and goes on by itself within a minute of
  the store being readable again (where macOS puts up its password dialog, all this from when that is answered)
  ([Troubleshooting](docs/troubleshooting.md#accounts)). An account that holds no token is left for another, without
  counting the attempt, whose note says `auth rejected on this account (it holds no token)`; `kfk auth <slot>` puts
  that right. With no account in the pool, or with all of them off, agents run on the saved login as before.
- A task whose runner was started before the upgrade is set aside instead of waiting: `kfk could not run it: the
  token store cannot be read (...)`.

## v0.0.43 (2026-12-27)

- **A refused credential is known by what Claude Code reports, not only by its words.** kfk told a refused
  token from any other failure by words in what the session said ("401", "access token is invalid"). A refused
  API key says "Invalid API key", and a session with nothing to sign in with says "Not logged in · Please run
  /login": neither was known, so the attempt counted as a failure of the task, the next one went a rung up the
  task's ladder, and after `max_attempts` the task was set aside as failed though nothing was wrong with the
  work. Claude Code also reports what kind of error a request ended on, and kfk reads that now, also for an
  account whose plan or organization does not allow its sign-in. Such an attempt ends as `limit`, as a refused
  token did before: it does not count, the account is kept out of the choice for an hour, and the work goes on on
  another account that is on and has room ([Troubleshooting](docs/troubleshooting.md#accounts)). A "401" in the
  output of an agent that was cut off at its work is no longer taken for a refusal.
- **The task and the attempt say what was refused and what mends it.** The attempt's note carries Claude Code's own
  words, `auth rejected on this account (Not logged in · Please run /login); moved to another`. With no pool the
  task is tried once and set aside with `the saved login refused its last attempt at sign-in (Not logged in ·
  Please run /login); its owner signs in (claude, then /login), then run it again`, where it failed after three
  attempts before. A task that finds no account names those of the pool that wait for their owner: `no account
  has headroom for opus; earliest reset Sat 14:07; slot 3 was refused at sign-in, which its owner mends`.
- **A refusal that Claude Code says is another's is not held against the account.** Where kfk handed a session a token and no request was
  sent (a mode that takes no token from its environment, as `--bare` among `agent_flags`), nobody refused the
  token. Where the session had a key of its own (an `apiKeyHelper` in the settings it reads, which Claude Code puts
  before the token), it was that key the server refused. Where the account's token could not be read, the agent
  ran on the login Claude Code has. And a 403 from a firewall, a proxy or a network that is not served says
  nothing of any account. In all of them the attempt is judged like any other; of the first three its note says
  what happened.
- `kfk check` says `REJECTED` for a login that is not signed in, where it said "call failed (not an auth
  error)", and gives Claude Code's own words: `slot login: REJECTED (Not logged in · Please run /login)`. It no
  longer asks the saved login in place of an account whose token is not there or cannot be read. `kfk auth` stores
  no token that the server refused, in whatever words. For an account whose plan or organization does not allow its
  sign-in neither asks for a new one, which would be refused as well.
- With no pool, a runner that was started by v0.0.41 or earlier starts such an attempt over and over until its
  owner signs in: `kfk down --finish` and then `kfk up` puts every runner on the installed kfk.
- Measured with Claude Code 2.1.358 and made-up credentials; the recordings are among the tests. The 403s and the
  account whose plan does not allow its sign-in go by Claude Code's own description of its fields.

## v0.0.42 (2026-12-27)

- **With no pool, an agent that meets a usage limit is no longer started again at once, over and over.** An
  attempt that ends at a usage limit is not counted, and its task is given an account again
  ([Accounts](docs/accounts.md#limits-in-mid-flight)). With no account in the pool, which is how kfk runs with no
  setup, the only account is the login Claude Code has, and the choice always answered with that login. The
  task's runner began the next attempt there at once, it ended at the same limit, and so on without a pause until
  the limit was gone: each a `claude -p` of its own and a line in the task's history. The same went for a login
  whose sign-in the server refused. A task's runner now leaves the login alone after it refused an attempt, as it
  leaves an account of a pool: until the window the server named resets (while that window stands refused on
  record), 15 minutes where it named none, an hour after a refused sign-in. The task is set aside (`blocked`) and
  says which account refused it and from when it is worth running again, or waits for that with
  `capacity_wait_s`. After a refused sign-in it names no time, which would mend nothing: its owner signs in
  again first. Other tasks are given the login as before, and `kfk run` on the task tries at once. Found by
  reading the code, not on a fleet.
- **What this costs on one login.** With `capacity_wait_s` at its default (`0`), every task that is started while
  the login refuses is set aside after one agent, and none is started again by itself when the refusal is over,
  where the runners used to go on at that moment: `kfk run <task>` starts one again, or `kfk task reopen <task>`
  and `kfk exec`. Who runs unattended on one login sets `capacity_wait_s` (`900` at least; hours for a usage
  limit). A refusal that lasts a moment only (too many requests at once) then costs its task a quarter of an hour,
  where it was started again at once.
- **A task that waits for an account goes back to one that refused it.** A task's runner kept the accounts that
  had refused an attempt out of its choice for as long as it lived. With `capacity_wait_s` set, a task that had
  been refused on every account waited the whole time and was then set aside, also where an account was free
  again long before. A runner that waits now goes back to such an account when the refusal is over. An attempt
  that is refused again before it did anything does not start the time over; one that worked before it met a
  limit does. To an account where its attempt had worked and was then refused with no window named, a runner
  goes back once and no more: kfk cannot tell that from an agent whose output only reads like a refusal, and such
  attempts are not counted. Where that leaves no account to go back to, the task is set aside at once. A runner
  that does not wait tries each account once, as before. A task that is set aside now names an account that has
  room and that only its own refusal kept its runner from (`slot 3 refused its last attempt for a limit; run it
  again`), and a task that waits names the one its runner tries again first; both said `no account has headroom`
  of every case.
- A runner that was started before the upgrade is still the earlier kfk and goes on as before until its task
  ends; `kfk down --finish` and then `kfk up` puts every runner on the installed kfk.
- **On the page of several terminals a terminal connects again by itself** once its node is up: after the node was
  stopped and started, and after the web view was started again, as an update of kfk asks for. Each had to be connected by
  hand. A terminal of a node that was not up yet connects as soon as it is.

## v0.0.41 (2026-12-27)

- **Terminals, a page with the terminals of several nodes** (`/terminals`). Tick nodes in the list on the left, and
  the live terminal of each opens on the right. The terminals share the window, as many beside each other as gives
  the largest text, and are laid out anew when you pick another node or change the window. One of them, or all of
  them together, can have the whole window; each can be opened alone in a new tab, or closed. What you type goes to
  one terminal, and so does the mouse wheel; over the others it scrolls the page. The tab remembers which nodes you
  picked.
- In every terminal, the last line stays in sight when the window moves to a display with another pixel density.
- A terminal in a box of the same size always asks its node for the same size. In windows of some widths it asked for
  one column more when it looked again, and the node was drawn anew for that.

## v0.0.40 (2026-12-27)

- **A node that is stopped takes its own web terminals with it, and no other.** With terminals of several nodes
  open, in tabs or windows, stopping one of the nodes could end the terminal of another one, while its own stayed
  and went on with a node that was still running, cos as a rule: what was typed there went to that node. The tmux
  command that ends a terminal did not say whose, and tmux then takes the session that was used last. It names the
  terminal's own session now.
- **A web terminal has at least 80 columns and 24 rows.** A node has one screen, at the size of whoever was active
  on it last, and keeps that size when they leave. So a terminal in a small window made the node itself small, down
  to 20 by 5, where Claude Code has no room and diwan can miss what it reads the screen for. Where a window has no
  room for 80 by 24, the terminal's box scrolls. A terminal page that was open before this update asks for the old
  sizes: load it again.
- **The edges of a web terminal are in sight.** Every terminal had two columns and most of a row more than its
  box: the right edge and the last line, where Claude Code writes its status, were cut off. A terminal now takes
  what its box has room for.
- While a window is being dragged, its terminals no longer resize their nodes at every step, only when the window
  stays at one size.

## v0.0.39 (2026-12-27)

- **A terminal in the web view shows its node or ends.** Three rare cases let a terminal type into another node, cos
  as a rule. Where a node was stopped in the moment its terminal opened, the terminal stayed, on the window that the
  fleet's session showed. Where your tmux configuration says `detach-on-destroy off`, a terminal whose node was
  stopped was moved to the fleet's own session instead of ending. And where two windows of the fleet were swapped by
  hand (tmux's window menu offers it), a terminal went on with the window that had come to its node's place. The
  terminal's tmux session is now given the node's window before the browser is attached to it, ends with its node
  whatever that option says, and is ended by the web view as soon as tmux says that it shows another window. A
  terminal that cannot show its node ends at once and leaves nothing behind.
- The web view opens terminals one at a time. Where several are opened in one moment macOS can refuse one, or leave
  the process that asked for it hanging.
- The web guide said that a terminal disconnects when diwan starts its node again. It does not: it stays and
  shows the new session, and disconnects when the node is stopped. The guide says so now.

## v0.0.38 (2026-12-27)

- **The Settings page of the web view can set the numbers it shows.** `kfk config web_settings on` gives each of
  the 26 number settings a field with a **Set** button, and a **Default (N)** button where the settings file names
  the setting. A number is whole, in plain digits and within limits of its own, which stand under the field and in
  the web guide; `kfk config` and the file go on taking any number. A number that is in force already is not
  written, so a default typed into the field of a setting that the file does not name does not hold that setting
  against the default of a later kfk. The answer to a press is the whole list again, with one line in the row of
  the setting: what it is now and what it was, that nothing was changed, or why the number was not taken.
- **The switch is off unless you turn it on**, and it is apart from `web_actions`, so an upgrade brings no new
  button by itself. With the switch off the page only shows, and names the command. Turning it off holds from the
  moment `kfk config web_settings off` answers: a press that was still on its way is refused. The rule is that of
  the pause and resume buttons: the web view listens on this machine, and the request names this machine and comes
  from the page's own script. No page can turn the switch on, and none can set a flag, a tool, a model, a path, an
  address or another switch.
- **Each change from the page is on record**: an event of the kind `config`, which the History page lists, and
  `kfk diwan status` among its last ten events ("max_agents 12, set in the web view (it was 8)"). `kfk config` and
  a change in the file leave no event, as before.
- **Before you turn the switch on after the upgrade**, start the keeper and the web view again (`kfk diwan stop`,
  `kfk diwan start`, `kfk web stop`, `kfk web start`). Then wait until every task that was running at the upgrade
  has its verdict; or, in place of the waiting, run `kfk down --finish` and `kfk up`. A kfk from before this
  version cannot read a settings file that names `web_settings`, and the runner of a task is the kfk it was
  started as. A task that such a runner still holds says `waiting: ... unknown setting "web_settings"`, and the
  work under its ticket stands still until that runner is ended ([Troubleshooting](docs/troubleshooting.md#tasks)).
  The file is right: leave it where it is.

## v0.0.37 (2026-12-26)

- **The web view has a Settings page** (`/settings`): the 26 sizes, limits, waits and intervals kfk goes by
  (every setting that is a number but `pg_port`, which names a socket), under the headings of the configuration
  guide, each with its value and what it counts, whether the settings file names it or it is at its default, what
  it does, and when a change of it applies. A setting whose change reaches a task that is waiting or a node that
  is up says so, and a row says which number kfk goes by where that is not the one that is written (the whole
  part of a number that is not whole; 1 where less is written for a time limit, for the pause between two runs of
  a check or for diwan's wait between rounds; 0 where less is written for the time a check may go on saying "not
  yet"). Under `node_fresh` the page works out what the numbers come to: by
  the settings alone for cos and for an orchestrator that start from now on, and, for each node that is up and
  goes by other numbers, where its session is in fact replaced, since a node keeps the size it was started with
  and no model compacts later than where it ends.
  The page shows, and changes nothing: a setting is changed with `kfk config <key> <value>`. The extra flags that
  nodes and agents are started with, tools, models, paths, addresses, ports and the settings that are on or off
  are not on it. In English, Japanese and Turkish.
- **A task whose check says "not yet" names the pause that is taken.** With `check_retry_s` below 1 its ticket
  said "kfk runs it again every 0s" while kfk waited a second between two runs; it now says the second, and a task
  set aside after a `check_wait_s` below 0 says "after 0s". The least kfk goes by for such a setting is kept in
  one place, which the Settings page asks too.
- **`kfk config` marks a key that the file names at its default** (`(set; the default too)`). Such a key stays
  where it is when a later kfk has another default, which the list did not show.

## v0.0.36 (2026-12-26)

- **The installer keeps the settings file in your config directory**, `~/.config/kfk/settings.json`
  (`$XDG_CONFIG_HOME/kfk/settings.json` where that is set), beside the record of where the data home is, and
  leaves a link to it in the data home. Every kfk goes on reading `settings.json` of its data home and finds the
  file through that link, a kfk that is running too, so nothing is started again for it; `kfk config` and an
  editor change the file where it now is. An upgrade moves the file of an install that is there: it is written
  at the new place first, and the link then takes the old file's place in one step.
  - A file that is in the config directory already is not written over. A first install takes it as its
    settings: no data home on record, and a data home that no kfk has used. Everywhere else the installer leaves
    a file that this data home does not go by, at every run, and says so: a second data home does not take the
    first one's file, nor does one that is installed for again after it was removed, and a file that you brought
    back into the data home, or left behind when you started from the defaults, stays as it is.
  - A link is left as it is: one in the data home that leads to another file, and one in the config directory
    that leads to the data home's own file.
  - An `XDG_CONFIG_HOME` that is no full path is refused by the installer: the file would go under the checkout.
- **`kfk config --move-to <file>`** (`-m`) does the same for any file, one among your dotfiles for example. With
  the data home's own `settings.json` for the file, the settings come back there. Where a link in the data home
  already leads to another file, nothing is moved, and kfk says so with exit status 1: bring the file home
  first. A directory is refused, and so are a link that leads nowhere and a file that leads back to the data
  home's own, which would become a link to itself. `kfk config` now says where the file is, and through which link.
- A data home that the installer did not make (one that `KFK_HOME` alone names, a throwaway one) keeps its file
  in itself and reads no other, as before. A copy of an installed data home holds the link, so it goes by the
  original's file until it is given its own: `KFK_HOME=<copy> kfk config --move-to <copy>/settings.json`.

## v0.0.35 (2026-12-26)

- **The README and the configuration guide give figures from a day on one fleet.** The Status section of the
  README says what `kfk report` showed in the 24 hours to 12:17 UTC on 2026-12-26 on the fleet kfk is developed
  on, with a pool of its owner's own accounts: 403 tasks passed in 499 agent runs, a third of the tokens went to
  coordination, and no session of cos or of an orchestrator was compacted in the middle of a turn. The guide
  gives what an agent and an orchestrator started with there once the settings of v0.0.25 were in, beside the
  figures from an empty directory: the first answer of a run counted 15,900 tokens at the median where it had
  counted 31,600 the day before, and a session of an orchestrator started at 46,600 where it had started at
  50,400. Nothing in kfk itself changes.

## v0.0.34 (2026-12-26)

- **A node's session is replaced at 450000 tokens and compacts at 650000** (`node_fresh`, `cos_compact`,
  `orch_compact`; they were 350000 and 500000). The two move together because of kfk's own rule: a session is
  replaced no later than three tenths of its size below where it compacts, so that the node has room to hand
  over. With `node_fresh` at 450000 beside 500000, sessions would still have been replaced at 350000. Agents are
  as they were (`agent_compact`, 500000).
  - What it buys and what it costs: fewer hand-overs, and a node that keeps what it worked out for longer; and
    each call near the end of a session reads more, since a node reads its whole context with every call.
    Which weighs more depends on the fleet: `kfk report` shows what the nodes cost and how their sessions
    went, and `kfk config node_fresh 350000` brings the earlier point back.
  - The room is still ample. On one fleet, in two and a half days, the 62 sessions that reached the earlier
    point grew by 10000 tokens more at the median before they ended, and by 29000 at the most; there are
    195000 below where a session compacts now.
  - A fleet that set none of the three moves with the upgrade, each node as its next session starts: a node
    is told where it compacts as it starts, and a session that runs is replaced by what it was started with.
    `kfk fresh <seat>` does it at once. A value in `settings.json` stays as it is (`kfk config orch_compact
    --unset` takes it out); where the earlier 500000 is set there, sessions go on being replaced at 350000.

## v0.0.33 (2026-12-26)

- **A seat can only be put on a number that holds an account.** `kfk seat set <seat> <n>` and `kfk swap <seat>
  <n>` took any number under which something was kept beside the tokens of this pool: another data home's token,
  or one that a data home you deleted left behind, and the number under which `kfk notify slack` keeps its
  webhook. The seat was pinned there and shown on account `?`. No node was started there: a start gave the seat
  another account and took the pin off. Such a number is now refused, in the words of `kfk as`:
  `slot 50 holds no account (kfk accounts)`.

## v0.0.32 (2026-12-26)

- **A task's check no longer inherits an API key from your shell.** The docs said that `ANTHROPIC_API_KEY`,
  `ANTHROPIC_AUTH_TOKEN` and every `CLAUDE_CODE_*` variable of the calling shell are dropped from nodes, agents,
  checks and `kfk as`. For a check only the account's token was: a key or a gateway's token in your shell
  reached the checks of what that shell started (`kfk run`, `kfk exec` and `kfk task done` typed there, and the
  loops that `kfk up` starts again), each a command that an orchestrator wrote. A check now loses these too. One
  whose tests need a key of their own has to get it another way, a file it reads or a secrets tool it calls
  ([Tasks and checks](docs/tasks-and-checks.md#writing-the-check)).

## v0.0.31 (2026-12-26)

- **`kfk as <number>` runs a command only on an account of the pool.** It took any number for which something
  was kept beside the tokens, and gave the command what was there as the account's token. The Slack webhook of
  `kfk notify slack` is kept there under a number of its own, so `kfk as` with that number put the webhook into
  the environment of whatever command it was given. A number that is no account of the pool is now refused, and
  nothing is run ([Accounts](docs/accounts.md#running-something-as-an-account)).

## v0.0.30 (2026-12-26)

- Add a security policy file, and say where the private report form is (#49)

## v0.0.29 (2026-12-26)

- **The web view's tab has an icon.** It is kfk's mark, the K on a mint tile that stands beside the name in the
  navigation, and the two are now one file, `docs/images/kfk.svg`: the page carries it beside the name and names
  it as its icon. A browser that draws no SVG icon (Safari before version 26) shows none, as before. A web view that
  was running before the upgrade is the earlier kfk: start it again to get the icon (`kfk web stop && kfk web
  start`).
- **A loop that could not be put on the installed kfk says so in its log too.** In v0.0.28, where the kfk that is
  installed answered that it takes a loop over and then could not be started, the loop's log ended with "this loop
  goes on as the kfk that is installed now", and the reason was on the ticket only (`exec-not-renewed`). The log
  now says that the loop stays the kfk it was, and why.
- **After an upgrade, `kfk down --finish` and then `kfk up` puts the whole fleet on the installed kfk.** The
  installer's hint and Troubleshooting now name that way first: it needs no key, no process id and no `--jobs`,
  because `kfk up` starts every loop again with the limit on its record. The loop-by-loop way stays, for a fleet
  whose nodes are to stay up. Troubleshooting also says that a runner ended by hand counts as a runner that died,
  and what to do where a loop is gone.
- **`kfk task set <id> result=...` sets what a ticket says of how it stands, and `result=` takes it off.** The
  notes of v0.0.26 said so, and the command refused the field. What the ticket said before is kept as a note in
  its history, and a closed ticket keeps the time it was closed at. (The help now also names `reviews`, which the
  command took already.)
- **`kfk task set <id> timeout=20m` no longer leaves a ticket that nothing can read.** `timeout` and
  `max_attempts` took any text and wrote it where a number belongs. From then on `kfk task show`, `kfk task ls`
  and `kfk task set` itself failed on that ticket ("Invalid column type Text ... timeout_s"), and only sqlite3 by
  hand mended it. Both take a whole number now and refuse anything else, and with no value (`timeout=`) the ticket
  goes by the setting again. If a store has such a ticket: `sqlite3 <data home>/kfk.db "update tasks set
  timeout_s=null where typeof(timeout_s) not in ('integer','null')"`, and the same for `max_attempts` (a number
  with a fraction, as in `timeout=9.5`, was kept as one and is as unreadable).
- **An orchestrator is told to settle the reviews it has spent, and is reminded of old ones.** A review that asked
  for changes stays `blocked` after the work was mended and reviewed again, and nothing told its orchestrator what
  to do with it: its role page had no word of `kfk task cancel`. On one fleet about 150 tickets that their own
  check had set aside with 69 lay blocked under one orchestrator, 120 of them under a single milestone, and some
  hundred of them reviews that had asked for changes; they counted as blocked work, kept their worktrees from
  `kfk tidy`, and kept `kfk task done` from closing their milestones. The role page now says when such a review is
  spent (the work was mended and a review after the mend has approved, or what was decided above the orchestrator
  settled the work) and how to drop it (`kfk task cancel`, its verdict stays on record): three lines. And
  `kfk brief` reminds an orchestrator at the start of a session of the tickets that their own check set aside with
  69 and that were neither changed nor noted for two days: how many, which lies longest, and the first twenty by
  name. A note on a ticket keeps it out of the reminder for two days, for one that waits for an answer from above.
  kfk cancels none by itself. An orchestrator has both from its next session on (`kfk fresh <seat>` gives it one
  as its next turn ends, `kfk fresh <seat> --now` at once).
- **The README, the FAQ and Accounts say plainly what kfk needs, what a pool of accounts does, and how kfk is
  written.** Nothing about how accounts work has changed; the words have. Until now the README opened with the
  pool: diwan "chooses which Claude account every session runs on, moves a session to another account before a
  usage limit". kfk needs one login, the one Claude Code already has, and the texts now say that first. A pool is
  described as what it is: an option, for accounts that are yours alone. What kfk does with one is said in one
  place (the README's section on accounts, and [Accounts](docs/accounts.md)), with what to know before you add an
  account: whether you may use several accounts in that way is decided by the terms that apply to them, not by
  kfk, and a provider can suspend or close an account that is used against its terms. Why now: that question is
  not settled, and a description that leads with the pool reads as an offer kfk does not make. And the README has
  a short section on how kfk is written: with Claude Code, as its commits say; held to account by the gate that
  every change passes in CI; and what that gate does not show.

## v0.0.28 (2026-12-26)

- **A loop of `kfk exec` goes on as the kfk that is installed.** A loop runs for as long as its ticket has work,
  and until now it stayed the kfk it was started as, whatever was installed since. It took no fix that was made to
  it, and a setting that came with a later kfk stopped it: it could not read a settings file that named the new
  key, and started nothing while it could not (on one fleet two loops stood still for eight hours, with nothing
  on their tickets). A loop now knows which file it was started from and looks at that path in every round. Another file
  that has stood there for two seconds is asked whether it takes the loop over (`kfk _exec <ticket> <jobs> --fits`,
  answered with `kfk <version> takes the loop over`) as soon as none of the loop's runners is at work, and is then
  put in the place of the loop's process: the same process, on the same record, so `kfk down`, `kfk up` and a
  `kfk exec` that waits for it see no difference. The ticket says so (`exec-renewed`, with the version). A file
  that does not give that answer (an earlier kfk, one that cannot read the settings file, a file that is no kfk)
  is not gone on as: the loop stays the kfk it was and says why (`exec-not-renewed`). What stays as it was: a
  runner is the kfk it was started as until its task has its verdict, and the keeper, the web view and the nodes
  are started again by hand after an upgrade ([Architecture](docs/architecture.md#processes)).
- **Upgrading:** loops that a kfk of before v0.0.28 started do not do this. After this upgrade, end each of them
  once when none of its agents is at work, and start it again: `kill` the process `kfk _exec <key> <jobs>`, where
  `<key>` is what `kfk task show <ticket> --json` gives as `key` (not the number in the ticket's label), then
  `kfk exec <ticket> --detach`, with `--jobs <jobs>` if that number is not 0
  ([Troubleshooting](docs/troubleshooting.md#tasks)). Until then, set no key that their kfk does not have.

## v0.0.27 (2026-12-25)

- **A milestone whose turn has not come is no longer said to be "not cut into tasks yet".** A milestone with
  nothing beneath it that waits for another ticket (or a goal over it does) is counted as waiting for another
  ticket, in `kfk status` and `kfk report`; behind a ticket that is blocked, failed or cancelled it is counted with
  the work that is stuck. "Not cut into tasks yet" is left for the milestones that nothing keeps their orchestrator
  from cutting. On one fleet 9 of 11 milestones that v0.0.25 called not cut were waiting for another milestone.

## v0.0.26 (2026-12-25)

- **A ticket that was reopened no longer looks as if it still waited for you.** `kfk task block --result "needs
  owner: ..."` puts a question in front of the owner, and `kfk task reopen` after the answer left that question on
  the ticket as its result (on one fleet 19 tickets that were to do still said `needs owner`). The question is now
  taken off when the ticket is reopened, or closed without a new result, and kept among its notes (`it had asked:
  ...`). Tickets that an older kfk reopened keep what they say; `kfk task set <id> result=` clears one.

## v0.0.25 (2026-12-25)

- **Agents start with the built-in tools a task is done with.** Claude Code describes every built-in tool to the
  model at every step. On one fleet, over 200 runs, 95 of 100 tool calls of agents were Bash, and ten of the
  twenty-one built-in tools were not called once: the ones that message other sessions, schedule a wake-up, move to
  another worktree, edit notebooks. An agent now starts with Bash, Read, Edit, Write, WebFetch, WebSearch and Skill
  (new setting `agent_tools`, given to Claude Code as `--tools`): measured there in an empty directory, 12,200
  tokens a step where it was 17,500. `kfk config agent_tools default` gives every tool back, and so does
  `agent_background on`, since the work in the background has tools of its own; where `agent_flags` says `--tools`,
  those are the ones. Without `Skill` it is 3,600 tokens less again, and a task whose spec asks for a skill can
  then not call it ([what an agent starts with](docs/configuration.md#what-an-agent-starts-with)). Nodes are not
  changed.
- **Orchestrators start with a short list of skills and without workflows.** An orchestrator's session lasts for
  hours, and what it starts with is sent again with every step. On one fleet, in a month and 61,000 tool calls,
  the orchestrators had called a skill nine times and a workflow never. An orchestrator is now shown the skills by
  name (new setting `orch_skills_list`, 1000 characters; each can still be called) and has no workflows, which
  start agents that kfk neither places nor counts (new setting `orch_workflows`, off). Measured there in an empty
  directory: 21,500 tokens a step where it was 29,000. Its MCP servers, its work in the background and its
  scheduled tasks are left as they are, and so is cos altogether
  ([what an orchestrator starts with](docs/configuration.md#what-an-orchestrator-starts-with)). An orchestrator
  that is up has the new start from its next session on (`kfk fresh <seat>` gives it one at once).
- **kfk says where the open work stands.** `kfk status` has two new lines: how many milestones are open and how
  they stand (at work, with a task that can start, waiting for another ticket, paused, blocked or failed
  themselves, with only blocked or failed work left, finished beneath and not closed, not cut into tasks yet), and
  how many tasks are to do beneath them and why they have not begun (they can start and a loop is there, they can
  start and no loop runs them, they wait for a ticket that is at work, to do, or blocked, they are paused, they
  have no check). `kfk report` says which milestones stand each way, who owns them and which has stood still the
  longest, and names the milestones under which a task can start and no loop runs. No model reads the tickets for
  it: it is the rule by which a loop starts tasks, asked of every open milestone at once
  ([Where the work stands](docs/tasks-and-checks.md#where-the-work-stands)). On one fleet 28 of 57 open
  milestones were finished beneath and not closed, each waiting for something outside the fleet, and no task that
  could start was without a loop: nothing there said so before.
- `kfk status` says how many orchestrators are up, of how many at the most (`max_orchestrators`).
- `kfk report` says how many agents were at work at once in the period, on average and at the most, beside how
  many may be (`max_agents`).
- **The worktrees of closed tasks can be removed.** kfk left every task's worktree in the data home for good: on
  one fleet that was 4,600 worktrees and more than a terabyte after a month, growing by a hundred a day. `kfk tidy`
  says how many are due (their task was closed, done or cancelled, three days ago or longer, and no open review
  reads it) and why the others stay; `kfk tidy --yes` asks git to remove those, one after the other and at low
  priority. It is `git worktree remove`, never forced: git refuses a worktree with changes or files that were not
  committed, and kfk keeps one at a commit that is on no branch. What git ignores in a worktree (what was installed and
  built) goes with it; the task's branch stays, so nothing that was committed goes, and a task that is opened
  again gets its worktree back from its branch. With `kfk config tidy on`, diwan starts a tidy once a day
  (`tidy_after_days`, 3, says how long a task has to be closed). It is off until you turn it on.

## v0.0.24 (2026-12-25)

- **diwan can tell you when the fleet as a whole is in trouble.** `kfk notify slack` asks for a Slack webhook of
  yours (without showing it, or from standard input), keeps it in the Keychain and sends a line to try it. From
  then on diwan posts one line there when the tmux session is gone while nodes were to run, when a node is at a
  usage limit and no other account has room for it, and when a node cannot start or waits for what only you can
  give (a trust dialog, a sign-in). Each trouble is said once, when it has lasted three minutes (`notice_after_s`),
  and never twice within an hour. A line names seats and never a ticket. It is off until you turn it on
  (`kfk notify off` turns it off again and forgets the webhook), and it is the one request to a network that kfk
  makes itself: `curl` is given the webhook on its standard input. diwan cannot say that the machine went down, or
  that diwan itself was stopped.
- **kfk counts the rounds of review.** A review says what it reads: `kfk task add ... --reviews <ticket>` (or
  `kfk task set <task> reviews=<ticket>`). Its check says 0 when it approves and 69 when it asks for changes; a
  review that asks for changes is set aside at once as `changes asked`, uncounted and with no dearer model. Each
  such verdict is a round of review of that ticket's work, whether a new review gave it or one that was opened
  again after the mend. As a review is added or opened again, kfk says where the work stands once that matters:
  that this one only checks the findings before it, when the work has its two full reviews; and that there is no
  further round, once changes were asked three times. It refuses nothing: what happens then is decided by cos or
  by you. `kfk task show` says how the rounds stand, on a review and on the ticket it reads; `kfk report` says
  what the reviews of the period took, which piece of work has had the most rounds, and which were sent back
  three times or more. Reviews that were added before, or without `--reviews`, are not counted.

## v0.0.23 (2026-12-25)

- **"Needs you" lists what is asked of you, and nothing else.** A task that its check set aside with exit status
  69 was marked `needs owner`, and stood under "Needs you" with its milestone and goal. Checks that say 69 for
  "the review asks for changes" or "set aside" filled the list: on one fleet 146 of 149 entries came from a check,
  and the three questions that cos and an orchestrator had for the owner stood among them. Now only a ticket that
  a node, or you, block with `needs owner` waits for you. A task that its check set aside is marked `set aside:`
  and is its orchestrator's to mend or to ask about; it stands under Stuck. Tasks that were marked before are
  read the same way: nothing needs to be changed on them.
- **`kfk status` names what waits for you.** It printed the twenty newest blocked tickets, whatever they waited
  for. Now each ticket that waits for you has a line, `needs you: <ticket> (<owner>): <what it asks>`, and one line
  says how many others are blocked, by the node that owns them. In `--json` output every ticket says so with
  `asks_owner`: `kfk status --json | jq '.blocked[] | select(.asks_owner)'`.
- **Review rounds are bounded.** kfk's instructions for orchestrators and cos now say: one piece of work gets at
  most two full reviews; a review after those only checks that the findings before it were mended; and when
  changes are asked a third time there is no further round: the orchestrator asks cos, and what happens next is
  the owner's to decide (accept it with a follow-up, cut the scope, or one more round). A model that reviews finds
  something more each time, so rounds without a limit do not end: on one fleet three quarters of what the agents
  spent in a week went to reviews and the fixes they asked for, and single pieces of work reached a thirteenth
  round. A node reads its instructions when it starts, so each gets the rule with its next session. kfk does not
  count the rounds yet: that, and their share in `kfk report`, comes next.

## v0.0.22 (2026-12-25)

- **`kfk up` in another terminal ends a `kfk down` that still waits.** A `kfk down` that was waiting (for a node to
  end its turn, or with `--finish` for the attempts in flight) went on after the hold had been lifted: it took
  tasks from runners that were about to begin, ended every loop, and said the fleet was down while it was up. Now
  it looks at the hold before each step, takes nothing more down once the hold is gone, says so, and ends with exit
  status 1. `kfk up` waits for it to end, and starts again what it took down in the moment before it saw so: a
  node that it stopped, a loop that it ended.
- **`kfk down --stop` does not hold a fleet that `kfk up` has just brought up.** A `kfk down --stop` whose hold was
  lifted in the moment before it ended the agents held the fleet anew and ended them: the fleet was up and held,
  and nothing said so. It now ends the agents only under the hold that it set itself.
- **`kfk up` starts no agent while the token store cannot be read.** After a restart with the Keychain still locked
  it refused to start the nodes, as before, but lifted the hold and started the loops of `kfk exec`, whose agents
  would have run without their tokens. Now the fleet stays held and no loop is started until a `kfk up` can read
  the store.
- `kfk up` is refused when a node runs it while the fleet is held: it would stop the node that runs it before the
  hold is lifted.
- A node is no longer counted as in the middle of a turn because an agent it started in the background is still at
  work after its turn has ended. `kfk down` waited `down_wait_s` for such a node and said it was stopped in the
  middle of a turn.
- **`kfk up` starts again only the loops it should.** It started every loop of `kfk exec` on record whose process
  was gone, whatever ended it: one that you had killed by hand came back with the next `kfk up`, however long
  after. Now `kfk down` marks the loops it ends, and `kfk up` starts again those, the ones that went with the
  machine (a loop whose process started before the machine did), and the ones that went with the whole fleet
  (nothing took the fleet down and nothing of it is left, no node, keeper or loop: a logout ends everything, and
  is no restart of the machine). A loop that ended by itself is not started again: kfk says so, names the ticket,
  and takes its record off; `kfk exec <ticket>` starts it. `kfk down` on a fleet that went as a whole keeps its
  loops for `kfk up` too. After a `kfk down` of v0.0.19 to v0.0.21, which marked nothing, every loop that is gone
  is started again, as before.
- **`kfk down` lets a runner say its last word.** A runner whose attempt had just ended as an error, or at a usage
  limit, could have its task taken from it before it had set the task aside or taken the attempt off the count:
  the task went back to the queue as if nothing had happened, and was run again after `kfk up` although kfk could
  not run it. Such a task is now left to its runner for up to ten seconds, and `kfk down` waits that long for it.
- **A loop passes over a task that cannot run yet.** A task with no spec, no definition of done or no check ended
  the loop that met it, and with it the work on every other task under the ticket. `kfk exec` refuses to start a
  loop over such a task, but one could be added while the loop ran, and a loop that `kfk up` starts again is not
  checked. The loop now leaves it as `todo` and runs the rest; it is run once it is whole.
- **A session that has only aged is taken up again when its node starts.** Since v0.0.20 a node that started
  (`kfk up`, or diwan after its Claude Code had exited) gave up a session that had run for `node_age_h` hours,
  without the hand-off that a session is asked for, and the hours a fleet was down counted. Now it is taken up,
  and asked for its hand-off as its next turn ends.
- **A node that runs is replaced by where it compacts, not by where the setting says.** A setting that is changed
  reaches a node at its next start, so after `cos_compact` or `orch_compact` was raised (by the upgrade to v0.0.20,
  say) a node that still ran compacted in the middle of a turn before kfk asked for its hand-off. A node now says
  with its status line what its Claude Code was started to compact at, and kfk goes by that.
- **A compaction of a conversation that was left alone is known as one also where a turn was interrupted.** A turn
  that is interrupted with Esc has no end that Claude Code tells kfk of, so the node counted as in a turn, and the
  compaction as one of a full context: the session was replaced. kfk now also looks at how large the context was.
- **A session is taken up only where it fits.** kfk keeps what each model takes on each account, as the account
  said it when it was asked about the model, or a node's status line did, and looks once more as a node starts: a
  session that would leave no room in what the seat's model takes there starts new. That was not needed while
  every session was replaced at 120000 tokens; it is with sessions of 350000, where a seat is given another model
  or an account gives a model less. Where nobody has said yet what the model takes there, as at the first `kfk up`
  after this upgrade, what the session's own node said stands: the sessions that the upgrade finds are kept.
- **A session is not replaced before it has done some work.** What it has grown by is measured from its first step
  on the work, and no longer from when kfk first saw it: on a model that takes 200000 tokens a new session read
  75000 to pick its work up, was replaced for that, and left the same reading to the next one.

## v0.0.21 (2026-12-25)

- **Agents start with what a task needs.** An agent's session started with everything your Claude Code is set up
  with (every plugin's MCP servers and tools, the full list of skills, workflows, scheduled tasks), and all of it
  is sent again with every step the agent takes: on the fleet this was measured on, 48,300 tokens a step before
  the task had said a word, a quarter of all that its agents used. Now an agent starts with no MCP server, a short
  list of skills (each can still be called by its name) and neither scheduled tasks nor workflows: 33,000 tokens
  there. Your `CLAUDE.md` files, hooks and the built-in tools are as before. Each part is a setting:
  `kfk config agent_mcp on` gives agents your MCP servers back (or name the ones a task needs with `--mcp-config`
  in `agent_flags`), `kfk config agent_skills_list 0` the full list of skills, and `kfk config agent_background on`
  scheduled tasks and workflows, with the work in the background that it already stood for
  ([what an agent starts with](docs/configuration.md#what-an-agent-starts-with)). Nodes are not changed.

## v0.0.20 (2026-12-25)

- **Sessions have room to work.** A session of cos or an orchestrator now compacts at 500000 tokens and is replaced
  at 350000 (`cos_compact`, `orch_compact`, `node_fresh`; they were 200000 and 120000), and an agent's compacts at
  500000 (`agent_compact`, was 150000). The old numbers were made for models that take 200000 tokens; on a model
  that takes a million they had a new session, which reads 40000 to 125000 tokens to pick its work up, compacted
  within minutes of starting, and more than a third of all agent attempts compacted at least once. A value you set
  in `settings.json` stays as it is: take it out (`kfk config orch_compact --unset`) to move to the new one, then
  `kfk fresh <seat>`.
- **kfk reads what a node's model takes from its status line**, and never asks for more: a session on a model that
  takes 200000 tokens is still replaced at 120000, whatever `node_fresh` says. The rule: a session is replaced no
  later than three tenths of its size (80000 tokens at least) below where it compacts.
- **A session that Claude Code compacts while it waits goes on.** Claude Code compacts a long conversation that
  was left alone for about an hour, so that its next call is small. kfk used to count that against the session and
  replace it at the next turn. Now it asks for a short summary, tells the node where the rest is on record, and
  leaves the session be. A compaction in the middle of a turn, where the context was full, still ends the session
  with that turn.
- **A session is replaced after a day** (new setting `node_age_h`, 24; `0`: never for that), as a turn ends, so
  that no node works from summaries of summaries.
- A session is no longer protected from replacement for its first ten minutes. It is left until it has grown by
  20000 tokens since kfk first saw it, which says the same thing without a clock.
- **`kfk report` shows how the sessions went**: for each node how many it had, how often one was compacted in a
  turn and between turns, what a new one starts with, and how much it reads before its first step on the work;
  and how many agent runs were compacted. See [Sessions](docs/sessions.md#what-the-numbers-say). Counted from this
  version on.
- `kfk diwan` lists compactions among its events, and the web view measures a node's context against where its
  session really compacts.

## v0.0.19 (2026-12-25)

- **`kfk down` takes the whole fleet down, in order, and `kfk up` goes on with the work.** Before a restart of the
  machine: `kfk down --stop` (end the agents; their attempts are not counted) or `kfk down --finish` (let them
  finish the attempts they are on). kfk holds the fleet first, so that nothing new starts; stops every node between
  two turns (a node in the middle of a turn is told to end it, and waited for up to the new setting `down_wait_s`,
  120 seconds); then the agents; then the loops of `kfk exec`, whose records stay. After the restart `kfk up` lifts
  the hold, starts those loops again and starts cos and the orchestrators that owned open work: the tasks that were
  stopped are run again on the same rung, with no death counted against them. `--all` stops the web view and the
  PostgreSQL of the log archive too. See [Taking the fleet down](docs/shutdown.md).
- **A machine that went down without `kfk down` comes back the same way.** `kfk up` starts again every loop of
  `kfk exec` on record whose process is gone. Before, the work under a ticket stood still until its orchestrator
  ran `kfk exec` again.
- While the fleet is held, `kfk run` and `kfk exec` are refused and say why, and `kfk status` shows the hold
  (`held_since` in its JSON).
- `kfk down --force` is now `kfk down --nodes` (`-n`): it stops the nodes at once and nothing else, and the work
  goes on without them. The old name is still taken. A plain `kfk down` is refused while attempts are running, as
  before, and now asks for `--stop` or `--finish`.
- `kfk down` is refused when a node runs it: it would stop its own window halfway.
- A node's settings name one more hook, `StopFailure`: a turn that an error of the API ended is over for kfk too.

## v0.0.18 (2026-12-25)

- **A node's session no longer grows old.** cos and the orchestrators used to keep one conversation for as long as
  the fleet ran: every restart resumed it, and Claude Code compacted it again and again, each summary longer than
  the one before. After a month, cos had 21k tokens of room left after a compaction and compacted every seven calls,
  for six minutes at a time. Now a session is a cache of the work and the store is its record. Once a node's context
  has reached the new setting `node_fresh` (120000 tokens), kfk asks the node for a short hand-off (`kfk handoff`,
  at most 6000 characters) and diwan starts it with a new session. The new session reads `kfk brief`: one page,
  made from the store, with the hand-off, the open goals and milestones, what is blocked and what waits for you. A
  node in the middle of a long turn is told after a tool call, so it hands over before compaction is reached.
  Compaction stays on as a brake only: a session that was compacted is replaced when its turn ends, and a turn that
  is compacted three times (`node_compactions`) in the middle of it. No model is asked anything for this: Claude
  Code tells kfk of each turn through hooks. See [Sessions](docs/sessions.md).
- **`kfk down` and `kfk up` go on with the work.** `kfk up` starts again the orchestrators that `kfk down` stopped
  while they owned open work, not cos alone. A node takes its session up again while that is small, and starts with
  a new one if it has grown; kfk says which do. A node that diwan restarts after it exited follows the same rule.
- New commands: `kfk fresh <seat>` gives a node a new session by hand (`--now` does not wait for its turn to end),
  `kfk handoff` writes or prints a hand-off, and `kfk brief [seat]` prints the page a new session starts from.
- **One loop runs the work under a ticket.** A second `kfk exec` on a ticket whose loop is running joins that loop
  and prints the same summary. Before, every call started a loop of its own, and an orchestrator that called it
  after each restart left many of them running.
- After the upgrade, a node gets the hooks when it is next started. `kfk fresh <seat> --now` starts one at once;
  `kfk down`, then `kfk up`, starts them all, each with a new session if the one it had has grown.

## v0.0.17 (2026-12-06)

- **The web view speaks English, Japanese and Turkish.** Choose a language in the navigation menu (English, 日本語,
  Türkçe), or let it follow your browser. The choice is kept in a cookie, and live updates keep the language of
  their tab. Everything the view itself says is translated: pages, buttons, labels, errors, dates, relative times,
  numbers and what diwan notes on a node. What comes from your tasks (titles, specs, logs, transcripts) is shown as
  it is. The `kfk` commands stay in English.
- **A new design, light and dark.** A navigation rail with icons, state badges with an icon and a word (never colour
  alone), cards for the board and the overview, and a ticket drawer that opens beside the page. The overview shows
  where all work stands as one bar, and a slow pulse while agents are at work. Cards lift a little under the
  pointer, counts tick to their new value, and what changed in a live update is tinted for about two seconds. With
  reduced motion set in your system, nothing moves; the tint stays, without the fade.
- **Built and checked against WCAG 2.2 AA:** landmarks, headings, named controls and tables, a skip link, visible
  focus, targets of at least 24 px, contrast in both themes, the drawer as a dialog that keeps the keyboard inside
  it, and pages that work at 320 px wide. A screen reader hears only what matters from live updates: a new or
  answered question, and a ticket that is now stuck or done, at most once every ten seconds. The browser checks test
  all of this in the three languages and both themes; no person with a screen reader has tried it yet.
- Live updates can be paused for a tab (Pause updates); the pause is shown above the page title, with a button to
  resume.
- Transcript times are in your time zone, like the other times. A pause or resume that fails says why, and a ticket
  label that is not written as one is answered with how to write it. Under a paused ticket, a task that was taken
  but has not started says which ticket it waits for. Searching the grid treats I, İ, ı and i as one letter in every
  language, so English titles are found from the Turkish view too. A goal that asks you something is listed under
  Needs you, as its lane already counted it.
- The README shows the web view. Its pictures come from the demo data, and `tests/screenshots.sh` takes them again.

## v0.0.16 (2026-12-06)

- **kfk asks every account before it places a node, and leaves one that is full for the node's model.** Requests
  on fable count against a window of fable's own beside the weekly one, and when that window is full Claude Code
  says "You've hit your Fable limit" though the weekly window has room. kfk never saw that window: a node's status
  line has only the general windows, and `kfk check` asked on haiku. So cos was kept on, and restarted on, an
  account that was full for fable, and stopped there. Now `kfk up`, `kfk orch start`, a restart by diwan and
  `kfk swap <seat>` without a slot first ask every account that is on and holds a token, with one small request
  on the node's model (about 400 input tokens, 8 at a time, each for at most 30 s and all for at most 60 s; an
  answer younger than `probe_fresh_s`, 600 s, is used as it is). A node keeps its account while that has room,
  and goes elsewhere when it is full, when its token is refused, or when another account has 10 points more room
  or fewer other nodes on it. `kfk up` says what it asked and where a node went:
  `kfk: cos goes to slot 2 (wk 20%, wk fable 5%); it was on slot 0, which is full for fable until Sat 18:00`.
  When no account answers (an older Claude Code that does not know the options of the call), nothing is moved,
  and kfk says why. Agents are chosen as before.
- **diwan asks while nodes run, and moves a node on what its account answers.** Each round, after it has seen to
  the nodes, it asks the account each running node runs on again once its answer is older than `probe_fresh_s`,
  and every other account about the models of the running nodes every `probe_every_s` (1800 s; `0`: never), at
  most 8 accounts in a round. A question costs a small request on that model, and one to an account whose weekly
  window has reset starts its new window. When a node's screen shows a limit ("You've hit your Fable limit", and
  the question after it, which diwan did not recognise before) or its account is at `node_max_util`, diwan asks
  the account the node runs on first (always when the limit first shows on the screen; after that,
  `probe_fresh_s` after an answer that was served while the limit was on the screen or at `node_max_util`, and a
  minute after any other; its log says so) and moves the node when the account is at the limit after that; the
  screen alone moves it only when no account has answered about the node's model lately, and then not to one
  whose token was just refused. The node goes to an account that answered with room, or stays; a running node
  that stays keeps the question on its screen until it is answered, and when every account has said how it
  stands, every account is asked for it again at most every `probe_every_s` (not by itself when that is `0`; one
  that was not asked in time, or gave no answer, is asked again sooner). A running node whose account has room is
  not moved. A limit counts only while it is the last thing on the screen, or the question after it stands below
  it before anything else: a node that is resumed draws its old conversation again, a limit it hit included, and
  `kfk up` and diwan no longer take that for a limit. A limit that comes while diwan may not restart a node (3
  times an hour) is noted so in `kfk status`, and its account is asked as soon as diwan may.
- **An error of the API for too many requests is not taken for a full account.** A question that ends with a 429
  or "rate limit" error which names no usage window says nothing of how full the account is, and is counted as no
  answer. Before, the account would have been marked full for a quarter of an hour, and a node moved off it.
- **Of two windows that are as full, the one that resets later counts** for when an account is free again: an
  account whose five hours at 100% end in two hours, but whose week refused the request for six days, is free in
  six days. The order of full accounts and the time kfk names follow it.
- **A slot you name pins the seat there.** `kfk swap cos 4` and `kfk seat set cos 4` put cos on slot 4 and keep it
  there while that account has room for it; when the account is full, cos is moved and the pin is off.
  `kfk seat auto <seat>` takes the pin off, and so do `kfk swap <seat>` without a slot and `kfk rm` of the account.
  `kfk seat ls`, `kfk status` and `kfk up` show a pinned seat's slot as `4 pinned`. A node that runs on another
  account than the slot set for its next start (`kfk seat set`, `kfk swap -n`) goes there when diwan finds it at a
  limit where it runs, if the slot has room: `cos goes to slot 4, which was set for it; it ran on slot 2, which is
  full for fable until Sat 18:00`.
- **`kfk check -m <model>`** (`--model`) asks on that model, as kfk asks before it places a node, and keeps the
  answer: `slot 0: ok | wk 20%, wk fable 5%`, `slot 1: full for fable until Sat 18:00`, `REJECTED`,
  `call failed (<why>)`, or `not asked: <why>`. Without it, `kfk check` is as it was.
- An account whose turn did not come in the 60 seconds all the questions have is not asked, is not put on record,
  and is asked the next time (`2 were not asked`). Stopping kfk while it asks (Ctrl-C on `kfk up`,
  `kfk diwan stop`) stops the questions with it.
- A slot that is named (`kfk swap`, `kfk seat set`) must be on, as it must hold a token; a seat that is put on
  another account as its node starts (its slot was turned off later, or lost its token) is pinned no longer.
  `kfk swap <seat>` without a slot that finds no other account changes nothing, its pin included.
- A window of one model family is named by the family everywhere: `wk fable` in `kfk accounts` and `kfk seat ls`,
  `week · fable` in the web view.
- **A Keychain that is locked is no longer taken for one without tokens when a node is placed or started.** kfk
  says so, moves no seat and takes no pin off, and starts no node: before, a node was put on another slot and
  started without a token, on the saved login. `kfk up` says `cos is not started without its token`,
  `kfk orch start` is refused, and diwan does not restart a node that is gone until the store can be read. A node
  whose window starts just as the store becomes unreadable waits in it, says why, and starts once it can be read.
  With every account off no token is read to place or start a node, and nodes run on the saved login as before.

## v0.0.15 (2026-12-06)

- **Every option has a one-letter form beside its long one**, as on other Linux command-line tools: one letter after
  one dash, the usual letter where there is one, and the same letter for the same option in every command. Letters
  can be written together, and a value can follow its letter at once (`kfk task ls -Ojn5`). A capital stands beside
  a small letter of the same command: `-E --eval` beside `-e --effort`, `-C --class` beside `-c --check`,
  `-T --timeout` beside `-t --tests`, `-D --dep` beside `-d --dod`, `-O --open` beside `-o --owner`. `--fresh` and
  `--finish` are `-F`; `-f` is `--force`, and in `kfk auth` it is `--from-log`.
  - *Fleet*: `kfk up` `-d --dir`, `-F --fresh`; `kfk down` `-f --force`; `kfk status` `-j --json`; `kfk report`
    `-d --days`; `kfk orch start` `-m --model`, `-e --effort`; `kfk config` `-u --unset`.
  - *Accounts*: `kfk auth` `-p --paste`, `-f --from-log`, `-l --label`; `kfk rm` `-y --yes`; `kfk swap`
    `-n --no-restart`.
  - *Running*: `kfk run` `-d --detach`; `kfk exec` `-j --jobs`, `-d --detach`.
  - *`kfk task add`*: `-p --parent`, `-k --kind`, `-o --owner`, `-s --spec`, `-d --dod`, `-c --check`, `-t --tests`,
    `-E --eval`, `-r --repo`, `-b --base`, `-C --class`, `-m --model`, `-e --effort`, `-T --timeout`,
    `-a --max-attempts`, `-D --dep`.
  - *`kfk task ls`*: `-o --owner`, `-p --parent`, `-s --status`, `-k --kind`, `-O --open`, `-j --json`, and
    `-n --limit` (as in `head -n`).
  - *The other `kfk task` commands*: `show` `-j --json`; `done` `-r --result`, `-f --force`; `fail`, `block` and
    `cancel` `-r --result`; `pause` `-s --stop`, `-F --finish`.
  - *Every command*: `-h --help`.
- **The version is `kfk -V` and `kfk --version`**, with a capital, as is usual on Linux. The small `-v` is refused:
  it is left free for a `--verbose`, should kfk get one.
- **The help is complete.** `kfk -h`, `kfk --help` and `kfk help`, and the same for every command however deep
  (`kfk task add -h`, `kfk help task add`), say what the command does and what every argument and every option is:
  what a slot, a seat, a ticket, a model, an effort, a class, a kind or a status looks like and which there are, the
  unit, the default, and what happens without it. `-h` is the summary, a line each, and `--help` says more; no line
  of either is wider than 80 columns, but for the first line of `kfk -h` and `kfk --help`, which says what kfk is.
  `kfk diwan`, `kfk logs` and `kfk web` name each of their actions and what it does. Commands whose form is not
  obvious end with examples (`kfk up`, `kfk auth`, `kfk config`, `kfk swap`, `kfk as`, `kfk exec`, `kfk logs`,
  `kfk task add`, `kfk task ls`, `kfk task set`), and `kfk -h` ends with the commands of a first session;
  `kfk --help` also says where the data home is and what each exit status means. The usage lines name what is
  expected (`kfk as <SLOT|SEAT> <COMMAND>...`, `kfk task set <ID> <KEY=VALUE>...`), and `kfk accounts` shows its
  other name, `kfk ls`. An option that is added without a short form or a description, and an example that kfk would
  not accept, now fail the tests.
- **Descriptions that said more than kfk does are corrected.** `kfk up` keeps cos on the account it has
  while that can be used, and does not look for the best one; `kfk exec` runs the tasks that are todo, not every
  open one (`kfk run <id>` runs one that is blocked or failed); `kfk task cancel` drops what is todo or blocked
  beneath a ticket and stops no agent (`kfk task pause <id> --stop` does); `kfk orch ls` lists every seat with its
  account, cos included, as `kfk seat ls` does, not the orchestrators and their queues; `kfk orch stop` is refused
  while the orchestrator owns open tasks. kfk does as it did; only the help changed.
- **Three small faults that the new help made plain are put right.** `kfk attach` goes to the tmux server the
  fleet is on, also when `KFK_TMUX_SOCKET` names another one (before, it looked on the default server). `kfk off`
  says what happens to a node on that account: it stays there until its next start (it used to say the node kept
  the account). And the help says which exit status a refused value gets: 1, with a `kfk: ...` line, for a value
  kfk checks itself after reading the command line; 2 only for a command line that cannot be read.
- **Nothing else changed.** Every long form works as before, with the same values and the same defaults. `kfk`
  alone prints the help as before, on standard error and with exit status 2. `kfk as <slot> <command...>` still
  hands the command line on untouched, and an argument that begins with a dash is still given after `--`
  (`kfk config agent_flags -- "--permission-mode acceptEdits"`). The value of an option that begins with a dash is
  joined to the option, as before with `=` (`--spec=-x`) and now also to its letter (`-s-x`).
- **Settings are a file now: `settings.json` in the data home** (`~/.kfk/settings.json`, unless the installer was
  given another `--home` or `KFK_HOME` names another). Before, they were rows in the database and reachable only
  through `kfk config`. `kfk config` reads and writes the file, it can be edited by hand, and a change made either
  way is seen without a restart. Two settings ask for more, as they did before: `web_addr` needs the web view
  restarted (`kfk web stop && kfk web start`), and `tmux_session` is changed while the fleet is down (`kfk down`,
  then `kfk config tmux_session <name>`, then `kfk up`). There is one file per data home and none elsewhere:
  several settings (the directory to start in, the tmux session, the web address) are facts of one data home.
- **The file names only what was set.** Every key it does not name is at kfk's built-in default, so a default that
  a later release improves reaches an install that never set that key. `kfk config` still lists every key with its
  value, and the default beside one you changed (`(default 8)`, or `(empty by default)`), and now ends with the
  path of the file. New: `kfk config <key> --unset` takes a key out of the file, which puts it back at its default.
- **Values are checked, and a number has one spelling.** What a setting takes is told from its default: a number,
  `on` or `off`, or text. `kfk config max_agents four` is refused, where before it was stored:
  `max_agents must be a number, and "four" is not`. In the file a number may be written `4` or `"4"`, and on or
  off also `true` or `false`. However a number is given, kfk keeps it in one text, without an exponent:
  `kfk config timeout_s 1e3` answers `timeout_s = 1000`, and `92.50` is `92.5`.
- **A settings file that kfk cannot understand is an error, and is never taken for one that sets nothing.** Text
  that is not JSON, an unknown key, a value of the wrong kind or a file with nothing in it (one that sets nothing
  holds `{}`) stops every command with the file's path and the reason
  (`<path>/settings.json: ... Put it right, or move it away to start from the defaults`), because the flags that
  sessions are started with are settings. A fleet that is running is not stopped: a kfk process that is at work
  keeps the settings as it last read them and records one `settings` event (`kfk diwan` shows it once the file is
  right); diwan does no round and tries again a minute later; a node whose session ends meanwhile keeps its window
  and is restarted once the file is right; and no attempt begins and `kfk exec` starts no runner meanwhile, since
  the kfk that would be started for it would stop on the file: a runner waits, its task says what it waits for
  (`waiting: <path>/settings.json: ...`), and it goes on by itself once the file is right, at the same try. A file
  that is broken for a moment sets no task aside while it is broken, also where it breaks just after a runner has
  looked at it and the attempt's own kfk stops on it: the runner waits then as well. Only a file that is right
  again by the time the runner sees that sets the task aside, with what that kfk said; the try is not counted, and
  `kfk run <id>` goes on at it. Moving the file away puts every setting at its default,
  `node_flags` and `agent_flags` included.
- **Any editor will do, and the file may be a link.** An editor that saves by renaming (vim and nvim, as they come)
  leaves no file for a moment, and then one with nothing in it. A kfk that finds no file, or one it cannot
  understand, looks again for a moment (a tenth of a second in all) before it believes that, so it reads the file
  as it was saved, and `kfk config` writes its change into that file rather than into a file that names only its
  one setting. What stays so for longer is as above: no file sets nothing, and a broken one is its error. A
  `settings.json` that is a link (to a copy kept with your dotfiles) is read and written where it leads, and stays
  a link; kfk writes that file by making a new one beside it, so its directory must be one kfk may write in for
  `kfk config` (the error names that directory). Read only, it is read all the same. A link that leads nowhere is an error like a broken file
  (`<path>/settings.json: it is a link to <target> that leads nowhere. Put it right, ...`), never a file that sets
  nothing.
- **Upgrading: the settings move by themselves.** The first time this kfk opens a data home of an earlier version
  (the installer does it), what was set in the database is carried into `settings.json`, once; the old rows stay.
  If a file is already there, what it names stands and the rows fill in the rest. A row that is no setting of this
  kfk, or that does not fit the kind of its setting, is left behind and named in the event log (`kfk diwan`); a
  row that held no value (NULL) is left behind without a line. One thing is left to you: a diwan or a web view
  that was started before the upgrade keeps reading the old place until it is restarted, with
  `kfk diwan stop && kfk diwan start` and `kfk web stop && kfk web start`.
- **`kfk up` asks where to start when it has no directory to start in**: on the first start, when `--dir` names
  something that is not there or is not a directory, and when the saved default is not there any more. It offers,
  by number, what there is (the default, the directory you are in, making the missing directory where one can be
  made), and the path of another directory can be typed instead. `--dir` takes a full path, `~/...` (kfk reads
  the `~` itself too), or a path from the current directory such as `.`, `./app` or `../other`; the last form is
  refused when the current directory has been removed. The directory the fleet starts in is saved as the default
  (`project_dir`), and a plain `kfk up` then starts there without a question. `kfk up` does not move a node that
  is up, and says so where one stands in another directory
  (`note - cos is up and stays in the directory it was started in; ...`); such a node is started in the new
  default the next time it is started, by you (`kfk down`, then `kfk up`; `kfk swap`) or by diwan (a move to
  another account, a restart after its session ended). `kfk config project_dir <path>` stores the path made
  absolute, with a note when it is not a directory.
- **Changed for scripts: `kfk up` no longer takes the current directory by itself.** A first `kfk up` without
  `--dir` used to start in the current directory without a word. Now it asks, and reads the answer from its
  standard input, whatever that is. With nothing to read (a scheduled job, `</dev/null`, a pipe that has ended) it
  starts nothing and fails with what to do:
  `no answer: there is nothing to read one from. Say where to start: kfk up --dir <path>`. With a pipe or a file
  there, a line of it is taken as the answer (`echo 1 | kfk up` starts in the current directory). A script that
  starts kfk should pass `--dir`, and `</dev/null` where its standard input is not meant for kfk.
- **Changed for scripts: `kfk config <key>` fails for a key that is not a setting**, with exit status 1 and
  `unknown setting "<key>" (kfk config lists them)`. It used to print an empty line and succeed.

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
