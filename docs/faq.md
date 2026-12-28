# FAQ

### What does the name mean?

*kun fayakoon* (كن فيكون) is Arabic for "be, and it is". You say what should exist; the fleet makes it so. *diwan*
(ديوان) means "register", and the office that keeps one: the layer that tracks every node and the account it runs
on.

### Do I need several Claude accounts?

No. With none added, kfk runs everything on the login Claude Code already has, and that is how to try it. Further
accounts are an option, for accounts that are yours alone; what kfk does with them is in [Accounts](accounts.md).
Whether you may use several accounts in that way is decided by the terms that apply to them, not by kfk, and a
provider can suspend or close an account that is used against its terms.

### Why does `kfk auth` ask for the account's email?

Because nothing will say it. A token from `claude setup-token` may be used for requests and for nothing else: asked
for the profile of its account, the server answers 403, and the sign-in itself prints the token alone. A tool can
only learn the email by running the whole sign-in itself, with wider rights, in place of `claude`; kfk leaves the
sign-in to Claude Code, and holds no more than the token it is given. So it asks once, when an account is added
(`--label <email>` answers in advance). When a slot is signed in again (`kfk auth <slot>`), the label it holds is on
offer and Enter keeps it. A label that was typed wrong is changed without a sign-in: `kfk label <slot> <email>`.

### Does it work with an API key instead of a subscription login?

