# Development

## Build

```sh
cargo build                  # debug: target/debug/kfk
cargo build --release        # what install.sh installs
./install.sh --yes           # build and install over the current binary, keeping your data home
```

Tested with stable Rust 1.100 on macOS. There is no build script and no code generation; the role prompts and
the web assets are compiled in with `include_str!`.

After installing a new binary, restart the services so they run it:

```sh
kfk diwan stop && kfk diwan start
kfk web stop && kfk web start
```

Nodes pick it up at their next start. Agents use whatever is installed when they are launched.

## Test

```sh
cargo test                   # everything, including the end-to-end test (about a minute)
cargo test -p kfk-store      # one crate
tests/coverage.sh            # everything, under coverage, with the gate
tests/browser.sh             # the web pages in headless Chrome (about five minutes); needs a built kfk
```

The tests need `git`, `tmux`, `sqlite3`, `curl` and `python3` on `PATH`. None of them talks to Claude or uses a
real account.

### Four layers

1. **Unit and integration tests per crate** (`crates/*/tests/`). Pure crates are tested as functions. The store
   is tested against a temporary SQLite file. The engine is tested with a fake `claude`: a shell script the test
   writes, selected with `KFK_CLAUDE`. An attempt is a process of its own (`kfk _attempt` in the product); in
   these tests it is the test binary run again as its one test `common::attempt_process`, which `KFK_ATTEMPT_CMD`
   names, so the real thing is signalled and stopped and its lines count for the coverage gate. The web crate renders every page against a temporary store and a fake
   `Probe`, through the router, without opening a socket.

2. **The end-to-end test** (`tests/e2e.sh`, run by `crates/kfk-cli/tests/e2e.rs`). It drives the built binary the
   way a user would: a throwaway data home, a private tmux server, a file vault instead of the Keychain,
   [`tests/fake-claude`](../tests/fake-claude) instead of Claude, and a throwaway PostgreSQL. It covers `up`,
   orchestrators on demand, `exec` with dependencies and escalation, rotation, restart of a dead node, idle stop,
   the log archive, the web view, and `down`/`up`.

   ```sh
   KFK_BIN=target/debug/kfk bash tests/e2e.sh       # run it alone
   KFK_PG_BIN=/opt/pg/bin bash tests/e2e.sh         # where PostgreSQL's tools are, if not on PATH
   KFK_E2E_TMP=/some/dir bash tests/e2e.sh          # where its scratch directory goes (default /tmp)
   KEEP=1 bash tests/e2e.sh                         # keep the scratch directory afterwards
   ```

   Without PostgreSQL the archive checks are skipped and say so.

3. **The browser checks** (`tests/browser.sh`, with what it runs in `tests/browser/`). The page script
   (`crates/kfk-web/src/assets/app.js`) runs only in a browser, so nothing above reaches it. Three passes drive
   headless Chrome over its debugging protocol, with Python's standard library and nothing else, each against the
   built binary on a throwaway data home and a spare port:

   - `a11y`: for each page the demo data shows (overview, goals, board, grid, agents, nodes, accounts, history, a
     ticket's page, the not-found page; not the pages of one attempt, one node or one session): the accessibility
     tree (a name for everything that can be operated), headings, tables, duplicate ids, text contrast in the
     light and the dark scheme; the keyboard through the page, the tree and the drawer; and that a part which
     refreshes itself leaves the keyboard where it was. It checks its own contrast check first.
   - `pages`: the goals tree, the drawer, pause and resume, the board, the grid and a ticket's page, on a small
     data home with tickets at every level and in every lane.
   - `scale`: the tree and the grid with 5,000 tickets.

   ```sh
   cargo build && tests/browser.sh              # all three
   tests/browser.sh pages                       # one of them
   KFK_CHROME=/path/to/chrome tests/browser.sh  # where Chrome is, if not in the usual place
   KFK_BROWSER_TIMED=1 tests/browser.sh scale   # also fail on what takes too long (use a release build)
   KEEP=1 tests/browser.sh                      # keep the scratch directory: each pass's output, screenshots
   ```

   Without Chrome the checks are skipped and say so; CI sets `KFK_BROWSER_REQUIRED=1`, which makes that a
   failure, and keeps what a failed run left as an artifact of the workflow run. The times `scale` measures are
   printed, and fail the run only when asked: they say as much about the machine as about kfk. Chrome is the one
   browser that is checked. The checks change the data home they run on, so they refuse any but the throwaway
   one the script makes: a data home that is in use (a fleet's `KFK_HOME` in the shell you start it from) is
   never read or touched. The page script is compiled into the binary: the script refuses a `target/debug/kfk`
   that is older than the sources. When you change `app.js` or the markup it works on, add a check here.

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
  now (`unknown setting "mizan_every": it is called diwan_every now`). A setting that is **removed** is not
  provided for: a file that still names it is refused, so taking one out needs the same kind of care first (code
  that reads past the old key).
- `cargo fmt` is not enforced; match the file you are in. `cargo clippy` should be quiet.

## Adding a command

1. The argument shape goes in `crates/kfk-cli/src/cli.rs`.
2. The behaviour goes in a function in the crate that owns the concern, with tests there.
3. A thin function in `crates/kfk-cli/src/cmd/<group>.rs` calls it and prints; one line in `cmd/mod.rs` dispatches.
4. Add a check to `tests/e2e.sh` if it touches a process.
5. Document it in [`docs/commands.md`](commands.md).

## Adding a config key

Add it to `crates/kfk-store/src/defaults.rs` with its default. `kfk config` then knows it, and so does the
settings file. What the setting may be is told from that default (`settings::value_of`): a default that is a
number makes it a number, `on` or `off` makes it on or off, and anything else, an empty default too, makes it
text. Read it with `store.cfg("key")` or `store.cfgi("key")`. Document it in
[`docs/configuration.md`](configuration.md).

## Changing how the fleet behaves

The three prompts in [`roles/`](../roles) are most of the fleet's behaviour. Keep them short: every line is paid
for on every turn of every node. After a change, rebuild, install, and start nodes afresh
(`kfk down && kfk up --fresh`).

## The fake Claude

[`tests/fake-claude`](../tests/fake-claude) stands in for `claude`:

- with `-p` it is an agent: it reads the prompt on standard input, writes `out.txt` (`good`, or `wrong` on the first
  attempt when the prompt contains `FLAKY`), commits, and prints a small stream with usage and a rate-limit event.
  Called without a prompt there (the small call of `kfk auth` and `kfk check`), it only prints the stream;
- without `-p` it is a node: it prints its seat, slot and arguments and then sleeps.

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
tests/                e2e.sh, fake-claude, ws-type (a WebSocket client for the terminal check), coverage.sh,
                      release.sh (the next version, and stamping it into the tree), browser.sh and browser/
                      (the pages in Chrome), manual/ (checks that need a real Claude session)
changes/              what each pull request says it changes; the release job gathers these into CHANGELOG.md
.github/workflows/    release.yml: build, test and release every change to main
docs/                 this documentation
install.sh
```
