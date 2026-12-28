# Tasks and checks

Orchestrators write tasks for you, but you can write them yourself, and knowing what makes a good one helps you
judge what the fleet does. The quality of the check decides the quality of the delivery.

## Adding a task

```sh
kfk task add "<title>" \
  --spec  "<what and why: files, interfaces, constraints>" \
  --dod   "<the observable end state>" \
  --check '<a shell command; exit 0 = done>' \
  [--tests "<test cases, in words>"] [--eval "<what the result is judged on>"] \
  [--class mech|impl|hard|deep] [--repo <path>] [--base <branch>] \
  [--parent <ticket>] [--kind goal|milestone|task|sub] [--owner <orchestrator>] [--dep <id>]... \
  [--model <m>] [--effort <e>] [--timeout <seconds>] [--max-attempts <n>]
```

It prints the new ticket's label, for example `T-12`. Labels are accepted everywhere, however they are typed:
`T-12`, `T12` or `12`.

Every option has a letter as well, as `kfk task add -h` shows: `-s, --spec`, `-d, --dod`, `-c, --check`,
`-t, --tests`, `-E, --eval`, `-C, --class`, `-r, --repo`, `-b, --base`, `-p, --parent`, `-k, --kind`, `-o, --owner`,
`-D, --dep`, `-m, --model`, `-e, --effort`, `-T, --timeout` and `-a, --max-attempts`.

What kind of ticket it is follows from where it goes. Under a goal (`--parent G-1`) it is a milestone, under a
milestone a task, under a task a sub task (`T-12.1`). On its own it is a task; `--kind goal` makes a goal.

`--spec` and `--dod` take text, `-` to read standard input, or `@file` to read a file:

```sh
kfk task add "rate limiter" --spec @docs/rate-limiter-brief.md --dod "..." --check 'cargo test -p api limiter'
git diff main | kfk task add "review fixes" --spec - --dod "..." --check '...'
```

A ticket inherits `owner` and `repo` from the one it is under unless it sets them.

## Writing the spec

The agent starts with no memory of anything. The spec is all it knows.

- **Name the files.** "Add `slugify(text) -> str` in `textkit/slugify.py`" beats "add a slugify helper".
- **Give the interface.** Function signatures, endpoint shapes, the error to raise.
- **Give examples.** `slugify("Hello, World!") == "hello-world"` settles more than a paragraph.
- **State the constraints.** Language version, allowed dependencies, files not to touch.
- **Say how to run the tests** if it is not obvious from the repository.

Keep one task to one independently verifiable change. If you write "and" between two unrelated things, make two
tasks.

## Writing the check

A check is a shell command run with `bash -c` in the task's worktree. Exit status 0 means done; any other means not
done, and the next attempt climbs the ladder, with two exceptions that a check can use on purpose:

- **75, "not yet"**: the agent's work is done, and what the check waits for outside (a build or a service elsewhere)
  has not settled. kfk runs the check again every `check_retry_s` (two minutes), without an agent and without holding
  an agent's place, for up to `check_wait_s` (an hour): until it says 0 (done), 69 (below) or anything else (an
  ordinary failure, whose output the next attempt sees). If it still says 75 then, the task is set `blocked`,
  uncounted, with no dearer model: `kfk run` goes on, on the same rung (`kfk task reopen` starts from the first).
- **69, "what it needs is not there"**: a tool, a licence or a login is missing (git exits 69 while Xcode's licence
  is not accepted), or what comes next is not an agent's to decide; never for a request that failed, which is 75 or
  an ordinary failure. The task is set `blocked` at once, uncounted, with `set aside:` and the check's last lines,
  and no dearer model is tried. It is then the orchestrator's that owns it: to mend and reopen, or to ask about.
  A check does not put a task under "Needs you", whatever it prints: only a node, or you, do that, with
  `kfk task block <task> --result "needs owner: ..."`.

