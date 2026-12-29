# Development

## Build

```sh
cargo build                  # debug: target/debug/kfk
cargo build --release        # what install.sh installs
./install.sh --yes           # build and install over the current binary, keeping your data home
```

Tested with stable Rust 1.100 on macOS. There is no build script and no code generation; the role prompts, the
web assets and kfk's mark (`docs/images/kfk.svg`) are compiled in with `include_str!`.

After installing a new binary, restart the services so they run it:

```sh
kfk diwan stop && kfk diwan start
kfk web stop && kfk web start
```

Nodes pick it up at their next start. Agents use whatever is installed when they are launched. A loop of
`kfk exec` goes on as the new binary by itself, once none of its runners is at work and the new binary has said
that it takes the loop over ([Architecture](architecture.md#processes)); so `kfk _exec <ticket> <jobs>` has to stay
what a loop is started with, `--fits` the question it is asked first, and `kfk <version> takes the loop over` the
answer. A fleet that runs from a build directory follows every build that way. The binary is replaced by a
rename, as `install.sh` does it, and never written in place.

## Test

```sh
cargo test                   # everything, including the end-to-end test (about a minute)
cargo test -p kfk-store      # one crate
tests/coverage.sh            # everything, under coverage, with the gate
tests/browser.sh             # the web pages in headless Chrome (about five minutes); needs a built kfk
tests/screenshots.sh         # the pictures of the web view in docs/images, from the demo data; needs a built kfk
```

The tests need `git`, `tmux`, `sqlite3`, `curl` and `python3` on `PATH`. None of them talks to Claude or uses a
real account.

### Four layers

1. **Unit and integration tests per crate** (`crates/*/tests/`). Pure crates are tested as functions. The store
   is tested against a temporary SQLite file. The engine is tested with a fake `claude`: a shell script the test
   writes, selected with `KFK_CLAUDE`. An attempt is a process of its own (`kfk _attempt` in the product); in
   these tests it is the test binary run again as its one test `common::attempt_process`, which `KFK_ATTEMPT_CMD`
   names, so the real thing is signalled and stopped and its lines count for the coverage gate. diwan's questions
   to the accounts (`crates/kfk-diwan/tests/warm.rs`) are asked of a fake `claude` too, one that answers by the
   token and the model it is given with what Claude Code 2.1.337 printed. The web crate renders every page against a temporary store and a fake
   `Probe`, through the router, without opening a socket.

2. **The end-to-end test** (`tests/e2e.sh`, run by `crates/kfk-cli/tests/e2e.rs`). It drives the built binary the
   way a user would: a throwaway data home, a private tmux server, a file vault instead of the Keychain,
   [`tests/fake-claude`](../tests/fake-claude) instead of Claude, and a throwaway PostgreSQL. It covers `up`,
   orchestrators on demand, `exec` with dependencies and escalation, a node's move to another account, restart
   of a dead node, idle stop, the accounts asked before a node is placed (a full account left, a pin, no answer,
   a screen that shows a limit, a move while a node runs, `kfk check -m`), the log archive, the web view, and
   `down`/`up`.

   ```sh
   KFK_BIN=target/debug/kfk bash tests/e2e.sh       # run it alone
   KFK_PG_BIN=/opt/pg/bin bash tests/e2e.sh         # where PostgreSQL's tools are, if not on PATH
   KFK_E2E_TMP=/some/dir bash tests/e2e.sh          # where its scratch directory goes (default /tmp)
   KEEP=1 bash tests/e2e.sh                         # keep the scratch directory afterwards
   ```

   Without PostgreSQL the archive checks are skipped and say so.

3. **The browser checks** (`tests/browser.sh`, with what it runs in `tests/browser/`). The page scripts (`app.js`
   and, for the terminals, `term.js` and `terms.js`, and `analytics.js`, in `crates/kfk-web/src/assets/`) run only in
   a browser, so nothing above reaches them. Five passes drive headless Chrome over its debugging protocol, with Python's standard
   library and nothing else, each against the built binary on a throwaway data home and a spare port:

   - `a11y`: for each page the demo data shows (overview, goals, board, grid, agents, nodes, one node and its
     terminal, the page of several terminals, accounts, analytics, history, settings, a ticket's page, one attempt,
     one session, the not-found page): the accessibility tree (a name for everything that can be operated), headings,
     tables, duplicate ids, text contrast in the light and the dark scheme; the language menu; the keyboard through
     the page, the tree and the drawer, with nothing covering what has the focus; that a narrow window does not
     scroll sideways, and that the tables it lays out as blocks are still tables to a screen reader; three pages
     again with the side bar collapsed; and that a part which refreshes itself leaves the keyboard where it was.
     It checks its own contrast check first. At the end it changes the data home under the pages: what moves, with
     and without reduced motion, and what a live update announces, and when.
   - `pages`: the goals tree, the drawer, pause and resume, the board, the grid, the side bar collapsed and wide
     again, a ticket's page and the fields of the Settings page, on a small data home with tickets at every level
     and in every lane.
   - `terminals`: the size a node's terminal asks for in a large window, in one that is dragged and in a small one,
     and who gets the mouse wheel. No node runs: the check stands in for the web view's end of the connection. Then
     the page of several terminals, with windows of a tmux server of its own for nodes: what is picked, laid out,
     typed, given the whole window (one and all of them), closed, lost and connected again, and what tmux says of it.
     Headless Chrome refuses the browser's own full screen, so a stand-in answers for that part.
   - `analytics`: the Analytics page with 30 days of data: that a column is as high as its number, the box beside the
     pointer, what a refresh leaves as it was, and that the labels of the axes have room at six widths, in three
     languages and with letters of twice the size.
   - `scale`: the tree and the grid with 5,000 tickets.

   ```sh
   cargo build && tests/browser.sh              # all five
   tests/browser.sh pages                       # one of them
   KFK_CHROME=/path/to/chrome tests/browser.sh  # where Chrome is, if not in the usual place
   KFK_BROWSER_TIMED=1 tests/browser.sh scale   # also fail on what takes too long (use a release build)
   KEEP=1 tests/browser.sh                      # keep the scratch directory: each pass's output, screenshots
   ```

   Without Chrome the checks are skipped and say so; CI sets `KFK_BROWSER_REQUIRED=1`, which makes that a
   failure, and keeps what a failed run left as an artifact of the workflow run. The times `scale` and
   `analytics` measure are printed, and fail the run only when asked: they say as much about the machine as about
   kfk. Chrome is the one browser that is checked. The checks change the data home they run on, so they refuse any
   but the throwaway one the script makes: a data home that is in use (a fleet's `KFK_HOME` in the shell you start
   it from) is never read or touched. The page scripts are compiled into the binary: the script refuses a
   `target/debug/kfk` that is older than the sources. When you change `app.js`, `term.js`, `terms.js`,
   `analytics.js` or the markup they work on, add a check here.

4. **Checks with real Claude** ([`tests/manual/`](../tests/manual/README.md)). Not automated: they start real
   sessions and spend tokens. `survive.sh` proves that work outlives the Claude Code session that started it,
   which the end-to-end test can only imitate; `pilot.sh` runs real agents through pause, resume and recovery.
   Run them before a release that touches what they prove; the README there says which.

Two Keychain tests write and delete entries under the service name `kfk-selftest` (the account `slot7`, and two
accounts numbered from `slot1000` up, which differ from run to run). They never touch the `kfk` service that holds
real tokens; an entry of that service that a stopped run left behind can be deleted. A third test puts a stand-in
for `security` first on its `PATH` and asks no Keychain at all.

## The coverage gate

```sh
cargo install cargo-llvm-cov --locked --version 0.9.2        # once; the version the runner uses
tests/coverage.sh
```

```
edge  kfk-diwan/src/round.rs: 41%
...
core: 1907/1907 lines | edges: 665/1106 lines (60%)
core logic: 100% of lines
```

The rule: **core logic is at 100% line coverage, and the script fails otherwise.** Core is every source file
except the process edges, which are listed by name in the script:

| Edge | Why it is not gated |
| --- | --- |
| `kfk-cli/*` | Argument parsing and printing; exercised by the end-to-end test. |
| `kfk-diwan/src/{tmux,node,node_main,round,slot,daemon}.rs` | tmux, long-lived child processes, the daemon loop. |
| `kfk-logs/src/{pg,sync,status,read}.rs` | PostgreSQL. |
| `kfk-web/src/{live,serve,ws}.rs` | The real probe, the listening socket, the terminal's WebSocket. |
| `kfk-term/src/pty.rs` | A child process on a pseudo-terminal. |
| `kfk-engine/src/detach.rs` | Starting kfk itself in the background and watching it: a closure in a forked child, a pipe to a short-lived process, a wait on the system. |

Edges are still run by the end-to-end test and their coverage is printed, so a drop is visible. When you add logic
to an edge file, move the logic into a core file and leave only the call behind. That is how `kfk-web` keeps its
routes in core: the handlers take a `Probe`.

## Conventions

- **Small files, one concern each.** No file over roughly 200 lines. When a file gains a second concern, split it.
  When a crate gains a second concern, make a crate.
- **Pure where possible.** A function that decides something takes values and returns a value. Reading the clock,
  the environment, a file or a process happens at the edge and is passed in.
- **Tests first.** Write the test that states the behaviour, watch it fail, then make it pass. Test names are
  sentences: `a_limited_account_is_left_for_another`.
- **Unix manners.** Plain text out, one record per line, `--json` where a script wants it, errors on standard
  error as `kfk: <what happened and what to do>`, meaningful exit statuses, no output when there is nothing to say.
- **Errors tell the user the next command.** `slot 3 has no token (kfk auth 3)`.
- **No LLM in diwan.** Anything that can be a rule is a rule.
- **Nothing is deleted** from tasks, runs or events.
- **Schema changes are additive.** New tables go in `SCHEMA` (`create table if not exists`); new columns go in
  `ADDED` (`alter table ... add column`), which is applied on every open and tolerates "already there".
- **A setting is renamed in one list, and is not removed.** Settings are in the file `settings.json` of the data
  home, and a file that names a key this kfk does not have is refused, with every command. So a setting that gets
  another name still has to be read under the old one. To rename one, give it its new name in `DEFAULTS`
  (`crates/kfk-store/src/defaults.rs`) and add the pair, the name before and the name now, to `renamed![...]` in
  `crates/kfk-store/src/schema.rs`; one that is renamed again gets a pair from each of its earlier names to the
  name it has now. That one list is written out twice. `RENAMES` is for the file: `settings::parse` reads a key
  under the name it has now, where both names stand the value of the new one is taken, and the next write names
  only the new one. `RENAMED` is for the rows of the old `config` table, which are renamed before they are carried
  into the file. The command line does not take the old name: `settings::default_of` refuses it with the name of
  now (`unknown setting "mizan_every": it is called diwan_every now`). A number setting that the Settings page
  of the web view shows is renamed in `crates/kfk-store/src/tunable.rs` and in
  `crates/kfk-web/src/page/settings.rs` as well; the tests of kfk-store and kfk-web fail until it is. A setting
  that is **removed** is not provided for: a file that still names it is refused, so taking one out needs the
  same kind of care first (code that reads past the old key).
- `cargo fmt` is not enforced; match the file you are in. `cargo clippy` should be quiet.

## The command line

What people type is defined in `crates/kfk-cli/src/cli/`: the list of commands in `mod.rs`, and the arguments,
options and help of each command in the file of its group (`fleet.rs`, `accounts.rs`, `seats.rs`, `task.rs`,
`task_add.rs`, `task_branch.rs`, `run.rs`, `services.rs`, `config.rs`). It keeps to these rules:

- **Every option has a short form and a long form**: one letter after one dash beside the long name, as on other
  Linux tools. The letter is the usual one where there is one (`-f --force`, `-y --yes`, `-j --jobs`, `-n` for a
  count as in `head -n`, `-d --detach`), and an option has the same letter in every command that has it
  (`-j --json`, `-r --result`). The letter is a capital where the small one is taken in that command, or would be
  read as another option: `-E --eval` beside `-e --effort`, `-C --class` beside `-c --check`, `-T --timeout` beside
  `-t --tests`, `-D --dep` beside `-d --dod`, `-O --open` beside `-o --owner`, and `-F` for `--fresh` and
  `--finish`, since `-f` is `--force` (in `kfk auth` it is `--from-log`).
- **The version is `-V` and `--version`.** `-v` is left free, for a `--verbose` should kfk get one.
- **Every command, argument and option has a description, written from what the code does.** Its first line is
  short: `-h` shows it, one line each. What `--help` adds goes under it: what a value may be, its unit, its default
  and what happens without it. A command whose form is not obvious ends its help with examples, in an `EX_...`
  constant of its group's file, and each of them is a command line that kfk accepts. No line of a help is wider than
  80 columns, but for the first line of `kfk -h`, which says what kfk is.
- **What kfk starts for itself** (`_node`, `_runner`, `_launch`, `_key`, ...) is hidden and has no short form.

The unit tests in `crates/kfk-cli/src/cli/tests/` (`cargo test -p kfk-cli cli::tests`) fail when one of these is
not kept:

- `forms.rs` holds `AGREED`, the table of the agreed letters: every option that people see, by command, as
  `letter:name`. A new option goes into it with its letter. Its tests check clap's own consistency of the tree (two
  options of one command with one letter stop there); a short form beside every long one that people see; the
  letters against the table, `-h --help` on every command and `-V --version` on kfk alone; the same letter for the
  same option in every command; no short form on the hidden commands, which still parse as before; that a short
  form parses to what its long form does, also written together (`-Ojn5`); that `-V` gives the version and `-v` is
  refused; that `kfk as` hands on what follows the command untouched; and both kinds of value that begin with a
  dash: an argument goes after `--`, an option's value is joined to it (`--spec=-x`, `-s-x`).
- `help.rs` checks that everything people see has a description of one line; that `kfk` alone prints the help and
  every command answers `-h`, `--help` and `kfk help <command>`; that every example in a help parses; that
  `kfk up`, `kfk down`, `kfk auth`, `kfk config`, `kfk exec`, `kfk swap`, `kfk as`, `kfk logs`, `kfk fresh`,
  `kfk handoff`, `kfk brief`, `kfk task add`, `kfk task ls` and `kfk task set` end both helps with the same
  examples of themselves, and that `kfk --help` says where the data home is and what each exit status means; that
  a default a help names (`the setting max_agents (8)`) is the one in `DEFAULTS`; and that no line is wider than
  80 columns.
- `mod.rs` has their helpers: the walk over the tree as clap builds it, and a splitter of example lines into words
  as a shell splits them.

The README's list of commands and [`docs/commands.md`](commands.md) show every command and every option in both
forms; a change to the command line changes them too.

## Adding a command

1. The argument shape goes in `crates/kfk-cli/src/cli/`: a line in the list of `cli/mod.rs`, and, for a command
   that takes arguments, a struct with its help in the file of its group. Its options get letters and descriptions
   as [The command line](#the-command-line) says, and go into `AGREED`.
2. The behaviour goes in a function in the crate that owns the concern, with tests there.
3. A thin function in `crates/kfk-cli/src/cmd/<group>.rs` calls it and prints; one line in `cmd/mod.rs` dispatches.
4. Add a check to `tests/e2e.sh` if it touches a process.
5. Document it in [`docs/commands.md`](commands.md), and in the list of commands in the README.

## Adding a config key

Add it to `crates/kfk-store/src/defaults.rs` with its default. `kfk config` then knows it, and so does the
settings file. What the setting may be is told from that default (`settings::value_of`): a default that is a
number makes it a number, `on` or `off` makes it on or off, and anything else, an empty default too, makes it
text. Read it with `store.cfg("key")` or `store.cfgi("key")`. Document it in
[`docs/configuration.md`](configuration.md).

A key whose default is a number is shown on the Settings page of the web view (every one but `pg_port`, which
names a socket). List it in `crates/kfk-store/src/tunable.rs` under its heading, with what its number counts, at
the place its row has in the tables of `docs/configuration.md`. Where kfk is to take no less than some least of
it, name the key with that least in `LEAST` there, read it with `store.goes_by("key")`, and say the least in its
row of the guide ("less than 1 counts as 1"): the page asks the same function, so it says the number that is gone
by. Say between which numbers a page may set it (`from` and `to` in its row of the list, and `or 0` where 0 has a
meaning of its own that does no harm by itself): the lower end on the side where a number does harm, not below the
setting's least, and the default inside; and give it its row in the table of
[`docs/web.md`](web.md#changing-a-number-from-the-page). Give it its two sentences in
`crates/kfk-web/src/page/settings.rs` (what it does, and when a change of it
applies; the length of `WORDS` is raised with the entry), with their Japanese and Turkish in
`crates/kfk-web/src/i18n/settings.tsv`, and raise the count in [`docs/web.md`](web.md#settings-settings). The
tests of kfk-store and kfk-web name what is missing, with one exception: no test reads the code that reads a
setting, so a least that is put under a number anywhere but in `LEAST` is not on the page.

## Changing how the fleet behaves

The three prompts in [`roles/`](../roles) are most of the fleet's behaviour. Keep them short: every line is paid
for on every turn of every node. After a change, rebuild, install, and start nodes afresh
(`kfk down && kfk up --fresh`).

## The fake Claude

[`tests/fake-claude`](../tests/fake-claude) stands in for `claude`:

- with `-p` it is an agent: it reads the prompt on standard input, writes `out.txt` (`good`, or `wrong` on the first
  attempt when the prompt contains `FLAKY`), commits, and prints a small stream with usage and a rate-limit event.
  Called without a prompt there (the small call of `kfk auth` and `kfk check`), it only prints the stream;
- without `-p` it is a node: it prints its seat, slot and arguments and then sleeps;
- `$KFK_FAKE_ANSWERS` may name a file of lines `<token> <model> <answer>` (`*` for any, `-` for no token), read
  at every call: how the small call that asks an account how full it is (`-p ... --no-session-persistence`) is
  answered (`room [<week> [<own>]]`, `full`, `refused`, `signed-out`, `unknown`, `slow`), and `screen-limit` for a node that
  shows that its account hit fable's limit. The first line that fits counts; with none, or without the file, it
  answers as above. The end-to-end test names the file from the start and writes it where it needs it;
- it runs on what Claude Code would: a key in `ANTHROPIC_API_KEY`; else the key that the `apiKeyHelper` of its
  `--settings` prints (JSON, or a file of it), a command that it runs with `/bin/sh`; else the token it was given. Its
  first line says which (`apiKeySource`), and for `<token>` in the file of answers a key stands as a token does. A key
  that is `refused` there, and a helper that fails or prints nothing, end it as they end Claude Code.

Use it to try kfk without spending anything:

```sh
export KFK_HOME=/tmp/kfk-play KFK_CLAUDE=$PWD/tests/fake-claude KFK_TOKEN_FILE=/tmp/kfk-play/tok.json KFK_TMUX_SOCKET=kfk-play
kfk up --dir /tmp/some-git-repo
```

## Releasing

Every change that reaches `main` is released as the next version in sequence. Nobody sets a version by hand, and
nobody edits `CHANGELOG.md`.

Versions are `v<0-99>.<0-99>.<0-99>`. The last number counts up with every release: `v0.0.1`, `v0.0.2`,
`v0.0.3`. After 99 it starts again at 0 and the number before it counts up: `v0.0.99` is followed by `v0.1.0`,
and `v0.99.99` by `v1.0.0`. The number is `version` under `[workspace.package]` in `Cargo.toml`; `kfk --version`
prints it.

**What a pull request does.** It says what it changes for a user in a new file, `changes/<any-name>.md`, written
as it should read in the changelog (a list item, or a few). It leaves the version and `CHANGELOG.md` alone. A
file per change means two pull requests never meet in the changelog, and what one says cannot end up under
another's version.

**What happens** ([`.github/workflows/release.yml`](../.github/workflows/release.yml)):

1. **Every pull request, and every push to `main`,** is built on a macOS runner with the Rust that
   `rust-toolchain.toml` names, linted (`cargo clippy`, warnings are errors, `Cargo.lock` must be up to date) and
   run through `tests/coverage.sh`: every test, and the rule that core logic is at 100% of lines. Then the web
   pages are checked in Chrome (`tests/browser.sh`).
2. **On `main`, when that passes,** the release job takes the newest version tag, works out the version after
   it, writes it into `Cargo.toml` and `Cargo.lock`, gathers the files in `changes/` into a new section
   `## v<version> (<date>)` of [`CHANGELOG.md`](../CHANGELOG.md) and removes them, commits that as
   `Release v<version>`, tags the commit, and publishes a GitHub release whose notes are that section.

What to expect of it:

- **One commit by the job after each release.** `main` gains `Release v<version>`: `git pull` before you branch
  again.
- **Only what was tested is released.** The job releases the commit its run tested, and only while that is still
  the head of `main`. Changes merged while a run is busy are tested together by the run for the newest of them
  and go out as one version, so merging three things within a few minutes gives one release, not three.
- **A change that wrote nothing in `changes/`** is still released. Its section is one line per change, taken from
  git: the title of each pull request.
- **If the job fails,** nothing is half done on `main`: the commit and the tag are pushed together or not at all.
  If it fails after that, before the release is published, the next run publishes it. Running a finished run
  again releases nothing.
- **A tag that is not of the form `v1.2.3`** is not a version and is ignored.
- **`main` and the version tags are protected** by four rulesets in the repository's settings (they are not
  files here):
  - `main` takes changes only through a pull request whose build (`build, lint, test, coverage gate`) passed,
    merged as a merge commit;
  - `main` cannot be force-pushed or deleted, by anyone;
  - a `v*` tag can be created only by the release job;
  - a `v*` tag cannot be moved or deleted, by anyone.

  The release job is the one exception to the first and the third: it pushes its commit and its tag over SSH as
  a **deploy key** with write access, which those two rulesets let through. GitHub cannot name one key in a
  ruleset: the exception is for any deploy key with write access, so the repository must have exactly one. Its
  private half is the secret `RELEASE_DEPLOY_KEY` of the environment `release`, which only runs for `main` can
  read. To replace the key: make a new pair (`ssh-keygen -t ed25519 -N '' -f key`), add `key.pub` under Settings,
  Deploy keys, with write access, store the contents of `key` in that secret, remove the old deploy key, and
  delete both files. A fork, or a repository without those rulesets, needs no key: the job then pushes with its
  own token.
- **A commit message that holds a skip marker** (`[skip ci]` and its like) **is not built**: that is GitHub's
  rule, and the release job uses it for its own commit. So a pull request whose title holds one would be merged
  without a build and without a release, and one whose newest commit holds one cannot be merged at all, since
  its build never runs. Leave the marker out of titles and commit messages.

The steps a machine does to the tree can be run by hand, and are tested like everything else
(`crates/kfk-cli/tests/release.rs`):

```sh
tests/release.sh next v0.0.9                  # v0.0.10
tests/release.sh said v0.0.9..HEAD            # one line per change in that range
tests/release.sh stamp v0.0.10 2026-12-01     # writes Cargo.toml and CHANGELOG.md, uses up changes/, prints the notes
tests/release.sh notes v0.0.10                # the notes of a version that is in the changelog
```

Releases are source only: install with `./install.sh` from the tagged tree.

The build is the same everywhere. `rust-toolchain.toml` names the one Rust version that your machine and the
runner use (rustup fetches it the first time); moving to a newer Rust is a pull request that changes that
number. The runner installs tmux and PostgreSQL 19 with Homebrew, so the end-to-end test runs there in full,
log archive included.

## Layout

```
Cargo.toml            the workspace
crates/               one crate per concern (see docs/architecture.md)
roles/                cos.md, orch.md, agent.md
tests/                e2e.sh, fake-claude, ws-type (a WebSocket client for the terminal check), at-a-terminal.py (a
                      command at a terminal of its own, and an answer to its question), coverage.sh,
                      release.sh (the next version, and stamping it into the tree), browser.sh and browser/
                      (the pages in Chrome), manual/ (checks that need a real Claude session)
changes/              what each pull request says it changes; the release job gathers these into CHANGELOG.md
.github/workflows/    release.yml: build, test and release every change to main
docs/                 this documentation; images/kfk.svg is the mark, which the web view is built with
install.sh
```
