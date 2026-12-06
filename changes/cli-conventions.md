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
