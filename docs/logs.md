# Log archive

Claude Code deletes its session transcripts after a while (30 days by default). kfk can copy every transcript line
into a PostgreSQL database that it runs for itself, and never deletes anything from it.

The archive is optional. Without it, kfk works, and transcripts are read from disk for as long as the files exist.

## What is archived

| Source | Files |
| --- | --- |
| Every Claude Code session on this machine, kfk's or not | `~/.claude/projects/**/*.jsonl` |
| Every agent attempt | `<data home>/runs/<run>/stream.jsonl` |

Each line is stored once, keyed by file and byte offset, as `jsonb` when it is JSON and as text when it is not.
Archiving is incremental: only the bytes a file gained since last time are read.

## Set it up

You need PostgreSQL's command-line tools (`initdb`, `pg_ctl`, `postgres`). Any recent version works; kfk is tested
with 19.

```sh
brew install postgresql@19                # or build from source, below
kfk config pg_bin "$(brew --prefix postgresql@19)/bin"
kfk logs init
```

```
log archive ready at /Users/you/.kfk/pg (socket /Users/you/.kfk, port 54329): cluster created, server started, database created
```

On an Intel Mac, build from source instead: Homebrew no longer ships prebuilt packages there, and a build with
only the system's libraries cannot be broken by a later `brew upgrade` (a PostgreSQL from Homebrew stops loading
when the ICU library it was built against is replaced).

If the tools are already on your `PATH`, leave `pg_bin` empty.

`kfk logs init` creates a private cluster at `<data home>/pg`. It listens on a Unix socket inside the data home and
on **no network address**. It does not touch any PostgreSQL you already run.

From then on diwan archives new lines every round. By hand:

```sh
kfk logs sync       # archive what is new, starting the server if needed
kfk logs            # status
kfk logs stop       # stop the server (kfk logs sync, or a running diwan after its next round, starts it again)
```

```
log archive: 73 files, 26377 lines, 113 MB | oldest line 2026-10-26 | last sync 2026-11-23 02:07
```

### Building PostgreSQL from source

```sh
curl -LO https://ftp.postgresql.org/pub/source/v19.0/postgresql-19.0.tar.bz2
curl -LO https://ftp.postgresql.org/pub/source/v19.0/postgresql-19.0.tar.bz2.sha256
shasum -a 256 -c postgresql-19.0.tar.bz2.sha256
tar xf postgresql-19.0.tar.bz2 && cd postgresql-19.0
./configure --prefix="$HOME/pg/19" --without-icu
make -j8 && make install
kfk config pg_bin "$HOME/pg/19/bin"
```

### Moving the archive to a newer PostgreSQL

A data directory belongs to the major version that made it (`cat <data home>/pg/PG_VERSION`). To move to a newer
one, copy the archive out of the old server while it runs, with the new version's tools. First the copy, which
changes nothing:

```sh
NEW=$HOME/pg/19/bin                                    # the new version's tools
KH=${KFK_HOME:-$(cat "${XDG_CONFIG_HOME:-$HOME/.config}/kfk/home" 2>/dev/null || echo "$HOME/.kfk")}   # the data home
lines() { "$NEW/psql" -h "$KH" -p "$1" -U kfk -d kfk -Atc 'select count(*) from log_lines'; }

kfk logs sync &&                                       # the old server is up, and up to date
"$NEW/initdb" -D "$KH/pg-new" -U kfk --auth=trust -E UTF8 --locale=C &&
"$NEW/pg_ctl" -D "$KH/pg-new" -o "-p 54330 -c listen_addresses='' -c unix_socket_directories='$KH'" -w start &&
"$NEW/createdb" -h "$KH" -p 54330 -U kfk kfk &&
"$NEW/pg_dump" -h "$KH" -p 54329 -U kfk -d kfk -Fd -j 3 -f "$KH/pg-dump" &&
"$NEW/pg_restore" -h "$KH" -p 54330 -U kfk -d kfk -j 3 "$KH/pg-dump" &&
echo "old: $(lines 54329) lines; new: $(lines 54330) lines"
```

The two numbers are the same, or the old one is a little higher: it went on archiving during the copy. If a step
failed, or the new number is lower by more than that, stop here. Nothing has changed yet; undo with
`"$NEW/pg_ctl" -D "$KH/pg-new" -w stop; rm -rf "$KH/pg-new" "$KH/pg-dump"`. Otherwise, the swap:

```sh
"$NEW/pg_ctl" -D "$KH/pg-new" -w stop &&
kfk config pg_bin "$NEW" && kfk logs stop &&           # the old server stops
mv "$KH/pg" "$KH/pg-old" && mv "$KH/pg-new" "$KH/pg" &&
kfk logs sync && rm -rf "$KH/pg-dump" && kfk logs      # the new one starts and archives what came in meanwhile
```

Nothing is lost in between: what the old server archived after the copy is read again from the files, from the
position the copy had reached. Keep `pg-old` until `kfk logs` shows the line count you expect.

The old server has to run for this. If it cannot start any more (a Homebrew upgrade broke it, as above), its data
directory can still be opened by a PostgreSQL of the same major version built from source: build that one, point
`pg_bin` at it, `kfk logs sync`, and then do the steps.

## Reading it back

A file that is gone from disk can be printed again:

```sh
kfk logs cat ~/.claude/projects/-Users-you-code-my-repo/92af8a07-….jsonl | jq -r 'select(.type=="user") | .message.content'
```

The web view does the same automatically for run and session pages.

## Querying

It is an ordinary database:

```sh
psql -h ~/.kfk -p 54329 -U kfk kfk
```

```sql
-- the tables
-- log_files(id, path, session, source, bytes_done, first_seen, last_sync)   source: 'session' | 'agent'
-- log_lines(file_id, off, ts, type, data jsonb, raw text)

-- output tokens per day, all sessions
select date_trunc('day', ts) as day, sum((data #>> '{message,usage,output_tokens}')::bigint) as out_tokens
from log_lines where type = 'assistant' group by 1 order by 1;

-- every Bash command an agent or session ever ran that mentions "rm -rf"
select f.path, l.ts, b ->> 'input'
from log_lines l join log_files f on f.id = l.file_id,
     jsonb_array_elements(l.data #> '{message,content}') b
where l.type = 'assistant' and b ->> 'name' = 'Bash' and b #>> '{input,command}' like '%rm -rf%';
```

A transcript repeats an assistant message once per content block, with the same usage on each line; count a message
id once when you add up tokens.

## Keeping the originals longer

The archive makes Claude Code's own clean-up harmless, but you can also turn that clean-up down. In
`~/.claude/settings.json`:

```json
{ "cleanupPeriodDays": 36500 }
```

## Notes

- **Size.** Expect roughly 4 MB per thousand lines. Put the data home on a disk with room.
- **Socket path length.** Unix socket paths are limited to about 100 characters. Keep the data home path short.
- **Backups.** `pg_dump -h ~/.kfk -p 54329 -U kfk kfk | gzip > kfk-logs.sql.gz`. The SQLite store is one file,
  `<data home>/kfk.db`; copy it with `sqlite3 ~/.kfk/kfk.db ".backup kfk-backup.db"`. Your settings are not in it:
  copy the settings file as well (`kfk config` says where it is; `<data home>/settings.json` may be a link to it).
- **Access.** The cluster uses trust authentication on its socket: any process running as you can read it. That is
  the same exposure as the transcript files themselves.
- **Port.** `pg_port` (54329) only names the socket file; change it if it collides.
