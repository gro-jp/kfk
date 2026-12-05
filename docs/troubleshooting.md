# Troubleshooting

Start here:

```sh
kfk status          # nodes, queues, agents, anything waiting on you
kfk diwan           # is diwan running; its last actions
kfk task show <id>  # why a task failed
```

Logs are in `<data home>/log/`: `diwan.log`, `web.log`, `pg.log`, `T<n>.log` (the runner of task T-<n>) and
`exec-M<n>.log` (a `kfk exec`).

## Starting

**`kfk: command not found`**
The installer put the binary in `~/.local/bin`. Add it to your `PATH`.

**`kfk up` says cos is waiting for the owner**
Claude Code is showing a dialog: folder trust, or the first-use warning for bypass-permissions mode. Run
`kfk attach`, answer it, detach with `Ctrl-b d`. This happens once per folder.

**`tmux could not start cos`**
Is `tmux` installed and can it start a server? Try `tmux new -d -s test && tmux kill-session -t test`.

**`cannot start claude`**
Claude Code is not on the `PATH` kfk sees. Either fix `PATH` or `export KFK_CLAUDE=/full/path/to/claude`.

**cos keeps restarting**
`kfk diwan` shows the restarts; `kfk attach` shows the node's screen and its exit line. diwan gives up after three
restarts in an hour. The usual causes are an account that needs a new sign-in (`kfk check`) and a session that can
no longer be resumed (`kfk down && kfk up --fresh`).

**kfk uses the wrong data home**
`kfk status` prints `data: <path>` on its first line. The order is `$KFK_HOME`, then `~/.config/kfk/home`, then
`~/.kfk`. Run `./install.sh --home <path>` to change what is recorded.

## Tasks

**`T7 lacks a spec, a definition of done or a check command`**
All three are required before a task can run: `kfk task set 7 spec=... dod=... check='...'`.

**A task failed**
`kfk task show 7` prints the tail of the failing check and the agent's last words. Open
`http://127.0.0.1:7878/task/7` for the full transcript of each attempt. Usually the spec left something out or the
check tests something the spec did not ask for. Fix it, then `kfk run 7`.

**A task is `blocked`: "no account has headroom"**
Every account is at its limit. The message carries the earliest reset. Then `kfk run 7`, or `kfk task reopen 7`
and `kfk exec <stream>`. To make runners wait instead of blocking: `kfk config capacity_wait_s 14400`.

**A task is `blocked`: "kfk could not run it"**
The message says why: most often the `claude` binary was not found, or `git worktree add` failed (the branch
`kfk/T7` is checked out somewhere else, or the `base` does not exist).

**An agent was "killed at its 1200s limit"**
The check still ran on what it left. If the task is honestly bigger, split it, or raise its limit:
`kfk task set 7 timeout=2400`.

**The check passes by hand but fails under kfk**
The check runs with `bash -c` in the task's worktree (`<data home>/wt/T7`; `kfk task show T-7` names it), not in your checkout, and with a clean
shell. Use paths relative to the repository root; do not rely on files that are not committed (a local
virtualenv, `node_modules`, a `.env`). Reproduce it exactly:

```sh
cd ~/.kfk/wt/T7 && bash -c "$(kfk task show 7 --json | jq -r .chk)"; echo "exit $?"
```

**A task stays `running` but nothing is happening**
Its runner died (a reboot, a kill). diwan requeues it within one round and stops the agent the runner left;
without diwan, `kfk status` and `kfk wait` do the same. An exec loop that is still running starts the task
again by itself.

**`kfk run` says "the runner of T-7 died without a verdict"**
The process that runs the task ended before it had said how the task went (it was killed, or it crashed). The
task is back in the queue and the attempt is not counted. The reason, if there is one, is in the log the message
names. Run it again.

