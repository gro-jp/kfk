#!/bin/bash
# Build kfk and install it, asking where it should keep its data.
#
#   ./install.sh                         ask, with defaults
#   ./install.sh --yes                   take every default, ask nothing
#   ./install.sh --prefix ~/.local --home /data/kfk --pg-bin /opt/pg/bin
#
# --prefix DIR   the binary goes to DIR/bin/kfk            (default: ~/.local)
# --home DIR     tasks, runs, logs and the databases       (default: the home already recorded, else ~/.kfk)
# --pg-bin DIR   PostgreSQL's bin directory, for the log   (default: found on PATH; empty = no archive for now)
#                archive
set -euo pipefail
cd "$(dirname "$0")"
export PATH="$HOME/.cargo/bin:$PATH"

pointer="${XDG_CONFIG_HOME:-$HOME/.config}/kfk/home"
settings="${XDG_CONFIG_HOME:-$HOME/.config}/kfk/settings.json"
prefix="$HOME/.local"; home=""; pgbin="unset"; yes=""
while [ $# -gt 0 ]; do
  case "$1" in
    --prefix) prefix=$2; shift 2 ;;
    --home) home=$2; shift 2 ;;
    --pg-bin) pgbin=$2; shift 2 ;;
    --yes|-y) yes=1; shift ;;
    -h|--help) sed -n '2,12p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) echo "install.sh: unknown option $1 (see --help)" >&2; exit 2 ;;
  esac
done

need() { command -v "$1" >/dev/null 2>&1 || { echo "install.sh: $1 is required: $2" >&2; exit 1; }; }
warn() { command -v "$1" >/dev/null 2>&1 || echo "note: $1 is not on PATH: $2"; }
need cargo "install Rust from https://rustup.rs"
need git "kfk gives every task its own git worktree"
need tmux "cos and the orchestrators live in a tmux session"
warn claude "kfk drives the Claude Code CLI; install it and sign in before 'kfk up'"

ask() { # ask <question> <default>  -> answer on stdout
  if [ -n "$yes" ] || [ ! -t 0 ]; then echo "$2"; return; fi
  local a; read -r -p "$1 [$2]: " a; echo "${a:-$2}"
}
[ -n "$home" ] || home=$(ask "Data home (tasks, runs, logs, databases)" "$( [ -s "$pointer" ] && cat "$pointer" || echo "$HOME/.kfk")")
if [ "$pgbin" = unset ]; then
  found=$(dirname "$(command -v initdb 2>/dev/null)" 2>/dev/null || true); [ -x "$found/initdb" ] || found=""
  pgbin=$(ask "PostgreSQL bin directory for the log archive (empty: set it up later)" "$found")
fi
case "$home" in /*) ;; *) echo "install.sh: the data home must be an absolute path (got $home)" >&2; exit 2 ;; esac

echo "building kfk (release)..."
cargo build --release --bin kfk
mkdir -p "$prefix/bin" "$home" "$(dirname "$pointer")"
[ -x "$prefix/bin/kfk" ] && upgrade=yes || upgrade=""
cp target/release/kfk "$prefix/bin/kfk.new" && mv "$prefix/bin/kfk.new" "$prefix/bin/kfk"   # never write over a running binary
was=""; [ ! -s "$pointer" ] || was=$(cat "$pointer")
printf '%s\n' "$home" > "$pointer"
# the settings file of the data home is made by the first kfk that opens it; what an earlier kfk kept in the
# database is carried into it then
KFK_HOME="$home" "$prefix/bin/kfk" config >/dev/null
# The settings are kept in the config directory, beside the record of the data home, with a link to them in the
# data home: every kfk finds them through it, one that is running too. kfk says where they are, also where it
# leaves them (a link you made yourself; a file there that says something else). The file of another data home,
# one that was installed here before and reads it still, is left to that one: two data homes do not go by one
# file (the directory to start in, the tmux session and the web address are facts of one of them).
if [ -n "$was" ] && [ ! "$was" -ef "$home" ] && [ -L "$was/settings.json" ] && [ "$was/settings.json" -ef "$settings" ]; then
  kept="settings file: $home/settings.json (not moved: $settings holds the settings of the data home $was, which reads it still. kfk config --move-to <file> keeps the settings of this one where you say)"
else
  kept=$(KFK_HOME="$home" "$prefix/bin/kfk" config --move-to "$settings" 2>&1) || kept="settings file: $home/settings.json (not moved to $settings: ${kept#kfk: })"
fi
[ -z "$pgbin" ] || KFK_HOME="$home" "$prefix/bin/kfk" config pg_bin "$pgbin" >/dev/null

echo
echo "installed: $prefix/bin/kfk"
echo "data home: $home   (recorded in $pointer; \$KFK_HOME overrides it)"
echo "settings:  ${kept#settings file: }"
echo "           (the file names what you set; kfk config lists every key, and sets one)"
[ -n "$pgbin" ] && echo "PostgreSQL: $pgbin   (kfk logs init creates the archive)" || echo "PostgreSQL: not set; the log archive is optional (kfk config pg_bin <dir>, then kfk logs init)"
case ":$PATH:" in *":$prefix/bin:"*) ;; *) echo "note: $prefix/bin is not on your PATH" ;; esac
echo
echo "next:  kfk auth              # optional: add an account to the pool (again for each further one)"
echo "       kfk up                # start cos, diwan and the web view; asks where the first time (or: --dir <repo>)"
echo "       kfk attach            # talk to cos"
if [ -n "$upgrade" ]; then
  echo
  echo "upgraded: a fleet that is up goes on as the kfk it was started as, except the loops of kfk exec that"
  echo "v0.0.28 or later started, which go on as this one by themselves. For the rest, all at once:"
  echo "       kfk down --finish; kfk up          # attempts in flight finish; then the nodes, the keeper and every"
  echo "                                          # loop start again as this kfk, each loop with the --jobs it had"
  echo "       kfk web stop; kfk web start        # the web view, which kfk down leaves running"
  echo "or part by part, while the work goes on:"
  echo "       kfk diwan stop; kfk diwan start    # the keeper"
  echo "       kfk web stop; kfk web start        # the web view"
  echo "       kfk down --nodes; kfk up           # the nodes, when it suits: they stop at once; a small session is"
  echo "                                          # taken up again, a grown one starts new from kfk brief"
  echo "       a loop of kfk exec that a kfk of before v0.0.28 started: end it once, when none of its agents is at"
  echo "       work, and start it again (docs/troubleshooting.md, under Tasks)"
fi
