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

- **75, "not yet"**: the agent's work is done, and what the check waits for outside (CI, a merge queue) has not
  settled. kfk runs the check again every `check_retry_s` (two minutes), without an agent and without holding an
  agent's place, for up to `check_wait_s` (an hour): until it says 0 (done), 69 (below) or anything else (an
  ordinary failure, whose output the next attempt sees). If it still says 75 then, the task is set `blocked`,
  uncounted, with no dearer model: `kfk run` goes on, on the same rung (`kfk task reopen` starts from the first).
- **69, "what it needs is not there"**: a tool, a licence or a login is missing (git exits 69 while Xcode's licence
  is not accepted), or what comes next is the owner's to decide (a PR someone closed, or a merged one that does
  not hold the branch's head). The task is set `blocked` at once with `needs owner:` and the check's last lines,
  uncounted.

Write implementation checks to test the worktree only. Pushing and landing belong to one landing task of their own (a
`mech` task with `--dep` on the work and `--base` the branch that holds all of it), whose agent pushes and opens the
PR once. Its check does not read the PR's CI: GitHub judges. It asks for the PR of its current branch (one GraphQL
request, which costs one point of the hourly budget) and whether that PR holds the worktree's head: as its head, or
behind commits someone added on top (GitHub's Update branch with a merge commit, a reviewer's commit), which one
REST compare decides; a PR someone rebased does not, and goes to the owner. It prints on its last line what the
landing agent is to do, and the agent's spec is to run the check first and do only that. As written (`M=open`) it
is done when the PR is open, holds the head and does not conflict: for a milestone that delivers an open PR.

```sh
kfk task add "land M-3" --parent M-3 --class mech --dep T-12 --base kfk/T12 \
  --spec "run the check first, and do only what its last line says, also when it exits 75; run it again after \
each step, and stop once its last line asks nothing more of you. Never force-push or rebase, never merge other \
than with gh pr merge --auto, never --admin; if gh refuses a step, say so and stop." \
  --dod "its PR is open" --check "$(cat <<'CHECK'
M=open  # a promised merge: M=merge
command -v gh >/dev/null || { echo "no gh on PATH"; exit 69; }
H=$(git rev-parse HEAD) || { echo "not in a git worktree"; exit 69; }
r=$(GH_DEBUG=0 gh pr view --json url,state,headRefOid,mergeable,mergeStateStatus,autoMergeRequest,baseRefName -q '
  "\(.state) \(.headRefOid) \(.mergeable) \(.mergeStateStatus) \(if .autoMergeRequest then "auto" else "manual" end) \(.url) into \(.baseRefName)"' 2>&1)
rc=$?; printf '%s\nthis branch is at %s\n' "$r" "$H"; s=${r%% *}; o=${r#* }; o=${o%% *}; rest=${r#* * }
at=$o; [ $rc = 0 ] && { [ "$o" = "$H" ] ||
  [ "$(GH_DEBUG=0 gh api "repos/{owner}/{repo}/compare/$H...$o" -q .status 2>/dev/null)" = ahead ]; } && at=here
case "$rc:$M:$s $at $rest" in
  (0:*:"MERGED here "*) echo "merged, holding this branch's head"; exit 0 ;;
  (0:*:"OPEN here CONFLICTING "*) echo "it conflicts with its base: merge the base in (never rebase), push"; exit 1 ;;
  (0:*:"OPEN here UNKNOWN "*) echo "GitHub has not said yet whether it can merge"; exit 75 ;;
  (0:open:"OPEN here "*) echo "open, holding this branch's head"; exit 0 ;;
  (0:merge:"OPEN here "*" BEHIND "*) echo "behind its base, which must be up to date: merge the base in, push"; exit 1 ;;
  (0:merge:"OPEN here "*" manual "*) echo "auto-merge is off: gh pr merge --auto (the repository's merge method)"; exit 75 ;;
  (0:merge:"OPEN here "*) echo "auto-merge is on: GitHub merges it once the base branch's requirements pass"; exit 75 ;;
  (0:*:OPEN*) git merge-base --is-ancestor "$o" HEAD 2>/dev/null && { echo "not pushed yet: push it"; exit 1; }
    echo "open at a head that does not hold this branch's: someone rewrote it"; exit 75 ;;
  (0:*:"CLOSED here "*) echo "someone closed it unmerged: the owner decides"; exit 69 ;;
  (0:*:CLOSED*|*"no pull requests found"*) echo "no PR of this work yet: push this branch and open one"; exit 1 ;;
  (0:*:MERGED*) echo "a merged PR that does not hold this branch's head: the owner says"; exit 69 ;;
  (*"not on any branch"*) echo "the worktree is off its branch (a rebase left open?)"; exit 1 ;;
  (4:*|*"HTTP 401"*|*"not accessible"*|*SAML*|*"no git remotes"*|*"none of the git remotes"*|*"Could not resolve to a"*)
    echo "gh cannot use it: the owner"; exit 69 ;;
  (*) echo "gh could not be asked just now"; exit 75 ;;
esac
CHECK
)"
```

