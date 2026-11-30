- **The same build everywhere.** `rust-toolchain.toml` names the one Rust version that every machine and the
  release runner use, so a new Rust can no longer fail a build that changed nothing. The runner now has
  PostgreSQL, and runs the log-archive checks too.
- **`main` and the version tags are protected.** Changes reach `main` only through a pull request whose build
  passed; `main` cannot be force-pushed or deleted, and a version tag cannot be moved or deleted. The release job
  pushes with a deploy key of its own, which only runs for `main` can read, and no longer needs Rust: it writes
  the version into `Cargo.lock` itself.
- **Log archive.** Tested with PostgreSQL 19. `docs/logs.md` says how to build it from source (the way to go on an
  Intel Mac) and how to move an existing archive to a newer PostgreSQL without losing a line.
- **Web view.** The docs say what the pages are checked in: Chrome.
