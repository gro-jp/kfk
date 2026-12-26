- **`kfk task set <id> result=...` sets what a ticket says of how it stands, and `result=` takes it off.** The
  notes of v0.0.26 said so, and the command refused the field. What the ticket said before is kept as a note in
  its history, and a closed ticket keeps the time it was closed at. (The help now also names `reviews`, which the
  command took already.)
- **`kfk task set <id> timeout=20m` no longer leaves a ticket that nothing can read.** `timeout` and
  `max_attempts` took any text and wrote it where a number belongs. From then on `kfk task show`, `kfk task ls`
  and `kfk task set` itself failed on that ticket ("Invalid column type Text ... timeout_s"), and only sqlite3 by
  hand mended it. Both take a whole number now and refuse anything else, and with no value (`timeout=`) the ticket
  goes by the setting again. If a store has such a ticket: `sqlite3 <data home>/kfk.db "update tasks set
  timeout_s=null where typeof(timeout_s) not in ('integer','null')"`, and the same for `max_attempts` (a number
  with a fraction, as in `timeout=9.5`, was kept as one and is as unreadable).
