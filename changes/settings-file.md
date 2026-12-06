- **Settings are a file now: `settings.json` in the data home** (`~/.kfk/settings.json`, unless the installer was
  given another `--home` or `KFK_HOME` names another). Before, they were rows in the database and reachable only
  through `kfk config`. `kfk config` reads and writes the file, it can be edited by hand, and a change made either
  way is seen without a restart. Two settings ask for more, as they did before: `web_addr` needs the web view
  restarted (`kfk web stop && kfk web start`), and `tmux_session` is changed while the fleet is down (`kfk down`,
  then `kfk config tmux_session <name>`, then `kfk up`). There is one file per data home and none elsewhere:
  several settings (the directory to start in, the tmux session, the web address) are facts of one data home.
- **The file names only what was set.** Every key it does not name is at kfk's built-in default, so a default that
  a later release improves reaches an install that never set that key. `kfk config` still lists every key with its
  value, and the default beside one you changed (`(default 8)`, or `(empty by default)`), and now ends with the
  path of the file. New: `kfk config <key> --unset` takes a key out of the file, which puts it back at its default.
- **Values are checked, and a number has one spelling.** What a setting takes is told from its default: a number,
  `on` or `off`, or text. `kfk config max_agents four` is refused, where before it was stored:
  `max_agents must be a number, and "four" is not`. In the file a number may be written `4` or `"4"`, and on or
  off also `true` or `false`. However a number is given, kfk keeps it in one text, without an exponent:
  `kfk config timeout_s 1e3` answers `timeout_s = 1000`, and `92.50` is `92.5`.
- **A settings file that kfk cannot understand is an error, and is never taken for one that sets nothing.** Text
  that is not JSON, an unknown key, a value of the wrong kind or a file with nothing in it (one that sets nothing
  holds `{}`) stops every command with the file's path and the reason
  (`<path>/settings.json: ... Put it right, or move it away to start from the defaults`), because the flags that
  sessions are started with are settings. A fleet that is running is not stopped: a kfk process that is at work
  keeps the settings as it last read them and records one `settings` event (`kfk diwan` shows it once the file is
  right); diwan does no round and tries again a minute later; a node whose session ends meanwhile keeps its window
  and is restarted once the file is right; and no attempt begins and `kfk exec` starts no runner meanwhile, since
  the kfk that would be started for it would stop on the file: a runner waits, its task says what it waits for
  (`waiting: <path>/settings.json: ...`), and it goes on by itself once the file is right, at the same try. A file
  that is broken for a moment sets no task aside while it is broken, also where it breaks just after a runner has
  looked at it and the attempt's own kfk stops on it: the runner waits then as well. Only a file that is right
  again by the time the runner sees that sets the task aside, with what that kfk said; the try is not counted, and
  `kfk run <id>` goes on at it. Moving the file away puts every setting at its default,
  `node_flags` and `agent_flags` included.
- **Any editor will do, and the file may be a link.** An editor that saves by renaming (vim and nvim, as they come)
  leaves no file for a moment, and then one with nothing in it. A kfk that finds no file, or one it cannot
  understand, looks again for a moment (a tenth of a second in all) before it believes that, so it reads the file
  as it was saved, and `kfk config` writes its change into that file rather than into a file that names only its
  one setting. What stays so for longer is as above: no file sets nothing, and a broken one is its error. A
  `settings.json` that is a link (to a copy kept with your dotfiles) is read and written where it leads, and stays
  a link; kfk writes that file by making a new one beside it, so its directory must be one kfk may write in for
  `kfk config` (the error names that directory). Read only, it is read all the same. A link that leads nowhere is an error like a broken file
  (`<path>/settings.json: it is a link to <target> that leads nowhere. Put it right, ...`), never a file that sets
  nothing.
- **Upgrading: the settings move by themselves.** The first time this kfk opens a data home of an earlier version
  (the installer does it), what was set in the database is carried into `settings.json`, once; the old rows stay.
  If a file is already there, what it names stands and the rows fill in the rest. A row that is no setting of this
  kfk, or that does not fit the kind of its setting, is left behind and named in the event log (`kfk diwan`); a
  row that held no value (NULL) is left behind without a line. One thing is left to you: a diwan or a web view
  that was started before the upgrade keeps reading the old place until it is restarted, with
  `kfk diwan stop && kfk diwan start` and `kfk web stop && kfk web start`.
- **`kfk up` asks where to start when it has no directory to start in**: on the first start, when `--dir` names
  something that is not there or is not a directory, and when the saved default is not there any more. It offers,
  by number, what there is (the default, the directory you are in, making the missing directory where one can be
  made), and the path of another directory can be typed instead. `--dir` takes a full path, `~/...` (kfk reads
  the `~` itself too), or a path from the current directory such as `.`, `./app` or `../other`; the last form is
  refused when the current directory has been removed. The directory the fleet starts in is saved as the default
  (`project_dir`), and a plain `kfk up` then starts there without a question. `kfk up` does not move a node that
  is up, and says so where one stands in another directory
  (`note - cos is up and stays in the directory it was started in; ...`); such a node is started in the new
  default the next time it is started, by you (`kfk down`, then `kfk up`; `kfk swap`) or by diwan (a move to
  another account, a restart after its session ended). `kfk config project_dir <path>` stores the path made
  absolute, with a note when it is not a directory.
- **Changed for scripts: `kfk up` no longer takes the current directory by itself.** A first `kfk up` without
  `--dir` used to start in the current directory without a word. Now it asks, and reads the answer from its
  standard input, whatever that is. With nothing to read (a scheduled job, `</dev/null`, a pipe that has ended) it
  starts nothing and fails with what to do:
  `no answer: there is nothing to read one from. Say where to start: kfk up --dir <path>`. With a pipe or a file
  there, a line of it is taken as the answer (`echo 1 | kfk up` starts in the current directory). A script that
  starts kfk should pass `--dir`, and `</dev/null` where its standard input is not meant for kfk.
- **Changed for scripts: `kfk config <key>` fails for a key that is not a setting**, with exit status 1 and
  `unknown setting "<key>" (kfk config lists them)`. It used to print an empty line and succeed.