Write checks to test the worktree only: a check never pushes, merges or waits. Where it depends on something outside
that settles by itself (a build elsewhere, a service starting), it looks once and says 75, and kfk asks again. Until
kfk lands a milestone's branch itself, landing (push, PR, merge) is the owner's: the orchestrator integrates the
tasks' branches as the milestone's spec says, does not push them, and puts the branch on record with
`kfk task branch M-3 feat/invoices`. So a milestone's check looks for no push, pull request or merge either: those come
after it, and a check that waits for them keeps finished work open.

What is on record is the branch and the commit it was at, one branch in each repository the milestone's work is in
(`--repo <dir>` for another than its own). `kfk task show M-3` says so, and whether the branch has moved since; said
again, the command puts the branch on record as it is then. As notes it names the tasks whose commits the branch does
not hold (after a rebase or a squash, or where the work was done another way, nothing is missing), the tasks that left
commits in a repository without a branch on record, and a branch with nothing on it. Reviews, tasks under a dropped
ticket, and what a task left that was split and done in its parts are not asked for. `kfk task show M-3` and
`kfk brief` also name the tasks that were done after the branch was put on record: their work may not be on it yet.
Nothing is pushed.

`kfk task add` and `kfk task set` say on stderr what looks wrong with a task's check (`--watch`, a merge that deletes
the branch, `false`, a placeholder, what bash cannot parse); they refuse nothing.

Good checks:

```sh
--check 'cargo test -p billing invoice_rounding'
--check 'npm test -- --run src/auth && npx tsc --noEmit'
--check 'test -f docs/api.md && grep -q "## Rate limits" docs/api.md'
--check './scripts/e2e.sh checkout'
```

Rules of thumb:

- **It fails now and passes after.** Run it before you add the task. A check that already passes proves nothing.
- **It tests the outcome, not the effort.** "A file exists" is weak; "the test that exercises it passes" is strong.
- **It is specific.** Run the tests for this change, plus whatever must not regress.
- **It is self-contained.** It gets no input and cannot ask anything. It has 15 minutes (`check_timeout_s`) each
  time it runs.
  It runs after the agent has ended, and can use what the agent left running (a database it brought up for the
  tests). kfk does not stop what an attempt leaves running; it says so on the attempt (`left running: ...`).
  Tell the agent in the spec to stop what it starts, or have the check do it.
- **It does not depend on the agent's goodwill.** If the agent could pass it by deleting a test, add
  `git diff --stat main -- tests/ | grep -q .` or pin the test file's existence.

