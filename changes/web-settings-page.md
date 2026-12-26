- **The web view has a Settings page** (`/settings`): the 26 sizes, limits, waits and intervals kfk goes by
  (every setting that is a number but `pg_port`, which names a socket), under the headings of the configuration
  guide, each with its value and what it counts, whether the settings file names it or it is at its default, what
  it does, and when a change of it applies. A setting whose change reaches a task that is waiting or a node that
  is up says so, and a row says which number kfk goes by where that is not the one that is written (the whole
  part of a number that is not whole; 1 where less is written for a time limit, for the pause between two runs of
  a check or for diwan's wait between rounds; 0 where less is written for the time a check may go on saying "not
  yet"). Under `node_fresh` the page works out what the numbers come to: by
  the settings alone for cos and for an orchestrator that start from now on, and, for each node that is up and
  goes by other numbers, where its session is in fact replaced, since a node keeps the size it was started with
  and no model compacts later than where it ends.
  The page shows, and changes nothing: a setting is changed with `kfk config <key> <value>`. The extra flags that
  nodes and agents are started with, tools, models, paths, addresses, ports and the settings that are on or off
  are not on it. In English, Japanese and Turkish.
- **A task whose check says "not yet" names the pause that is taken.** With `check_retry_s` below 1 its ticket
  said "kfk runs it again every 0s" while kfk waited a second between two runs; it now says the second, and a task
  set aside after a `check_wait_s` below 0 says "after 0s". The least kfk goes by for such a setting is kept in
  one place, which the Settings page asks too.
- **`kfk config` marks a key that the file names at its default** (`(set; the default too)`). Such a key stays
  where it is when a later kfk has another default, which the list did not show.
