#!/bin/bash
# what the release job does to the tree, so that it can be run and tested by hand:
#
#   tests/release.sh next v0.0.9                 prints v0.0.10: the next version in sequence
#   tests/release.sh said v0.0.9..HEAD           prints one line per change in that range, as git has it
#   tests/release.sh stamp v0.0.10 2026-12-01    writes that version into Cargo.toml, Cargo.lock and CHANGELOG.md,
#                    ["<lines>"]                 uses up changes/*.md, and prints the release notes
#   tests/release.sh notes v0.0.10               prints the notes of a version that CHANGELOG.md has
#
# Versions are v<0-99>.<0-99>.<0-99>. The last number counts up; after 99 it starts again at 0 and the number
# before it counts up: v0.0.99 -> v0.1.0, v0.99.99 -> v1.0.0.
set -euo pipefail
cd "$(dirname "$0")/.."
VERSION='^v([0-9]{1,2})\.([0-9]{1,2})\.([0-9]{1,2})$'

next() {
  local a b c
  [[ ${1:-} =~ $VERSION ]] || { echo "release.sh: '${1:-}' is not a version (v0.0.1 .. v99.99.99)" >&2; return 2; }
  a=$((10#${BASH_REMATCH[1]})); b=$((10#${BASH_REMATCH[2]})); c=$((10#${BASH_REMATCH[3]}))
  if [ "$c" -lt 99 ]; then c=$((c + 1))
  elif [ "$b" -lt 99 ]; then b=$((b + 1)); c=0
  elif [ "$a" -lt 99 ]; then a=$((a + 1)); b=0; c=0
  else echo "release.sh: there is no version after $1" >&2; return 1; fi
  echo "v$a.$b.$c"
}

# One list item per change on the branch itself (not the commits a merge brought in), oldest first, without the
# release commits. A merged pull request is named by its title, which GitHub puts in the body of the merge commit.
# Each line is one line whatever the commit message held, so a message cannot write headings into the changelog.
said() {
  [ -n "${1:-}" ] || { echo "release.sh: said <range>" >&2; return 2; }
  git -c log.showSignature=false log --first-parent --reverse --format='%s%x1f%b%x1e' "$1" | python3 -c '
import re, sys
for change in sys.stdin.buffer.read().decode("utf-8", "replace").split("\x1e"):
    subject, _, body = change.partition("\x1f")
    subject = " ".join(subject.split())
    if not subject or re.fullmatch(r"Release v\d{1,2}\.\d{1,2}\.\d{1,2}", subject):
        continue
    merged = re.fullmatch(r"Merge pull request (#\d+) from \S+", subject)
    title = next((" ".join(l.split()) for l in re.split(r"[\r\n]", body) if l.strip()), "")
    print("- " + ("%s (%s)" % (title, merged.group(1)) if merged and title else subject))
'
}

# The version goes under [workspace.package] in Cargo.toml, and into Cargo.lock for every crate of the workspace
# (crates/*), exactly as cargo would write it there: the release job needs no Rust for this.
# The changelog gets a section for it, above the versions before it, made of what the files in changes/ say; they
# are used up. When there are none, the section is the lines given, so that every release has an entry.
stamp() {
  [[ ${1:-} =~ $VERSION && ${2:-} =~ ^[0-9]{4}-[0-9]{2}-[0-9]{2}$ ]] || { echo "release.sh: stamp <version> <yyyy-mm-dd> [<lines>]" >&2; return 2; }
  python3 - "$1" "$2" "${3:-}" <<'PY'
import glob, os, re, sys
version, date, given = sys.argv[1:4]
read = lambda f: open(f, newline="").read()
cargo = read("Cargo.toml")
cargo, n = re.subn(r'(\[workspace\.package\]\nversion = ")[^"]*(")', lambda m: m.group(1) + version[1:] + m.group(2), cargo)
if n != 1:
    sys.exit("release.sh: Cargo.toml has no version under [workspace.package]")
lock = read("Cargo.lock")
for crate in sorted(glob.glob("crates/*/Cargo.toml")):
    name = re.search(r'^name = "([^"]+)"', read(crate), re.M).group(1)
    # a crate of the workspace is a package with no source
    lock, n = re.subn(r'(\[\[package\]\]\nname = "%s"\nversion = ")[^"]*("\n(?!source = ))' % re.escape(name), lambda m: m.group(1) + version[1:] + m.group(2), lock)
    if n != 1:
        sys.exit("release.sh: Cargo.lock does not list %s of this workspace (run cargo build, commit Cargo.lock)" % name)
log = read("CHANGELOG.md")
if re.search(r"^## %s \(" % re.escape(version), log, re.M):
    sys.exit("release.sh: CHANGELOG.md already has %s" % version)
pieces = sorted(f for f in glob.glob("changes/*.md") if os.path.basename(f) != "README.md")
notes = "\n".join(t for t in (read(f).strip() for f in pieces) if t) or given.strip() or "- Maintenance."
before = re.search(r"^## v\d", log, re.M)
at = before.start() if before else len(log)
head = log[:at].rstrip("\n")
log = (head + "\n\n" if head else "") + "## %s (%s)\n\n%s\n" % (version, date, notes) + ("\n" + log[at:] if before else "")
open("Cargo.toml", "w", newline="").write(cargo)
open("Cargo.lock", "w", newline="").write(lock)
open("CHANGELOG.md", "w", newline="").write(log)
for f in pieces:
    os.remove(f)
print(notes)
PY
}

notes() {
  [[ ${1:-} =~ $VERSION ]] || { echo "release.sh: notes <version>" >&2; return 2; }
  python3 - "$1" <<'PY'
import re, sys
section = re.search(r"^## %s \([^)\n]*\)\n(.*?)(?=^## |\Z)" % re.escape(sys.argv[1]), open("CHANGELOG.md", newline="").read(), re.M | re.S)
if not section:
    sys.exit("release.sh: CHANGELOG.md has no %s" % sys.argv[1])
print(section.group(1).strip())
PY
}

case "${1:-}" in
  next) next "${2:-}" ;;
  said) said "${2:-}" ;;
  stamp) shift; stamp "$@" ;;
  notes) notes "${2:-}" ;;
  *) sed -n '2,11p' "$0" | sed 's/^# \{0,1\}//' >&2; exit 2 ;;
esac