For a promised merge: `M=merge` on the check's first line and `--dod "its PR is merged"`. The check then has the
agent enable auto-merge, and waits: GitHub merges once what the base branch requires (checks, reviews) has passed,
and at once if that already holds; checks it does not require hold nothing back. So promise a merge only where the
base branch requires its checks. Where it also requires branches to be up to date, the check has the agent merge
the base in when the PR falls behind. A PR that a required check or review holds back stays open: the check waits
its hour, and the task comes back to the orchestrator. Keep 69 for what needs the owner: no `gh`; no worktree; no
login, a login GitHub refuses (`HTTP 401`), one without access to the repository, or one that SAML blocks; no
GitHub remote; a PR that someone closed; a merged PR that does not hold the branch's head (an older PR of the same
branch name). Never use it for a request that failed: a network error during an hour of polling would set the task
aside for the owner.

`kfk task add` and `kfk task set` say on stderr what looks wrong
with a check (`--watch`, a merge that deletes the branch, `false`, a placeholder, what bash cannot parse); they refuse
nothing.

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
kfk exec M-3          # every open task under milestone M-3, in dependency order, in parallel
kfk exec M-3 --jobs 2 # at most two runners at once for this milestone, a check that waits included
kfk exec M-3 --detach
```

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
M-3: 3/3 done, 0 failed, 0 blocked, 2 under a closed ticket and not counted | 314k weighted tokens | all of it done: integrate, then kfk task done M-3
```

Runs are detached from your terminal and from the orchestrator that started them. They survive a closed window, a
restarted node (an account rotation, a crash) and `kfk down --force`: the loop, its runners and their agents go
on. The command that waited for them ends with the node; `kfk exec` on the same ticket again joins the work that
is going on, waits for it and ends with the summary. It also waits for a task that a `kfk run` elsewhere has in
hand, rather than end with that task still running.

## Pausing

```sh
kfk task pause M-3            # hold the milestone and everything under it
kfk task resume M-3           # let it go on
```

Nothing under a paused ticket starts. If agents are already at work there, `kfk task pause` lists them and asks
which you want: `--stop` ends them now and does not count their attempts, `--finish` lets them finish the attempts
they are on. A `kfk exec` in progress waits for paused work and carries on when it is resumed, so there is nothing
to restart. `kfk run` on a paused task is refused and says which ticket holds it.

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
kfk task reopen 6 && kfk exec 3              # exec runs the children that are todo; done ones are left alone
kfk run 6                                    # or just this one
```

Either way the attempt count starts again from the first rung. The worktree is kept, so the next agent starts
from what the last one left.

## Finishing a stream

```sh
kfk task done 3 --result "PR #482"
```

kfk first runs stream 3's own check, in its repository. If the check fails, the stream stays open and the command
exits 3 with the tail of the output. `--force` only overrides the guard against open children; it does not skip the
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

## Listing

```sh
kfk task                        # open tasks
kfk task ls --streams           # streams only
kfk task ls --parent 3          # one stream's children
kfk task ls --owner o1 --open
kfk task ls --status failed
kfk task ls --json | jq '.[] | select(.attempts > 1) | .title'
kfk task show 6 --json
```