For agents, beside a login. `kfk auth --api-key` keeps a key of the Claude Console, and `kfk on <slot> --usd <dollars>`
lets agents run on it when no subscription has room, up to that amount by an estimate: see [An API
key](accounts.md#an-api-key). cos and the orchestrators run on a subscription only, so a fleet needs one. An
`ANTHROPIC_API_KEY` in your shell is not used: kfk removes it from the environment of the sessions it starts.

### Does it run on Linux or Windows?

Not yet. Two things are macOS-specific: the token vault (the Keychain, through the `security` tool) and the way
`kfk auth` records the sign-in (BSD `script`). The rest is portable Rust, tmux and git. A Linux vault (for example
the Secret Service) is the main missing piece; contributions are welcome. Windows would need WSL.

### Why tmux?

cos and the orchestrators are interactive Claude Code sessions. tmux gives each a real terminal that survives your
window closing, that you can look into (`kfk attach`), and that diwan can read and restart without any LLM.

### Why are agents separate processes instead of Claude Code's own subagents?

So that four things are decided outside the session that asked for the work: which account each one runs on, which
model and effort it gets (the task's class says where it starts, and each failed check moves it one rung up),
whether its result counts (the check), and what it cost. A subagent started inside a session inherits that
session's account and is judged by that session.

### How is this different from just asking Claude Code to do the whole thing?

For a small change, it is not, and you should just ask. kfk is for work that is wider than one context: many
independent changes, in parallel, over hours or days, where you want each piece verified and the cost visible.

### How long can it run?

The design goal is days. Tasks, attempts and decisions are in SQLite, so nothing depends on a session's memory;
nodes are restarted and resumed; agents are requeued if their runner dies. Set `capacity_wait_s` so tasks wait for
usage windows to reset instead of blocking. What is not there yet: nothing brings the fleet back after a reboot
except you running `kfk up`.

### What happens when a session's context fills up?

It does not get that far. Once the context of cos or an orchestrator has reached `node_fresh` (450k tokens; 120k
for a model that takes 200k), or the session has run for a day, kfk asks the node for a short hand-off and starts
it with a new session, which picks the work up from `kfk brief`. That is safe because the state a node needs is in
kfk, not in its conversation. Compaction in the middle of a turn (`cos_compact`, `orch_compact`: 650k tokens) is
only the brake behind that, for a turn that grows past everything in one go. A conversation that waits for an hour
is compacted by Claude Code before its next call, to a short summary, and goes on. See [Sessions](sessions.md).
An agent has room for 500k tokens (`agent_compact`): one that fills them has a task that is too large, and
`kfk report` counts those.

### Why did my task use a cheaper model than I expected?

The class decides: `mech` starts at haiku, `impl` at sonnet. It escalates by itself when the check fails. Pin a
task with `--model` and `--effort`, raise its class, or change the ladder
([Configuration](configuration.md#models)).

### Can agents talk to each other, or ask me something?

No. An agent has one task and no one to ask. If it cannot finish, it stops and says why in a few lines, the check
fails, and the orchestrator reads why. Questions for you come only from cos.

### Is my code sent anywhere new?

kfk makes no network requests of its own, unless you turn on its notices to a Slack webhook
([Notices](diwan.md#notices)) or run `kfk land --github`, which asks GitHub which branches and pull requests are there. The Claude Code sessions it starts behave as they would if you ran them
yourself. The one call kfk makes through Claude Code for itself, to ask an account how full it is, sends a one-line
prompt and nothing of your code. See [Security](security.md).

### Does kfk spend tokens of its own?

A few. Before it places cos or an orchestrator, kfk asks each account how it stands for the node's model, with one
small request: about 400 input tokens on that model. When a node starts or moves, each account is asked about the
node's model family unless it answered less than `probe_fresh_s` (10 minutes) ago. While nodes run, diwan asks the
account each node runs on every `probe_fresh_s`, and every other account every `probe_every_s` (30 minutes), at
most 8 in a round. When a node's screen first shows a limit, it asks that node's account at once; a node at its
limit has every account asked at once, and again at most every `probe_every_s` while every account has said how it
stands and none has room (one that was not asked in time, or gave no answer, is asked again sooner).
A request on fable is the only way to see fable's own window, which can be full while the weekly window has room.
`kfk config probe_every_s 0` stops diwan from asking idle accounts by itself; a node that starts or moves still
has every account asked, and so does a node at its limit once (again when a limit first shows on its screen, and
every `probe_fresh_s` while an account has not said how it stands).
See [how usage is learned](accounts.md#how-usage-is-learned).

### Can I use it without cos?

Yes. `kfk task add`, `kfk run` and `kfk exec` are a complete task runner with checks, retries, worktrees and
account choice. cos and orchestrators are a layer on top that writes the tasks for you.

### Can I change what cos or the orchestrators do?

Edit `roles/cos.md`, `roles/orch.md` or `roles/agent.md`, rebuild and reinstall. They are short on purpose.

### Where is everything stored? How do I back it up?

In the data home (default `~/.kfk`): `kfk.db` (SQLite), `runs/`, `wt/`, `log/` and `pg/`. `kfk status` prints the
path. What you set is one file, which the installer keeps in `~/.config/kfk/settings.json`; `settings.json` in the
data home is then a link to it, so a copy of the data home alone does not hold your settings: back the file up
with it. A copy that you mean to run beside the original goes by the original's file through that link until you
give it its own (`KFK_HOME=<copy> kfk config --move-to <copy>/settings.json`). See
[Architecture](architecture.md#the-data-home), [Configuration](configuration.md#where-the-file-is) and
[Log archive](logs.md#notes).

### Where are my settings? Can I edit them?

In `~/.config/kfk/settings.json`, where the installer keeps them (`kfk config` says where the file is; without the
installer it is `settings.json` in the data home), and yes. The file names only what you set; every other key is
at kfk's default, which is why it is short. `kfk config` lists every key and writes the file for you; an editor does as
well. A file kfk cannot understand is an error, never a silent return to the defaults. See
[Configuration](configuration.md).

### Why does `kfk up` ask where to start?

Because it has no directory to start in and does not guess: a fleet that starts in the wrong directory works in
the wrong repository. It asks on the first start, and again only when the directory it was given or has saved is
not there. `kfk up --dir <path>` says it in advance. See [Getting started](getting-started.md#3-start-the-fleet).

### How do I uninstall?

```sh
kfk down --stop --all     # nodes, agents, loops, diwan, the web view and the PostgreSQL of the archive
for s in $(seq 0 9); do kfk rm $s --yes 2>/dev/null; done     # Keychain entries of the slots you used
rm ~/.local/bin/kfk
rm -r ~/.config/kfk       # the record of the data home, and the settings file the installer keeps there
rm -rf ~/.kfk                                                  # your data home: this deletes all history
```

A settings file that you leave in `~/.config/kfk` is taken by the next install as the settings of its new data
home only when the record beside it (`~/.config/kfk/home`) is gone, which makes it a first install. With the
record there the installer leaves the file, and names the command that takes it
(`kfk config --move-to ~/.config/kfk/settings.json`) for a data home that has set nothing or the same. Where
the installer has set the PostgreSQL directory in the new data home, it says that `kfk config pg_bin --unset`
comes first. One that you kept elsewhere with `kfk config --move-to` stays where it is; `kfk config` says
where, before you remove the data home.

Task branches (`kfk/T*`) and worktrees remain in your repositories; remove them with git. (While you use kfk,
`kfk tidy --yes` has git remove the worktrees of closed tasks, and `kfk config tidy on` makes that daily.)

### The coordination share in `kfk report` is high. Is that bad?

On a handful of tiny tasks, yes, and expected: starting cos and an orchestrator costs a fixed amount, and small
tasks do not amortise it. Watch it on real streams. If it stays high: give cos larger goals, let streams have more
tasks per orchestrator, use a cheaper model for orchestrators (`orch_model`), and keep the role prompts
short.
