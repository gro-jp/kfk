# Configuration

Settings live in one file. The installer keeps it in your config directory, `~/.config/kfk/settings.json`
(`$XDG_CONFIG_HOME/kfk/settings.json` where that is set), and leaves a link to it in the data home: `settings.json`
there, which is where every kfk looks ([Where the file is](#where-the-file-is)). `kfk config` reads and writes the
file, and it can be edited by hand.

The file names only what you set. Every key it does not name is at the default that is built into kfk, so a default
that a later release improves reaches an install that never set that key. With nothing set the file is `{}`.

```json
{
  "project_dir": "/Users/you/code/app",
  "max_agents": 4
}
```

```sh
kfk config                       # every key and its value, the default beside one you changed; then the file
kfk config max_agents            # one value
kfk config max_agents 4          # set it: the file then names the key
kfk config max_agents --unset    # or -u: take it out of the file; it is at its default again
```

```
$ kfk config max_agents 4
max_agents = 4
$ kfk config max_agents --unset
max_agents = 8 (the default)
```

The web view has a page of the sizes, limits, waits and intervals (every setting that is a number but `pg_port`),
with what each does, when a change of it applies and what it is at ([Settings](web.md#settings-settings)). As kfk
is installed it shows them, and changing one is done here. After `kfk config web_settings on` the page sets them
too, each within limits of its own ([Changing a number from the page](web.md#changing-a-number-from-the-page)).
Such a change is an event of the kind `config`, which the [History](web.md#history-history) page lists;
`kfk config` and a change in the file leave none. (The kind `settings` is another thing: a settings file that
could not be read, or a setting of an earlier version that was not carried over.)

The list of `kfk config` says the default beside each key you changed, in words where the default is no text at
all, marks a key that the file names at its default, and ends with the path of the file:

```
key                value
...
project_dir        /Users/you/code/app                 (empty by default)
...
max_agents         4                                   (default 8)
...
timeout_s          1200                                (set; the default too)
...

settings file: /Users/you/.config/kfk/settings.json, through the link /Users/you/.kfk/settings.json (it names what was set; everything else is at its default)
```

### Where the file is

Each data home has one settings file, and a kfk reads no other: `settings.json` in its data home, which is the file
itself or a link to it. Several settings are facts of one data home (the default directory, the tmux session, the
web address), so a file that every data home on the machine read, the throwaway ones included, would be wrong for
all but one of them.

The installer keeps the file of the data home it installs for in the config directory, beside the record of where
that data home is. `kfk config --move-to` does the same for any file you name:

```sh
kfk config --move-to ~/.config/kfk/settings.json    # what the installer does
kfk config --move-to ~/.kfk/settings.json           # back into the data home: the link goes
kfk config --move-to ~/dotfiles/kfk/settings.json   # or where you keep such files, from the data home
```

The file is written at the new place, and a link then takes its place in the data home in one step, so the kfk
processes that are running go on reading it, and what is set from then on is written where the file now is. A
file that is at the new place when kfk looks is not written over. A data home that has set nothing takes it as
its settings, which is how a new data home gets what you had set before; one whose settings are the same takes
it too; one that has set something else is told, and nothing is moved.

A link that is in the data home already, to another file, is left as it is, the installer's too: kfk cannot tell
who made it. `kfk config --move-to` then moves nothing, says where the file is, and exits with status 1. To move
a file that is kept elsewhere, bring it home first (the second command above), then move it (the third). What
you name is the file: a directory is refused, and so is a link that leads back to the data home's own file,
because the file would become a link to itself. A link that leads nowhere is refused as well, and so is a second
name of the data home's own file beside it (a hard link), which kfk cannot tell from the file itself.

A data home that the installer did not make (one that `KFK_HOME` alone names, a throwaway one) has its file in
itself until you move it. A copy of a data home is another matter: it holds the link and not the file, so the
copy reads and writes the settings of the data home it was copied from. Give a copy its own file before anything
else: `KFK_HOME=<copy> kfk config --move-to <copy>/settings.json`.

Do not lead two data homes to one file: both fleets would start in the same directory and tmux session, and
nothing makes two that write the file at the same moment take turns. The installer keeps to that, at every run:

- It moves the file of the data home it installs for into the config directory, when nothing is there.
- It takes a file that is in the config directory already only at a first install: no data home is on record,
  and no kfk has used the data home it installs for. That is how a new machine comes by what you had set before.
- Everywhere else it leaves a file there that this data home does not go by, and says so: the record does not
  say which data home goes by the file. That holds for a second data home, for one that is installed for again
  after it was removed, for a data home whose link you moved away to start from the defaults, and for one whose
  file you brought back into the data home. `kfk config --move-to ~/.config/kfk/settings.json` takes the file
  when that is what you want, for a data home that has set nothing or the same. Where the installer names that
  command and has set the PostgreSQL directory (`pg_bin`) in the data home, it says so, and that
  `kfk config pg_bin --unset` comes first where nothing else is set there.
- It leaves a link in the data home that leads to another file, and a link in the config directory that leads to
  the data home's own file.

So to keep the file in the data home across upgrades, bring it home (the second command above) and leave the
file that stays behind in the config directory where it is. It is no longer read, and while something is there
the installer moves nothing. With nothing there, the next install moves the file into the config directory
again.

A link there to the data home's own file serves as well, and shows the settings where you would look for them.
Put one in the place of the file only when no data home goes by that file any more: the last line of
`kfk config`, asked in each data home, names the file it goes by. A link that is written over a file which a
data home still goes by takes away the only copy of its settings.

## When a change applies

Most settings are read when they are used, so a change applies to the next agent, the next diwan round or the next
node start, whether it was made with `kfk config`, in the file or on the Settings page. Two settings ask for more:

- `web_addr` is read when the web view starts, so the web view is restarted: `kfk web stop && kfk web start`.
- `tmux_session` is changed while the fleet is down:

  ```sh
  kfk down
  kfk config tmux_session kfk-work
  kfk up
  ```

  kfk finds its nodes by the name this setting has at that moment. Changed under a fleet that is running, the
  nodes go on in the session of the old name and kfk does not find them there: `kfk status` says `fleet: down` and
  shows them as `unknown`, diwan looks after none of them, and `kfk down` and `kfk up` change nothing. Give the
  setting its old name again, and kfk finds the fleet ([Troubleshooting](troubleshooting.md#settings)).

## What a value may be

What a setting takes is told from its default: a number, `on` or `off`, or text.

| Kind | Which settings | With `kfk config` | In the file |
| --- | --- | --- | --- |
| A number | Those whose default is a number: `max_agents`, `timeout_s`, `pg_port`, ... | `4` | `4`, or `"4"` |
| On or off | `agent_background`, `agent_mcp`, `notify`, `orch_workflows`, `tidy`, `web_shell`, `web_actions`, `web_settings` | `on`, `off` | `"on"`, `"off"`, or `true`, `false` |
| Text | All others: models, ladders, flags, paths, `web_addr`, `tmux_session` | any text | text in quotes |

A value of another kind is refused, and the file stays as it was:

```
$ kfk config max_agents four
kfk: max_agents must be a number, and "four" is not
```

So is a key that kfk does not have, whether it is set, unset or only read: `kfk config max_agent` answers
`kfk: unknown setting "max_agent" (kfk config lists them)` and exits with status 1. A setting that was renamed
since is refused under its old name, with the name it has now
(`kfk: unknown setting "mizan_every": it is called diwan_every now`); a settings file that still names it the old
way is read, and the next write of the file names it the new way. kfk never writes a file that it would refuse to
read. A value that begins with a dash goes after `--`, as in the `agent_flags` example
[below](#flags-passed-to-claude-code).

A setting that came with a later kfk is a key that an earlier one does not have. After an upgrade that matters for
what is still running as the earlier kfk: restart the keeper and the web view, as the upgrade asks anyway. A loop
of `kfk exec` goes on as the installed kfk by itself (from v0.0.28); one that an earlier kfk started cannot read a
file with such a key, and starts nothing until it is ended and started again
([Troubleshooting](troubleshooting.md#tasks)). A task that was at work at the upgrade is run by the earlier kfk
until it has its verdict: where it has an attempt still to begin, it waits for the file, and keeps its loop from
going on as the installed kfk, until its runner is ended (the same entry says how).

A number has one spelling, however it is given: `kfk config timeout_s 1e3` answers `timeout_s = 1000`, `92.50` is
kept as `92.5` and `-0` as `0`, never with an exponent, and every later read gives that same text. Whole numbers
are exact up to 2^53 (9007199254740992); a larger one is kept as the nearest number kfk can hold and written as
the shortest digits that read back as that number, filled up with zeros (`18446744073709551615` becomes
`18446744073709552000`, in quotes as well). A number of more than about fifteen digits that you write bare into
the file may be read as its neighbour (`0.9590883267870819` as `0.959088326787082`); in quotes it is read as the
nearest number kfk can hold, which keeps every digit of that one. kfk itself writes in quotes a number that would
not come back as it was written.

## Editing the file by hand

Any editor will do. The file is one JSON object: every key in double quotes, a comma between two entries and none
after the last, no comments. kfk looks at the file each time it reads a setting, so there is nothing to reload, and
a fleet that is running sees the change as described [above](#when-a-change-applies).

`kfk config <key> <value>`, `kfk config <key> --unset` and a press on the Settings page of the web view write the
file whole: one key per line, in the order `kfk config` lists them, a number as a number (the rare long one in
quotes, as above) and on or off as `"on"` or `"off"`. The layout you gave the file is not kept.

An editor that writes the file in place, and a `>` in a shell, leave it empty or half written for a moment. An
editor that saves by renaming (vim and nvim do, as they come) takes the file away and writes a new one, so for a
moment there is no file, and then one with nothing in it. Both are fine: a kfk that finds no file, or one it cannot
understand, looks again for a moment (a tenth of a second in all) before it believes that, and so reads the file
as you saved it, and `kfk config` writes your change into it rather than into a file of its own. A file that is
still not whole after that is not taken for one that sets nothing: a command stops with the error
[below](#when-kfk-cannot-understand-the-file) and can be run again, and a fleet that is running goes on as
described there until the file is whole. To stay out of that moment altogether, write a copy and move it into
place (`mv settings.json.new settings.json`), which is what kfk does. Where `settings.json` is a link (below), kfk
does that beside the file the link leads to, and so should you: a copy moved onto the link takes the link's place,
and what you write into the file it led to no longer reaches kfk.

The file may be a link, to a copy you keep with your other dotfiles for example. kfk reads the file the link leads
to, and writes into that file (`kfk config`, `kfk up` when it saves the directory it starts in, and a number set on
the Settings page): the link stays as it is, so an edit made through either name reaches the other. kfk writes that
file as it writes its own, by making a new one in the same directory, so the directory must be one kfk may write in.
Where it is not (a directory that is read only), what is set is read as usual, and `kfk config` fails, as does a
press on the Settings page. So does the first open of a data home that an earlier version of kfk used and in which
something was set, which writes that into the file once. The error names the file the link leads to and its
directory:

```
kfk: /Users/you/.kfk/settings.json cannot be written: it is a link to /Users/you/dotfiles/kfk/settings.json, which is written by making a new file in /Users/you/dotfiles/kfk: Permission denied (os error 13)
```

A link that leads nowhere, because the file it led to was moved or deleted, is an error like a file kfk cannot
understand, and is never taken for no file. The error names the link's own target, which may be a link that leads
nowhere in its turn:

```
kfk: /Users/you/.kfk/settings.json: it is a link to /Users/you/dotfiles/kfk/settings.json that leads nowhere. Put it right, or move it away to start from the defaults
```

## When kfk cannot understand the file

The file is read strictly. Text that is not JSON, JSON that is not one object, a key kfk does not have, a value
of the wrong kind, a file with nothing in it and a link that leads nowhere ([above](#editing-the-file-by-hand))
are errors, and the error names the file and what is wrong with it:

```
kfk: /Users/you/.kfk/settings.json: it is not JSON (trailing comma at line 3 column 1). Put it right, or move it away to start from the defaults
kfk: /Users/you/.kfk/settings.json: unknown setting "max_agent" (kfk config lists them). Put it right, or move it away to start from the defaults
kfk: /Users/you/.kfk/settings.json: max_agents must be a number, and "four" is not. Put it right, or move it away to start from the defaults
kfk: /Users/you/.kfk/settings.json: it has nothing in it (a file that sets nothing is {}). Put it right, or move it away to start from the defaults
kfk: /Users/you/.kfk/settings.json (a link to /Users/you/.config/kfk/settings.json): unknown setting "max_agent" (kfk config lists them). Put it right, or move it away to start from the defaults
```

The last of these is what the error looks like after an install, where the file is kept in the config directory:
it names the file you wrote, and the link by which kfk reads it. To start from the defaults there, move the link
away; the file alone moved away leaves a link that leads nowhere, which is an error too. The file then stays in
the config directory, unread, and a later install leaves it there ([Where the file is](#where-the-file-is)).

A file that sets nothing is `{}`, and no file at all sets nothing either. A file that is empty, or holds only
blank lines, is neither: it is what a write that was cut short leaves behind.

kfk does not carry on with the defaults instead. The flags that sessions are started with (`node_flags`,
`agent_flags`) are settings, and a file that fell back to the defaults without a word would start sessions with
rights you had taken away.

- **A command** stops with that error and does nothing. That goes for every command that opens the data home,
  `kfk config` among them: it changes nothing in a file it cannot read. `kfk --version` and `kfk -h` still answer.
- **A fleet that is running** is not stopped, and little of it goes on. A kfk process that was already at work
  (the runner of a task, an attempt whose check waits) keeps the settings as it last read them and records one
  event of kind `settings`, which `kfk diwan` lists once the file is right again. diwan does no round: it writes
  `round failed: ...` with the error to `<data home>/log/diwan.log` and tries again a minute later, so until then
  no node is restarted or moved to another account. No attempt begins meanwhile, and `kfk exec` starts no
  runner: the kfk that would be started for it would stop on the file like any command. A runner that is to begin
  an attempt waits instead, and its task says what it waits for (`waiting: ` and the error, in its result); what
  `kfk exec` would start stays `todo`. Both go on by themselves once the file is right, and nothing is set aside
  over it while it is broken. A task is set aside over it only when the file breaks just after the task's runner
  has looked at it, so that the attempt's own kfk stops on it, and is right again by the time the runner sees
  that. The attempt is not counted, and `kfk run <id>` goes on at the same try
  ([Troubleshooting](troubleshooting.md#settings)). A node whose Claude session ends meanwhile keeps its window,
  says there that its exit cannot be put on
  record yet, and is restarted by diwan once the file is right. The pages of the web view show the error instead
  of the fleet. What to look at afterwards is in [Troubleshooting](troubleshooting.md#settings).
- **To recover**, put the file right; for text that is not JSON the error gives the line and the column. Nothing
  needs a restart, and nothing that waited is to be run again: it goes on by itself (a task that was set aside in
  the moment the file was put right, above, goes on with `kfk run <id>`). Or move the file away
  (`mv ~/.kfk/settings.json ~/.kfk/settings.json.broken`) and set again what you need. Without the file every
  setting is at its default, **the flags included**: if you had narrowed `node_flags` or `agent_flags`, sessions
  that start from then on run with `--dangerously-skip-permissions` again until you set them. The name of the tmux
  session is at its default as well: if you had set `tmux_session` and the fleet is up, set it again before
  anything else. Until then kfk looks for the fleet in a session named `kfk` and reports it as down, and `kfk up`
  changes nothing ([When a change applies](#when-a-change-applies)). Deleting `settings.json` of the
  data home under a running fleet does the same, and is no error; after an install that is the link, and deleting
  the file it leads to is an error instead.

## Coming from an earlier version

Earlier versions kept settings in the database (the table `config` of `kfk.db`), reachable only through
`kfk config`. The first time this kfk opens such a data home, whatever the command (the installer runs one), it
carries what was set there into `settings.json`. The settings need nothing from you. The one thing left to do is
to restart a diwan or a web view that was running, as the last point says.

- It happens once. The rows stay in the database, next to a mark that says they were carried over; this kfk does
  not read them again.
- If a `settings.json` is already there, what it names stands, and the rows fill in the rest.
- A row that is no setting of this kfk, or whose value does not fit the kind of its setting, is left behind and
  named in the event log, which `kfk diwan` shows:

  ```
  settings not carried over from the database: max_attempts must be a number, and "many" is not
  ```

- A row whose value is NULL, or whose name or value is not text, set nothing in the earlier kfk, which read the
  default for it. It is left behind as well, and is not named: the setting is at its default, as it was.

- A diwan or a web view that was started before the upgrade is still the earlier kfk, and keeps reading the
  database. Restart them, so that what you set from now on reaches them: `kfk diwan stop && kfk diwan start`, and
  `kfk web stop && kfk web start`. The nodes stay up through both.

## Keys

### Fleet shape

| Key | Default | Meaning |
| --- | --- | --- |
| `project_dir` | *(empty: `kfk up` asks)* | The default directory: where `kfk up` starts the fleet when it is given no `--dir` (`-d`), where nodes are started, and the default `repo` of new tasks. `kfk up` saves the directory it starts in here ([Getting started](getting-started.md#3-start-the-fleet)). `kfk config project_dir <path>` stores the path made absolute (`.` and `./app` count from where you are; `..` and a `/` at the end are taken out) and does not follow links: a link stays a link, and `kfk up` leaves it as written while it leads to the directory the fleet starts in. One written into the file by hand as `~/...` or as a path from here is written out in full by the next `kfk up`. A path that is not a directory is stored as well, with a note: `kfk: note - <path> is not a directory now; kfk up will ask where to start until it is`. A node that is up stays in the directory it was started in until it is next started, by you or by diwan; the next `kfk up` says so ([Troubleshooting](troubleshooting.md#starting)). `kfk status` shows it as `project:`. |
| `max_orchestrators` | `7` | How many orchestrators may be up at once: kfk starts them under the names `o1` up to this number. Lowering it stops none, and `kfk orch start` does not count one that is up under a higher name; `kfk status` counts every one that is up. |
| `max_agents` | `8` | How many agents may run at once, across all streams. |
| `tmux_session` | `kfk` | The name of the tmux session that holds the nodes. Change it only while the fleet is down ([When a change applies](#when-a-change-applies)). |

### Models

Model names are passed to `claude --model` as they are; use the aliases your Claude Code version accepts
(`haiku`, `sonnet`, `opus`, `fable`) or full model ids. Efforts go to `--effort`.

| Key | Default | Meaning |
| --- | --- | --- |
| `cos_model`, `cos_effort` | `fable`, `high` | cos. |
| `orch_model`, `orch_effort` | `opus`, `high` | An orchestrator started without `--model` / `--effort`. |
| `ladder_mech` | `haiku:low sonnet:medium opus:high` | Model and effort for attempts 1, 2, 3, ... of a `mech` task. The last rung repeats. |
| `ladder_impl` | `sonnet:medium opus:high fable:high` | The same for `impl`. |
| `ladder_hard` | `opus:high fable:high fable:xhigh` | The same for `hard`. |
| `ladder_deep` | `fable:high fable:max` | The same for `deep`. |

```sh
kfk config ladder_impl "sonnet:medium sonnet:high opus:high"
```

### Attempts and time

| Key | Default | Meaning |
| --- | --- | --- |
| `max_attempts` | `3` | Attempts before a task is `failed`. A task can override it. |
| `timeout_s` | `1200` | Seconds an agent may run per attempt. It is then stopped, and the check still runs on what it left. Less than 1 counts as 1. |
| `check_timeout_s` | `900` | Seconds a check may run. Past that it counts as exit 124. Less than 1 counts as 1. |
| `check_retry_s` | `120` | A check that says "not yet" (exit 75) is run again after this many seconds, without an agent. Less than 1 counts as 1. |
| `check_wait_s` | `3600` | How long a check may keep saying "not yet" after it first did; then the task is set `blocked`, uncounted. `0`: the check is not run again; less than 0 counts as 0. |

### Context size

A node's session is replaced by a new one before it grows old ([Sessions](sessions.md)).

| Key | Default | Meaning |
| --- | --- | --- |
| `node_fresh` | `450000` | The session of cos or an orchestrator is replaced once its context has reached this many tokens, or it was compacted in the middle of a turn: the node writes a hand-off (`kfk handoff`), and a new session picks the work up from `kfk brief`. kfk takes less where the session compacts sooner: at most the size at which it compacts less three tenths of that, and less 80000 at least, so that a node has room to hand over (120000 for a model that takes 200000). So the two are changed together: a later replacement needs `cos_compact` and `orch_compact` raised with it, and 450000 needs them at 643000 or more. `0`: no session is replaced for what it has grown to. |
| `node_age_h` | `24` | The session of cos or an orchestrator is replaced once it has run for this many hours, as a turn ends, however small it is. `0`: a session is kept for any time. |
| `node_compactions` | `3` | A session that was compacted this many times in one turn is replaced in the middle of that turn, without a hand-off. Compactions of earlier turns do not count. `0`: never for that; and with `node_fresh` at `0` no session is replaced for its compactions at all. |

Sessions compact their context when it reaches this many tokens. kfk gives the number to each Claude Code it starts
(`CLAUDE_CODE_AUTO_COMPACT_WINDOW`), and Claude Code compacts no later than where its model ends: a model that
takes 200000 tokens compacts there, whatever is set here. For a node this is the brake behind `node_fresh`, not
part of how it works; for an agent it is room enough that a task of the right size never gets there. A node reads
its number as it starts: after a change, `kfk fresh <seat>` gives it a session that has it. `kfk report` counts
the compactions of the nodes and of the agents ([Sessions](sessions.md#what-the-numbers-say)).

| Key | Default | Meaning |
| --- | --- | --- |
| `cos_compact` | `650000` | cos. |
| `orch_compact` | `650000` | Orchestrators. |
| `agent_compact` | `500000` | Agents. |

Up to v0.0.19 these were 200000, 200000 and 150000, and `node_fresh` 120000; up to v0.0.33 `cos_compact` and
`orch_compact` were 500000 and `node_fresh` 350000. A fleet that set none of them moves to the new numbers with
the upgrade; a value in `settings.json` stays as it is.

### Accounts and limits

| Key | Default | Meaning |
| --- | --- | --- |
| `agent_max_util` | `97` | An account at or above this percentage of a usage window that counts for the agent's model gets no new agent. The saved login, where it is the only account, is not held back by it ([No pool](accounts.md#no-pool)). It is also where work starts to go to an [API key](accounts.md#what-agents-may-spend-on-it) that you turned on: a lower number sends it there sooner. |
| `node_max_util` | `95` | A node whose account reaches this, for the node's model, is moved to another account. An account within 15 points of it is chosen for a node only when none has more room. |
| `probe_fresh_s` | `600` | An account's answer younger than this is used as it is, and the account is not asked again; the account a running node runs on is asked again once its answer is older. For a node at its limit: its account is asked at once when a limit first shows on its screen, whatever it answered before; after that, an answer that was served while the limit was on the screen, or served at `node_max_util` or above, counts until it is this old, and any other (a refusal, no answer) for a minute. ([How kfk asks](accounts.md#how-usage-is-learned).) |
| `probe_every_s` | `1800` | While a node is up, diwan asks every other account again after this many seconds; and for a node at its limit that found no place to go when every account had said how it stands, it asks every account again, and places the node again, after this many seconds (an account that was not asked in time, or gave no answer, is asked again sooner, as any is). `0`: never by itself (a question to an idle account starts its new window when the old one has reset); a node that starts or moves still has every account asked whose answer is older than `probe_fresh_s`, and so does a node at its limit, once, when a limit first shows on its screen, and every `probe_fresh_s` while an account has not said how it stands for it (it was not asked in time, or gave no answer). |
| `capacity_wait_s` | `0` | When a task finds no account (none has headroom, or the one that has refused the task's last attempt): how long it waits before it becomes `blocked`; an attempt that is refused again before it did anything does not start the time over. `0` blocks at once. For runs that last days, use hours (`14400`). A task does not wait here while an [API key](accounts.md#what-agents-may-spend-on-it) that you turned on can take it. |
| `key_run_usd` | `10` | Up to how many US dollars one agent may cost that runs on an account with an API key, by Claude Code's own estimate: a whole number (less than 1 counts as 1). Claude Code ends its session after the step that reaches it (`--max-budget-usd`), and the attempt is judged by its check, as at its time limit. As much of the amount that [the key was turned on with](accounts.md#what-agents-may-spend-on-it) is set aside for each such agent while it is at work, and the next one starts once as much is free, so this and the amount say how many run at once. Where less of the amount is left, an agent is given that only if no other is at work on the key. A change is for agents that start from then on. A smaller `--max-budget-usd` in `agent_flags` holds instead. |

### Worktrees

| Key | Default | Meaning |
| --- | --- | --- |
| `worktree_wait_s` | `600` | When a task's worktree is there and is not whole (git may still be making it): how long the task waits for it before it becomes `blocked`. `0` blocks at once. Long enough for the checkout of your largest repository on a busy machine. The time does not run while the task is paused, while an earlier attempt of it is at work, or while the machine sleeps. |

### diwan

| Key | Default | Meaning |
| --- | --- | --- |
| `diwan_every` | `30` | Seconds between rounds; less than 1 counts as 1. After a round that failed, diwan waits a minute whatever this says. |
| `orch_idle_s` | `1800` | An orchestrator with no open task for this long is stopped. |
| `notify` | `off` | `on`: diwan says to your Slack webhook when the fleet as a whole is in trouble ([Notices](diwan.md#notices)). Set it with `kfk notify slack`, which also keeps the webhook, and `kfk notify off`, which forgets it: `on` without a webhook says nothing. |
| `notice_after_s` | `180` | How long a trouble of the fleet has to last, in seconds, before diwan says it. |
| `tidy` | `off` | `on`: once a day diwan starts `kfk tidy --yes`, which has git remove the worktrees of closed tasks ([Tidying](diwan.md#tidying)). `off`: worktrees stay until you run `kfk tidy --yes` yourself, or remove them with git. |
| `tidy_after_days` | `3` | How long a task has to be closed (done or cancelled), in days, before `kfk tidy` takes its worktrees for due. Less than a day is not advised where diwan tidies: an orchestrator may still be reading the worktree of a task that has just passed. |
| `down_wait_s` | `120` | How long `kfk down` waits for a node that is in the middle of a turn to end it, in seconds, before it stops the node as it is. `0`: every node is stopped at once ([Taking the fleet down](shutdown.md)). |

### Landing

| Key | Default | Meaning |
| --- | --- | --- |
| `land_as` | *(empty)* | As which GitHub login the work of a repository is to go to GitHub, and what stays out: `owner=login`, `owner/name=login`, `owner=no` and `owner/name=no`, with a space between them. A repository goes before its owner; what is not named is not sent. |

kfk pushes nothing yet. `land_as` says beforehand who would, so that [`kfk land`](tasks-and-checks.md#landing) can show it
beside each repository, and it is the login that `kfk land --github` asks as:

```
$ kfk config land_as 'acme=me acme/secret=no'
land_as = acme=me acme/secret=no
  acme/app     sent as me
  acme/secret  stays out
```

- The login is one that `gh` is signed in to on this machine (`gh auth status` lists them). kfk names it in every
  question, so it does not matter which one `gh` is switched to, and it never switches.
- With `kfk config`, a name is refused that is no repository, or owner of one, that a ticket of this fleet names or has
  work on record in and that goes to github.com: `acme/secert=no` would keep nothing out. In the file any name stands, so
  look at `kfk land` after an edit by hand. What cannot be understood there lets nothing go, and `kfk land` says so.
- A repository that is kept out by its name stays out when it is renamed or moved to another owner: `kfk land --github`
  asks GitHub what became of `acme/secret`, and says so where the repository at hand is what that is called now. Where
  GitHub has none of that name, only what is named by itself goes. Say the new name all the same: once another repository
  is given the old one, GitHub cannot tell any more. Nor does kfk follow what moves away from an owner that is kept out as
  a whole (`acme=no`). Plain `kfk land` does not ask, and goes by the names.
- A public repository goes only where it is named by itself, `acme/site=me`. kfk learns that it is public when it asks
  GitHub, too.
- cos, an orchestrator, an agent or a session of Claude Code can keep more out, and can empty the setting. A login that
  lets more go than before is refused there, and so is naming a repository by itself or taking one off that is kept out:
  that is yours to say, in a terminal of your own. This is a bar to a slip, no wall: what runs as you can write the file.
- Where the repository's address for a push is not one of github.com, nothing goes there. A host that only your ssh
  configuration knows as GitHub counts as another one, and so does an address in an unusual form.

### Flags passed to Claude Code

| Key | Default | Meaning |
| --- | --- | --- |
| `node_flags` | `--dangerously-skip-permissions` | Extra flags for cos and orchestrators. |
| `orch_skills_list` | `1000` | The room, in characters, that Claude Code is given for the list of skills an orchestrator is shown (`SLASH_COMMAND_TOOL_CHAR_BUDGET`). The descriptions are cut to fit; every skill is still named, and an orchestrator can call it. Skills of the user and of the project may keep their descriptions, so the list can be longer than the number ([measured](#what-an-orchestrator-starts-with)). `0`: the list as Claude Code makes it. cos is not affected. |
| `orch_workflows` | `off` | `on` lets orchestrators start workflows. Off (`CLAUDE_CODE_DISABLE_WORKFLOWS=1`), an orchestrator starts no agents that kfk neither places nor counts. cos is not affected. |
| `agent_flags` | `--dangerously-skip-permissions` | Extra flags for agents. With `--settings` among them no agent can run on an [API key](accounts.md#an-api-key), as kfk hands the key over by that flag. |
| `agent_background` | `off` | `on` lets agents run commands and subagents in the background, schedule tasks and start workflows. Off (`CLAUDE_CODE_DISABLE_BACKGROUND_TASKS=1`, `CLAUDE_CODE_DISABLE_CRON=1`, `CLAUDE_CODE_DISABLE_WORKFLOWS=1`), an agent is not woken again after it has answered, and starts no agents that kfk neither places nor counts; a command that outlives Bash's time limit is stopped instead of moved to the background. Nodes are not affected. |
| `agent_mcp` | `off` | `on` gives agents the MCP servers your Claude Code is set up with. Off (`--strict-mcp-config`), an agent starts with none, or with those that `agent_flags` names (`--mcp-config <file>`). Nodes are not affected. |
| `agent_skills_list` | `1000` | The room, in characters, that Claude Code is given for the list of skills an agent is shown (`SLASH_COMMAND_TOOL_CHAR_BUDGET`). The descriptions are cut to fit; every skill is still named, and an agent can call it. Skills of the user and of the project may keep their descriptions, so the list can be longer than the number. `0`: the list as Claude Code makes it. Nodes are not affected. |
| `agent_tools` | `Bash,Read,Edit,Write,WebFetch,WebSearch,Skill` | The built-in tools an agent starts with (`--tools`), with commas between them. `default`: every tool your Claude Code has. With `agent_background` `on` it is every tool too, since the work in the background has tools of its own; and where `agent_flags` says `--tools`, those are the ones. A name your Claude Code does not know is passed over by it. Nodes are not affected. |

#### What an agent starts with

An agent does one task and ends, and whatever its session starts with is sent again with every step it takes. So
kfk starts an agent with what a task needs, and not with all that your Claude Code is set up with:

| | Setting | To give it back |
| --- | --- | --- |
| No MCP server | `agent_mcp` `off` | `kfk config agent_mcp on`, or name the servers a task needs: `kfk config agent_flags -- "--dangerously-skip-permissions --mcp-config /path/servers.json"` |
| A short list of skills (each can still be called by its name) | `agent_skills_list` `1000` | `kfk config agent_skills_list 0` |
| No work in the background, no scheduled tasks, no workflows | `agent_background` `off` | `kfk config agent_background on` |
| The built-in tools a task is done with: Bash, Read, Edit, Write, WebFetch, WebSearch and Skill | `agent_tools` | `kfk config agent_tools default`, or name the ones your tasks need beside these: `kfk config agent_tools Bash,Read,Edit,Write,WebFetch,WebSearch,Skill,NotebookEdit` |

Your `CLAUDE.md` files and your plugins' hooks are left as they are. On the fleet this was measured on (2026-12:
eight plugins, three MCP servers, 58 skills) a step of an agent carried 48,300 tokens before its task had said a
word, and 33,000 without MCP servers, the long list of skills and the work in the background; over 869 runs its
agents had called no MCP tool, and a skill five times. Each built-in tool is described to the model at every step
too: over 200 runs there, 95 of 100 tool calls were Bash, and ten of the twenty-one built-in tools were not called
once (those that message other sessions, schedule a wake-up, move to another worktree, edit notebooks). In an empty
directory a step started at 17,500 tokens with every built-in tool and at 12,200 with the seven above. On the
fleet, in the first 21 hours with all of the above (to 12:20 UTC on 2026-12-26, 434 runs), the first answer of a
run counted 15,900 tokens at the median, its task's own prompt included, and three runs of four counted less than
18,300; in the 24 hours before (498 runs), while these settings came one after the other, the median was 31,600.
Of the runs that ended, 86% passed, where 83% had in the hours before. To see what your agents start with, look
at the first line of a run's `stream.jsonl` (`"subtype":"init"`: its tools, MCP servers and skills) and at the
`usage` of its first answer.

To take the skills away altogether, leave `Skill` out of `agent_tools` (3,600 tokens less a step there; a task
whose spec asks for a skill can then not call it). WebFetch and WebSearch together are 1,000.

#### What an orchestrator starts with

An orchestrator's session lasts for hours, and what it starts with is sent again with every step too. kfk takes
from it only what the orchestrators of the fleet above did not use:

| | Setting | To give it back |
| --- | --- | --- |
| A short list of skills (each can still be called by its name) | `orch_skills_list` `1000` | `kfk config orch_skills_list 0` |
| No workflows | `orch_workflows` `off` | `kfk config orch_workflows on` |

In an empty directory there, a step of a node started at 29,000 tokens, and at 21,500 so (the list of skills is
5,400 of the difference, workflows 2,100). On the fleet itself the difference was smaller: the 34 sessions of
orchestrators that began in the first 21 hours with these settings started at 46,600 tokens at the median, where
the 24 of the 24 hours before had started at 50,400. Its list of skills came to 8,700 characters where it had
16,700, not to 1,000: the skills of its user and of its project kept their descriptions. In a month, in 61,000
tool calls, the orchestrators had called a skill nine times and no workflow. Its MCP servers, its work in the
background and its scheduled tasks are left to an orchestrator: it uses them. An orchestrator reads these settings
as it starts: after a change, `kfk fresh <seat>` gives it a session that has them.

cos is started with all that your Claude Code is set up with: you talk to it, and what you ask of it is not
kfk's to foresee.

With the defaults, sessions run tools without asking. Read [Security](security.md) before you use kfk on anything
you care about, and narrow these if you need to, for example:

```sh
kfk config agent_flags -- "--permission-mode acceptEdits --allowedTools Bash(cargo:*) Bash(git:*)"
```

`claude --help` lists the flags your version has. An agent that stops to ask for a permission nobody can grant
will run into its time limit, so make sure the flags allow what the task needs.

These flags are why a settings file that kfk cannot understand, an empty one included, is an error and is never
taken for one that sets nothing ([above](#when-kfk-cannot-understand-the-file)). A file that is moved away or
deleted is another matter: the flags are then at their defaults, so removing the file widens what sessions may do
if you had narrowed them.

### Services

| Key | Default | Meaning |
| --- | --- | --- |
| `web_addr` | `127.0.0.1:7878` | Where the web view listens. |
| `web_shell` | `on` | `off` turns off the live terminals in the web view. They are also off whenever `web_addr` is not a loopback address. |
| `web_actions` | `on` | `off` removes the pause and resume buttons from the web view. They are also absent whenever `web_addr` is not a loopback address. |
| `web_settings` | `off` | `on` gives each number on the Settings page of the web view a field (every number setting but `pg_port`), which sets it within the page's limits ([Web](web.md#changing-a-number-from-the-page)). The fields are absent whenever `web_addr` is not a loopback address. It came with a later kfk than the other two: restart the keeper and the web view, and let the tasks that were running at the upgrade finish, before you turn it on ([why](#what-a-value-may-be)). |
| `pg_bin` | *(empty: use `PATH`)* | The directory with `initdb`, `pg_ctl` and `postgres`. |
| `pg_port` | `54329` | Names the archive's Unix socket; no TCP port is opened. |
| `claude_projects` | *(empty: `~/.claude/projects`)* | Where Claude Code keeps session transcripts. |

## Environment variables

| Variable | Meaning |
| --- | --- |
| `KFK_HOME` | The data home, for this command or shell. Overrides what the installer recorded. |
| `KFK_CLAUDE` | The Claude Code binary to run. Default `claude` on `PATH`. |
| `XDG_CONFIG_HOME` | Where the installer records the data home (`$XDG_CONFIG_HOME/kfk/home`) and keeps the settings file (`$XDG_CONFIG_HOME/kfk/settings.json`). Default `~/.config`. kfk itself reads only the first of the two there: it finds the settings through the link in the data home. |
| `KFK_TOKEN_FILE` | **Tests only.** Keeps tokens in this JSON file, in clear text, instead of the Keychain. |
| `KFK_TMUX_SOCKET` | **Tests only.** Uses a separate tmux server with this socket name. |
| `KFK_GH` | The `gh` that `kfk land --github` asks GitHub through. Default `gh` on `PATH`. |

Where the data home comes from, in order: `$KFK_HOME`; the path in `~/.config/kfk/home`; `~/.kfk`.

### What kfk sets for the sessions it starts

| Variable | Set for | Value |
| --- | --- | --- |
| `CLAUDE_CODE_OAUTH_TOKEN` | Nodes and agents on a pool account | The account's token. |
| `CLAUDE_CODE_AUTO_COMPACT_WINDOW` | Nodes and agents | The compaction size above. |
| `KFK_SEAT`, `KFK_ROLE`, `KFK_ACCOUNT` | Nodes | The seat name (`cos`, `o1`), `cos` or `orch`, the account label. |
| `KFK_SLOT` | Nodes and agents | The slot number (`-1` for the saved login). |
| `KFK_MODEL` | Nodes | The model the node was started with, as the seat has it (`opus`, `fable`): with it the node's status line says what that model takes on its account. |
| `KFK_TASK` | Agents and checks | The task's number: `12` for `T-12`, `12.1` for a sub task, so `kfk/T$KFK_TASK` is its branch (`kfk/T$KFK_TASK-2` once it has been given another worktree). For a goal or a milestone, its label. |
| `KFK_DIR` | Checks | The directory the check runs in. |
| `KFK_ATTEMPT` | Agents and checks | The attempt's mark, a random value that everything the attempt starts inherits. By it kfk finds, and says, what an attempt left running. |
| `KFK_HOME` | Nodes | The data home, so `kfk` commands run by a node reach the same store. |

Sessions do not inherit `CLAUDE_CODE_*`, `ANTHROPIC_API_KEY` or `ANTHROPIC_AUTH_TOKEN` from the shell that started
kfk, nor what points git at a repository (`GIT_DIR`, `GIT_WORK_TREE`, `GIT_INDEX_FILE`, `GIT_COMMON_DIR`,
`GIT_OBJECT_DIRECTORY`). Neither does a task's check.

## Several fleets on one machine

Give each its own data home and tmux session:

```sh
export KFK_HOME=~/kfk-work
kfk config tmux_session kfk-work
kfk config web_addr 127.0.0.1:7879
kfk up --dir ~/code/work-repo
```

Each data home has its own `settings.json`: the session name, the address and the directory above land in
`~/kfk-work/settings.json`, and the other fleet does not see them (the file in the config directory is that of
the data home the installer was run for, and of no other). The session is named before the first `kfk up`
of that data home, as here: under a fleet that is running the name is not changed
([When a change applies](#when-a-change-applies)). Tokens in the Keychain are shared between the fleets (service
`kfk`, account `slot<N>`); the account pools and usage figures are per data home. Running two fleets at once is
untested: node names (`cos`, `o1`) are the same in both, and the messages between sessions are addressed by name.
