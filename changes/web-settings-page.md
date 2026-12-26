- **The web view has a Settings page** (`/settings`): the 26 settings that are a number (sizes, limits, waits and
  intervals), under the headings of the configuration guide, each with its value and what it counts, whether the
  settings file names it or it is at its default, what it does, and when a change of it applies. A setting whose
  change reaches a task that is waiting or a node that is up says so. Under `node_fresh` the page works out where
  a session is in fact replaced: for cos and for an orchestrator that start from now on, and for each node that
  is up and goes by other numbers, since a node keeps the size it was started with and no model compacts later
  than where it ends.
  The page shows, and changes nothing: a setting is changed with `kfk config <key> <value>`. Flags, tools,
  models, paths and the settings that are on or off are not on it. In English, Japanese and Turkish.
- **`kfk config` marks a key that the file names at its default** (`(set; the default too)`). Such a key stays
  where it is when a later kfk has another default, which the list did not show.