The check sees three extra environment variables: `KFK_TASK` (the task's number; `kfk/T$KFK_TASK` is its branch, unless
it was given another worktree: the check runs in the worktree, so `HEAD` is always the right one), `KFK_DIR` (the directory it runs in) and, when it runs as part of an attempt, `KFK_ATTEMPT` (the
attempt's mark, by which kfk finds what the attempt left running; the check that `kfk task done` runs has none).
What its caller holds for Claude is not handed on to it: the account's token is taken out of its environment, and
so are an `ANTHROPIC_API_KEY` or `ANTHROPIC_AUTH_TOKEN` and every `CLAUDE_CODE_*` variable of whoever started the
work (your shell, or an orchestrator's session). So a tool that the check runs does not use your key unasked. It
is not a wall: other variables are inherited as they are, and a check runs as you ([Security](security.md)). A
check whose tests need a key of their own has to get it another way (a file it reads, a secrets tool it calls).

Checks are not for "looks right". If you cannot write a command for a goal, the goal is not ready: narrow it.

## Choosing the class

| Class | Use it for | Starts at |
| --- | --- | --- |
| `mech` | Renames, config, moving code, boilerplate | haiku / low |
| `impl` | A well-specified change. The default. | sonnet / medium |
| `hard` | Changes across modules, tricky debugging | opus / high |
| `deep` | Design-level work, an unknown root cause | fable / high |

Pick the cheapest class that can pass. A failed check escalates by itself, so starting low costs one cheap attempt
at worst, while starting high costs every time.

## Dependencies

Tasks that touch the same files should run in order:

```sh
kfk task add "schema: add invoices.currency" --parent M-3 --check '...'             # T-4
kfk task add "API: accept currency"          --parent M-3 --dep T-4 --check '...'   # T-5
kfk task add "UI: currency picker"           --parent M-3 --dep T-5 --check '...'   # T-6
kfk task add "docs: currency"                --parent M-3 --check '...'             # T-7, runs alongside T-4
```

`kfk exec M-3` starts every task whose dependencies are done, up to `max_agents` at a time. A task whose
dependency failed stays `todo` and is reported as waiting. A dependency set on a milestone, or on a goal, holds
back every task beneath it.

Each task has its own branch. A task that depends on another does **not** automatically start from the other's
branch: set `--base kfk/T4` on T-5 if it needs T-4's commits. (The branch that a task's result names is the one its
work is on: `kfk/T4-2` after `kfk task new-worktree T-4`.)

## Splitting a task

A task that proves too large is split into sub tasks:

```sh
kfk task add "UI: the picker component" --parent T-6 --check '...'   # T-6.1
kfk task add "UI: wire it into the form" --parent T-6 --dep T-6.1 --check '...'   # T-6.2
kfk exec T-6        # or kfk exec M-3: either runs the sub tasks
```

From then on agents run the sub tasks, each on a branch of its own (`kfk/T6.1`), and never T-6 itself. When they
are done, integrate them and close the task with `kfk task done T-6`, which runs T-6's own check. A task that an
agent is running right now cannot be split; a failed or blocked one goes back to `todo` when it is.

## Running

```sh
kfk run 12            # one task, in the foreground, until it settles
kfk run 12 --detach   # in the background; then: kfk wait 12
kfk exec M-3          # every todo task under milestone M-3, in dependency order, in parallel
kfk exec M-3 --jobs 2 # at most two runners at once for this milestone, a check that waits included
kfk exec M-3 --detach
```

`-d` is `--detach`, and `-j` is `--jobs`. `kfk exec` runs the tasks that are `todo`. One that is `blocked` or
`failed` is left as it is: `kfk run <id>` runs it, or `kfk task reopen <id>` makes it `todo` again for the next
`kfk exec`.

`kfk exec` prints one summary when everything has settled:

```
id   status  tries  last model     weighted  result
T-4  done    1      haiku/low      19k       branch kfk/T4, check passed on attempt 1 (haiku/low, slot 2)
T-5  done    2      opus/high      61k       branch kfk/T5, check passed on attempt 2 (opus/high, slot 0)
T-6  failed  3      fable/high     212k      check still failing after 3 attempts
T-7  done    1      sonnet/medium  22k       branch kfk/T7, check passed on attempt 1 (sonnet/medium, slot 2)
M-3: 3/4 done, 1 failed, 0 blocked | 314k weighted tokens
```

Exit status: 0 when every task that counts is done, 3 otherwise. What counts is what `kfk exec` runs, and what an
agent is on. A cancelled task does not count, and neither does a task left open under a ticket that was closed
above it (with `kfk task done --force`, or dropped), nor anything under a dropped ticket. Such a task is listed
with `closed above` after its status, and the last line says how many there are:

```
M-3: 3/3 done, 0 failed, 0 blocked, 2 under a closed ticket and not counted | 314k weighted tokens | all of it done: integrate, then kfk task branch M-3 <branch> --repo /code/app and kfk task done M-3
```

Runs are detached from your terminal and from the orchestrator that started them. They survive a closed window, a
restarted node (a move to another account, a crash) and `kfk down --nodes`: the loop, its runners and their agents go
on. (`kfk down` with `--stop` or `--finish` takes them down too, in order, and `kfk up` starts the loop again:
[Taking the fleet down](shutdown.md).) The command that waited for them ends with the node; `kfk exec` on the same ticket again joins the work that
is going on, waits for it and ends with the summary. It also waits for a task that a `kfk run` elsewhere has in
hand, rather than end with that task still running.

## Pausing

```sh
kfk task pause M-3            # hold the milestone and everything under it
kfk task resume M-3           # let it go on
```

Nothing under a paused ticket starts. If agents are already at work there, `kfk task pause` lists them and asks
which you want: `--stop` (`-s`) ends them now and does not count their attempts, `--finish` (`-F`) lets them finish
the attempts they are on. A `kfk exec` in progress waits for paused work and carries on when it is resumed, so there
is nothing to restart. `kfk run` on a paused task is refused and says which ticket holds it.

## When a task fails

```sh
kfk task show 6
```

shows the brief, every attempt, the tail of the last failing check and the agent's last words. Then one of:

```sh
kfk task set 6 spec=@better-spec.md          # fix the brief
kfk task set 6 class=hard                    # start higher
kfk task set 6 check='cargo test -p ui currency_picker -- --test-threads=1'
kfk task cancel 6 && kfk task add ...        # split it
```

and then run it again:

```sh
kfk task reopen 6 && kfk exec M-3            # exec runs what is todo under M-3; done, failed and blocked are left
kfk run 6                                    # or just this one
```

Either way the attempt count starts again from the first rung. The worktree is kept, so the next agent starts
from what the last one left. (A worktree that `kfk tidy` has removed since, because its task was closed, is made
again from the task's branch: everything that was committed is there.)

## Reviews

A check decides whether a task is done. Where an orchestrator also plans a review of a piece of work (a task whose
agent reads it and says what must change), kfk's instructions bound the rounds:

- one piece of work gets at most two full reviews;
- a review after those only checks that the findings before it were mended, and reads nothing else again;
- when changes are asked a third time there is no further round: the orchestrator asks cos (`M-<m> ask: ...`), and
  what happens next is yours to decide (accept it with a follow-up for what is left, cut the scope, or one more
  round), unless you have told cos how to settle such cases.

A model that reviews finds something more each time, so rounds without a limit do not end: on one fleet they took
three quarters of what the agents spent in a week. The bound is in the role prompts
([`roles/orch.md`](../roles/orch.md), [`roles/cos.md`](../roles/cos.md)), which a node reads when it starts.

kfk counts the rounds of the reviews that say what they read:

```sh
kfk task add "review of the importer" --parent M-3 --reviews T-12 --class hard \
  --spec "..." --dod "..." --check 'bash review-in-form.sh'     # 0: it approves; 69: it asks for changes
```

A round of review is a verdict: an attempt of a review that ended with the word of its check. A review whose check
says 69 is set `blocked` at once with `changes asked` and the check's last lines, uncounted and with no dearer
model: that is its verdict, and its orchestrator's to act on. A review that is opened again after the mend
(`kfk task reopen`) and run once more gives one more verdict: one more round, as a new review would be.

As a review is added or opened again, kfk says on stderr where the work stands, once that matters: that this one
only checks the findings before it, when the work has its two full reviews (had, or added and still to run); and
that there is no further round, once changes were asked three times. It refuses nothing: what happens then is
decided by cos or by you, and may be one more round. `kfk task show` says of a review what it reads, of a ticket
by which tasks it is reviewed, and of both how many rounds there were and in how many of them changes were asked.
`kfk report` says what the reviews of the period took, the piece of work with the most rounds, and the pieces that
were sent back three times or more. A review that does not say what it reads is not counted.

A review that asked for changes stays `blocked` when the work is mended and reviewed again: the new review is a new
ticket, and nothing closes the old one. It is its orchestrator's to settle, and its role page says how: once the
work was mended and a review after the mend has approved, or once what was decided above the orchestrator settles
the work (it was accepted as it is, or cut), the old one is spent, and `kfk task cancel` drops it with its verdict
kept on record. Left alone such tickets pile up: they count as blocked work, their worktrees are kept from
`kfk tidy` ([Tidying](diwan.md#tidying)), and `kfk task done` on their milestone is refused while they are there.
On one fleet about 150 tickets that their own check had set aside with 69 lay blocked under one orchestrator, 120
of them under a single milestone; some hundred were reviews that had asked for changes.

So `kfk brief` reminds an orchestrator at the start of a session of the tickets that their own check set aside
with 69 (a review that asked for changes, a check that said that what it needs is not there) and that were neither
changed nor noted for two days: how many, which lies longest, and the first twenty by name. A ticket that waits
for an answer from above the orchestrator is not settled by it: a note on the ticket says so, and keeps it out of
the reminder for two days. A review that an earlier kfk set aside (before v0.0.24) names no work, and its result
reads as that of a check that said 69: it is settled as a review all the same, and
`kfk task set T-<n> reviews=<the work>` links it, so that `kfk task show` gives the rounds of the work. kfk
cancels none of them by itself: whether a review is spent is a judgement about the work.

## Finishing a stream

```sh
kfk task branch M-3 feat/currency      # the branch it was integrated on, where there is one
kfk task done M-3 --result "branch feat/currency: invoices in any currency"
```

`--result` (`-r`) is kept on the ticket as what was delivered. kfk first runs M-3's own check, in its repository. If
the check fails, the stream stays open and the command exits 3 with the tail of the output. `--force` (`-f`) only
overrides the guard against open children; it does not skip the
check. What is still open beneath a ticket closed this way stays as it is, and is nobody's work any more:
`kfk exec` on a ticket above no longer runs it, and it no longer counts. Not in the summary of `kfk exec`, not
when a ticket above is closed with `kfk task done`, not for the lane of the tickets above it in the web view, and
not as open work that keeps its orchestrator up. What an agent is still on counts until it has ended. To have the
rest done after all: `kfk run <task>`, `kfk exec <the closed ticket>`, or `kfk task reopen` the closed ticket.

Other endings:

```sh
kfk task fail 3 --result "the upstream API does not expose currency"
kfk task block 3 --result "needs owner: USD only, or multi-currency?"   # shows under "Needs you"
kfk task cancel 3
kfk task reopen 3
kfk task note 3 "decided: store amounts in minor units"                # a decision, kept with the task
```

What a ticket asked you is its result while it is blocked. Once you have answered and it is reopened (or closed
without a new result), the question is taken off the ticket and kept among its notes (`it had asked: ...`), so
that a ticket that is to do does not look as if it still waited for you. Any other result stays as it is.

## Landing

`kfk land` lists the finished work that is not in the main branch of its repository yet:

```text
/code/app -> acme/app (main as fetched 3h ago)
  ready      M-12  feat/currency at 3f2a91c, 4 commits | Invoices in any currency
  held       M-15  feat/tax at 88aa010, 9 commits | Tax per line
             3 commits on it that none of its tasks made: 1a2b3c4 try, 5d6e7f8 try again, 9a8b7c6 notes
  not yet    M-16  feat/export at 77bb020, 2 commits | Export as CSV
             its own check has not passed: kfk task done M-16
  in main    M-9, M-11
no branch on record, and work that is not in the main branch: 1
  M-21  Search (o2)
             kfk task branch M-21 feat/search --repo /code/app
not looked at: 14 milestones without a branch on record, finished before kfk noted where tasks begin (kfk land --all)
kfk sends nothing: the push, the pull request and the merge are yours.
```

- **ready**: the milestone is done, and its branch holds commits that the main branch does not have. Its tasks made all of
  them, as far as the logs of the branches say, and nothing its tasks left is missing.
- **held**: it is done too, and something is for you to look at first. Most often that is work nobody meant to send. A
  task's branch begins at what was checked out at the time (unless the task names a `base`), and more comes with a merge
  or a rebase. So kfk asks of every commit on which branch it was made, by the logs git keeps, and names those that none
  of the milestone's tasks made: unpushed ones of yours, or the work of another milestone that does not land on the same
  branch itself. It looks for what a squash brought as well. What also holds a milestone: the work of a task that is
  neither on its branch nor in the main one, a failed or blocked ticket beneath it, and a question git could not answer.
- **not yet**: the milestone is open, paused or dropped, a task beneath it was done after it was closed, or its check was
  run again and refused it.
- **no remote**: the repository has no `origin`.
- **in main**: nothing of it is left to land. A squash merge or a rebase counts as well: what is asked is whether merging
  the commit would change anything, or would have at some time since.

What is judged is the commit on record. Where the branch has moved since, or is gone, that is said beside it, and so are
conflicts with the main branch and a pre-push hook that a push would run. The main branch is the one `origin` had when
you fetched last, so `git fetch` first where that is long ago; a milestone that starts from another branch of `origin`
(its `base`) lands there. The milestones at the end have no branch on record; where a milestone's result names a branch
that is there, the command holds it. Those that were finished before kfk noted at which commit the branch of a task
begins are only counted, and `kfk land --all` lists them too, which takes minutes where there are many. Of these a good
part may have landed: work that was changed on its way into the main branch looks like work that never got there. `kfk
land M-12` says the same of one milestone, with its commits and who wrote them. With `--json` the states are `ready`,
`held`, `in-review`, `not-yet`, `no-remote` and `in-main`; the milestones without a record are under `unrecorded`, the number of
those that were not looked at is `older`, and what git could not be asked about is under `unasked`.

**Look at the commits before you push all the same.** Git keeps no record of where a line came from, so some things
cannot be seen:

- What you commit yourself on the branch that is on record counts as the milestone's: it cannot be told from what its
  orchestrator does there. The same goes for a branch that a task's result names, while an agent worked on the task.
- What was copied into a commit by hand, under a new subject, is that commit's: a file of yours that an agent added to
  its own work, say.
- The log of a branch goes with the branch. Else git keeps it for 90 days, and for 30 what is no longer on the branch.
  After that the commits are nobody's and hold the milestone. Where the branch of a task is gone and commits were made on
  the branch on record itself, that holds it as well, since one of them can be a squash of what is gone; where another
  task made the squash, it is only said that the branch is gone.
- Work that landed and was taken back in the main branch counts as landed. Work that was squashed onto another branch,
  and changed there before that was merged into the main one, does not; nor does a squash that came to the main branch
  after 500 other commits that changed each of its files.
- In a partial clone (`git clone --filter`) git fetches the files it lacks from `origin` to answer. Without a network the
  rows it cannot answer are held.

### What GitHub has of it

`kfk land --github` asks GitHub as well, about what is ready or held. Say first as whom, by the owner of the
repositories; a repository that is to stay out is named by itself ([Configuration](configuration.md#landing)):

```text
$ kfk config land_as 'acme=me acme/secret=no'
$ kfk land --github
/code/app -> acme/app (main as fetched 3h ago), sent as me
             main has moved on GitHub since it was fetched here: git -C /code/app fetch origin
  ready      M-12  feat/currency at 3f2a91c, 4 commits | Invoices in any currency
             GitHub: the branch is not there yet
  held       M-15  feat/tax at 88aa010, 9 commits | Tax per line
             GitHub: pull request 41 was closed without a merge: https://github.com/acme/app/pull/41
  in review  M-17  feat/rounding at 5c1d2e3, 1 commit | Round half to even
             GitHub: pull request 43 waits for your merge: https://github.com/acme/app/pull/43
  in main    M-9, M-11
```

- **ready** stays what has no pull request, where the branch is not there, or is at the commit on record or at that of
  another milestone on the same branch.
- **in review**: a pull request into the right branch is open and has the commit on record.
- **in main** is also what was merged with a pull request, its own or that of a milestone it went in with, before you
  fetch. That settles commits that none of the milestone's tasks made. It does not settle what is missing: where the work
  of a task is not on the branch, or a ticket beneath the milestone failed, it stays held, with the merge beside it.
- **held** is, besides what is held already, a milestone whose pull request was closed, is open into another branch or
  does not have the commit on record; whose branch is there at another commit; or whose branch is the main one there. What
  holds one milestone holds those that its work is on.
- A repository says why nothing could be sent there: it was renamed or archived, the login may not push or does not see
  it, it is what a repository that `land_as` keeps out is called now, or it is public and is named there only by its
  owner. A public repository is to be named by itself. So does one whose `origin` is fetched from one repository and
  pushed to another, as with a fork, or pushed to several.

kfk asks through [`gh`](https://cli.github.com), only with questions that change nothing, and sends nothing. Where GitHub
cannot be asked, the repository or the row says why.

## Listing

```sh
kfk task                        # the open tickets
kfk task ls --kind milestone    # milestones only (what a stream was)
kfk task ls --parent M-3        # what is directly under M-3
kfk task ls --owner o1 --open
kfk task ls --status failed
kfk task ls --json | jq '.[] | select(.attempts > 1) | .title'
kfk task show 6 --json
```

The letters of these options: `-k, --kind`, `-p, --parent`, `-o, --owner`, `-O, --open`, `-s, --status`,
`-j, --json` and `-n, --limit` (`kfk task ls -Oo o1` is the fourth line).

## Where the work stands

`kfk status` says in two lines where the open milestones stand and why the tasks that are to do beneath them have
not begun; `kfk report` says which milestones, who owns them, and which has stood still the longest:

```
open milestones: 9 | 3 at work | 1 waiting for another ticket | 4 finished beneath and not closed | 1 not cut into tasks yet
tasks to do beneath them: 6 | 2 can start, and a loop is there to start them | 4 wait for a ticket that is at work
```

No model reads the tickets for this. It is the rule by which a loop starts tasks ([Running](#running)), asked of
every open milestone at once: a milestone is open until it is done or cancelled. It stands in the first of these
ways that holds:

| A milestone is | when |
|---|---|
| at work | an agent is on a task beneath it |
| paused | it is paused, or a ticket over it is (and, further down this list, where all that is to do beneath it is paused) |
| with a task that can start | a task beneath it is to do, whole, and waits for nothing |
| blocked or failed itself | its own status says so: what it waits for is in its result |
| not cut into tasks yet | nothing is beneath it, and neither it nor a ticket over it waits for another: it is its orchestrator's to cut |
| waiting for another ticket | what is to do beneath it waits for a ticket that is to do or at work, under it or elsewhere; or nothing is beneath it yet, and it (or a ticket over it) waits for such a ticket: its turn has not come |
| with only blocked or failed work left | what is open beneath it is blocked or failed, or waits behind such a ticket (as does a milestone with nothing beneath it yet): its orchestrator's to mend, or to ask about |
| finished beneath and not closed | every ticket beneath it is closed, or waits only to be closed itself: it waits for its orchestrator, or for what its notes say (a merge, a date, an answer) |

A task that is to do has not begun for the first of these reasons that holds: it is paused (or a ticket over it
is); it has no spec, no definition of done or no check; it can start, and then either a loop is there to start it
(`kfk exec` runs for the milestone, a ticket over it, or the task it is a part of) or none is, and `kfk report`
names the milestones where that is so; or it waits for a ticket, and then for the worst of those it waits for: one
that is blocked, failed, cancelled or gone (as things are it never begins), one that is to do, one that is at work.
Its own dependencies count and those of every ticket over it, as for a loop. A fleet that is held (`kfk down`) is
not looked at here: `kfk status` says that in a line of its own.