**An attempt's note says "left running: ..."**
The agent started something and did not end it, and it was still there after the verdict: `postgres (4711)` is the
program and its process id. kfk says so and leaves it alone, since it may be something other agents use. Look at
it (`ps -p 4711 -o pid,etime,command`) and end it if it was forgotten. Not everything is listed: macOS does not
show the environment of its own programs, so a shell script left behind is not found (`ps -axo pid,ppid,etime,command
| awk '$2 == 1'` lists what is nobody's child).

**An attempt is `lost` with "process group 4711 was asked to stop and is still there"**
Its runner died, and what it left could only be asked to stop: its leader had ended, so it is known by its process
group alone, and kfk does not end a process on that. Look at it (`ps -g 4711 -o pid,etime,command`) and end it
(`kill -9 -- -4711`) if it is the agent's. `kfk task pause --stop` says the same in its answer when it meets one.

**A task says "waiting: an earlier attempt of this task is still running"**
The task was put back by hand (reopened, failed, blocked) while its agent was at work, and then run again; or
its runner died and what it left is being stopped at this moment. One attempt at a time runs on a task, so the
new runner waits for the earlier attempt to end. To end it now: `kfk task pause <id> --stop`, then
`kfk task resume <id>`.

**A task is `blocked` with "kfk could not run it: ..."**
The attempt could not do its work: the worktree could not be made or the agent could not be started (the reason
follows, for example the Claude Code binary is not found), or the attempt's own process ended without a verdict:
it was killed or asked to stop from outside by something other than a pause, it could not write to the store, or
the kfk that is installed is older than the one that was running the task. The message names the file with what
that process had to say for itself, `<data home>/runs/<run>/kfk.log`; the run is marked `error`. When the cause
is gone: `kfk task reopen <id>`.

**A task is `blocked` with "its runner died 3 times without a verdict"**
The process that runs the task could not stay alive (not the agent: the runner). `kfk exec` gave up starting it
again. The reason is in the log the message names, `<data home>/log/T<n>.log`. When it is fixed: `kfk run <id>`,
or `kfk task reopen <id>` and `kfk exec` again.

**A ticket's page in the web view lists a `late-verdict`**
A runner gave its verdict on a task that was no longer its own (the task had been requeued, paused and stopped,
dropped or given to another runner meanwhile). The verdict was not applied. Nothing to do.

**"kfk could not start its own `kfk _exec ...` in the background"**
The short step that starts an exec loop or a runner ended before it had said what it started (it was killed, or
could not write its log under `<data home>/log/`). Look whether one did start (`ps ax | grep "kfk _"`) before
running the command again: a second loop on the same ticket does no harm, it joins the first.

**`kfk exec` says a child is "waiting on a dependency that did not finish"**
The task it depends on failed or is blocked. Fix that one first.

**A task says "waiting: git has not finished making the worktree ...", "... is not a whole worktree" or "... is not a worktree that git has made", or is `blocked` with that**
The task's worktree is there, and is not whole: git is not done with it, or some of its administrative files are
missing. Either a git is still at work on it, for a task that was stopped and resumed or whose runner died while the
worktree was being made: then the task goes on by itself when git has finished, and you do nothing. Or that git was
killed and left the worktree half-made, or something else is in its place: then nothing will finish it, and after
`worktree_wait_s` (ten minutes) the task is set `blocked`.

`kfk task new-worktree <id>` gives the task another worktree, with a branch of its own (`<data home>/wt/T7-2`,
`kfk/T7-2`), and `kfk task reopen <id>` lets the next attempt work there. Where the work of an earlier attempt is still
there (on its branch, or, where that is gone, in its worktree), the command makes the branch at once, at that work: so
commit what you want kept **before** you run it, as what is committed there afterwards is in neither the new branch nor
what is based on it. Otherwise (no attempt worked, or nothing of its work is left) the next attempt makes the branch, at
the task's `base` as it is then. The command says which, and what else the old worktree is on. A runner that
still waits goes on in the new one by itself (one that was started by v0.0.10 or before does not: `kfk task reopen
<id>` takes the task from it). Nothing is moved or removed: work that was not committed in the old one is not in the
new one, and is still there to be copied or compared (`diff -r`). Open tasks of the same repository whose `base` was the
old branch get the new one, unless they have begun on work of their own: those keep the old one. The command names both
kinds, and, among those that get the new one, those that have a branch of their own already (that branch is worked on as
it is); anything else that
names the old branch (a check, a spec) still means the old one. When you integrate, take the branch that the task's
result names.

The command refuses a worktree that is whole, and a task whose attempt is running. A worktree that is whole and whose
index is damaged (`git status` in it: "bad signature") is mended by hand: remove that index and run `git reset`.

**A task is `blocked`: "... has the administrative files of another worktree" or "... is a worktree of another repository than the task names now"**
The directory is a copy of another worktree, or another task's that was moved there, so that work in it would go to that
one's index and branch; or the task's `repo` was changed after its worktree was made. kfk does not put an agent in it.
`kfk task new-worktree <id>`, then `kfk task reopen <id>`.

**A repository was moved, and its tasks say "... is not a whole worktree"**
Their worktrees still name the place where it was. You can move it back; or point them at the new one with `git -C
<repo> worktree repair <worktree>` (only for worktrees of that repository: for a copy of another worktree, that command
takes the other one's records over); or give the tasks new worktrees, as above.

**Do not use `git worktree prune` or `git worktree add -f` for any of these.** Prune forgets every worktree of the
repository that is out of reach at that moment (on a volume that is not mounted, or of a data home that was moved), with
its index and its detached commits.

**`git worktree` commands fail in a repository with "failed to read ... commondir", for every task**
A `git worktree add` was killed in its first moment and left an empty file among its administrative files, which stops
git in that whole repository. The message names the directory (`.git/worktrees/T101`). When no git is at work in the
repository and that directory's `commondir` is empty, move it out of `.git/worktrees/` by hand.

**A task is `blocked`: "the task's repository is not there", "git could not be run", "is in a git repository ..." or "is not a git repository now, and the task has a worktree whose repository has gone"**
kfk could not decide where the task's agent should work, and did not let it work in the wrong place. The
repository the task names is not at that path now (a volume that is not mounted); or `git` is not on the `PATH`
of the process that ran the task; or git refuses the repository, with the reason in the message (its owner is
another user and it is not in `safe.directory`, or it is damaged; the message names the `.git` by which kfk took
the directory to be in a repository, which may be a stray one above a directory that was meant to be plain); or
the task names a bare repository, which has no files to work on; or a repository inside another one is damaged,
and git passes over it for the outer one; or the task has a worktree already, whose repository has gone, and the
directory the task names is no repository now. Before this was checked, such a task ran in an empty directory, on the repository's own
files, or in the wrong repository. When the cause is gone: `kfk task reopen <id>`.

**`git worktree add failed`**
What git said follows (not what it advises: that is about its own records, and can cost other worktrees); all of it is in
`<data home>/log/T<n>.worktree.log`. kfk has tried for some seconds, as several that are made at once in one repository
can fail over one another. Where the message names a command, that helps: `kfk task new-worktree <id>` for a worktree of
that name that git still has on record though its directory is gone, or a branch that is checked out somewhere else; `kfk
task set <id> base=...` for a base that is not there. Where it names none, the cause is mostly elsewhere: a filter
(git-lfs) or a hook of the repository's that fails, a full disk, the file described above. (`kfk task new-worktree` is
there for what only another branch name mends: a branch in the middle of a rebase elsewhere, or a broken one.) A branch from an earlier task with the same
id (after you deleted the data home but not the branches) is worked on as it is; delete the leftover `kfk/T<n>` if you do
not want that. A `post-checkout` hook that fails is no failure here once everything is in place.

## Accounts

**`kfk auth`: "no token found in the transcript"**
The sign-in did not finish, or the terminal was resized while it ran. Run it again in a normal-width window and do
not resize.

**`kfk auth`: "the server rejected this token"**
The token was cut or belongs to an account that cannot use it. Sign in again.

**`kfk auth`: "passed over slot(s) N"**
Slot N holds no account here, and a token in the Keychain all the same: another data home put it there (the
Keychain is one for all of them), or a data home that was deleted left it. kfk does not write over it by itself
and took the next free slot. If nothing uses that token any more, `kfk auth N` puts an account there.

**`kfk auth`: "every slot from 0 to 99 is in use"**
All hundred slots hold an account, or a token without one (those are named in the line before). Name the slot
this account is to take: `kfk auth <slot>` replaces what is there, an account or a kept token. `kfk rm <slot>`
empties a slot that holds an account.

**`slot N did not read back what was written (Keychain locked?)`**
Unlock the login keychain (`security unlock-keychain`) and repeat. Over SSH the keychain is usually locked.

**An account has the wrong label (a mistyped email)**
`kfk label <slot> <email>` gives it the right one. No new sign-in is needed; the token and the usage windows stay.
If it says "the Keychain could not be asked for the entry of slot N" or "the Keychain entry of slot N did not
take the label", the Keychain is locked (over SSH it usually is) and nothing was changed: unlock the login keychain
(`security unlock-keychain`) and repeat. "The token of slot N is not the one that was there before" means that
`kfk auth N` or `kfk rm N` ran at the same moment: look at `kfk accounts`, and give the label again if it is still
wanted.

**`NO TOKEN` in `kfk accounts`**
The Keychain entry is gone. `kfk auth <slot>`.

**Usage shows `?` or looks old**
kfk only learns usage when the account is used. `kfk check` refreshes every account with one small call each.

**A node did not move off a full account**
diwan needs another account under 80% (15 points below `node_max_util`), and moves a node at most three times an
hour. `kfk swap <seat> <slot>` moves it by hand.

## Web

**"the web interface did not start"**
The address is in use. `kfk config web_addr 127.0.0.1:7900`, then `kfk web start`. The reason is in
`<data home>/log/web.log`.

**A transcript page says the file is "neither on disk nor in the log archive"**
Claude Code deleted the file before it was archived. Set up the archive ([Log archive](logs.md)) so this cannot
happen again.

## Log archive

**`cannot run initdb`**
PostgreSQL's tools are not found. `kfk config pg_bin <directory that contains initdb>`.

**`PostgreSQL did not start`**
Read `<data home>/log/pg.log`. Common causes: the data home path is too long for a Unix socket (keep it under
about 90 characters), or a server from a previous run is still shutting down.

## Starting over

```sh
kfk down --force && kfk web stop && kfk logs stop
```

Your tasks, runs and history are the directory printed by `kfk status` as `data:`. Moving that directory away
gives you an empty kfk; tokens stay in the Keychain (`kfk rm <slot>` removes them). Task branches (`kfk/T*`) and
worktrees stay in your repositories until you delete them.
