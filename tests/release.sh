#!/bin/bash
# what the release job does to the tree, so that it can be run and tested by hand:
#
#   tests/release.sh next v0.0.9                 prints v0.0.10: the next version in sequence
#   tests/release.sh stamp v0.0.2 2026-12-01     writes that version into Cargo.toml and CHANGELOG.md
#                    ["<a line for the changelog>"]   and prints the release notes
#
# Versions are v<0-99>.<0-99>.<0-99>. The last number counts up; after 99 it starts again at 0 and the number
# before it counts up: v0.0.99 -> v0.1.0, v0.99.99 -> v1.0.0.
set -euo pipefail
cd "$(dirname "$0")/.."

next() {
  local a b c
  [[ ${1:-} =~ ^v([0-9]{1,2})\.([0-9]{1,2})\.([0-9]{1,2})$ ]] || { echo "release.sh: '${1:-}' is not a version (v0.0.1 .. v99.99.99)" >&2; return 2; }
  a=$((10#${BASH_REMATCH[1]})); b=$((10#${BASH_REMATCH[2]})); c=$((10#${BASH_REMATCH[3]}))
  if [ "$c" -lt 99 ]; then c=$((c + 1))
  elif [ "$b" -lt 99 ]; then b=$((b + 1)); c=0
  elif [ "$a" -lt 99 ]; then a=$((a + 1)); b=0; c=0
  else echo "release.sh: there is no version after $1" >&2; return 1; fi
  echo "v$a.$b.$c"
}

# The version goes under [workspace.package] in Cargo.toml (Cargo.lock follows with `cargo update --workspace`).
# In the changelog, what was written under "## Unreleased" becomes this version's section; when nothing was
# written, the section gets the one line given, so that every release has an entry.
stamp() {
  [[ ${1:-} =~ ^v[0-9]{1,2}\.[0-9]{1,2}\.[0-9]{1,2}$ && ${2:-} =~ ^[0-9]{4}-[0-9]{2}-[0-9]{2}$ ]] || { echo "release.sh: stamp <version> <yyyy-mm-dd> [<line>]" >&2; return 2; }
  python3 - "$1" "$2" "${3:-}" <<'PY'
import re, sys
version, date, line = sys.argv[1:4]
cargo = open("Cargo.toml").read()
cargo, n = re.subn(r'(\[workspace\.package\]\nversion = ")[^"]*(")', lambda m: m.group(1) + version[1:] + m.group(2), cargo)
if n != 1:
    sys.exit("release.sh: Cargo.toml has no version under [workspace.package]")
log = open("CHANGELOG.md").read()
head = "## %s (%s)" % (version, date)
if "\n" + head.split(" (")[0] + " (" in log:
    sys.exit("release.sh: CHANGELOG.md already has %s" % version)
if "\n## Unreleased\n" in log:
    log = log.replace("\n## Unreleased\n", "\n" + head + "\n", 1)
else:
    at = log.find("\n## ")
    at = len(log) if at < 0 else at + 1
    log = log[:at] + head + "\n\n- " + (line.strip() or "Maintenance.") + "\n\n" + log[at:]
open("Cargo.toml", "w").write(cargo)
open("CHANGELOG.md", "w").write(log)
notes = log.split(head + "\n", 1)[1]
end = notes.find("\n## ")
print((notes if end < 0 else notes[:end]).strip())
PY
}

case "${1:-}" in
  next) next "${2:-}" ;;
  stamp) shift; stamp "$@" ;;
  *) sed -n '2,9p' "$0" | sed 's/^# \{0,1\}//' >&2; exit 2 ;;
esac
