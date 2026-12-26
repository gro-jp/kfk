- **The Settings page of the web view can set the numbers it shows.** `kfk config web_settings on` gives each of
  the 26 number settings a field with a **Set** button, and a **Default (N)** button where the settings file names
  the setting. A number is whole, in plain digits and within limits of its own, which stand under the field and in
  the web guide; `kfk config` and the file go on taking any number. A number that is in force already is not
  written, so a default typed into a field does not hold the setting against the default of a later kfk. The
  answer to a press is the whole list again, with one line in the row of the setting: what it is now and what it
  was, that nothing was changed, or why the number was not taken.
- **The switch is off unless you turn it on**, and it is apart from `web_actions`, so an upgrade brings no new
  button by itself. The page then only shows, as before, and names the command. The rule is that of the pause and
  resume buttons: the web view listens on this machine, and the request names this machine and comes from the
  page's own script. No page can turn the switch on, and none can set a flag, a tool, a model, a path, an address
  or another switch.
- **Each change from the page is on record**: an event of the kind `config`, which the History page and
  `kfk diwan status` list ("max_agents 12, set in the web view (it was 8)"). `kfk config` and a change in the file
  leave no event, as before.
- After the upgrade, start the keeper and the web view again before you turn the switch on (`kfk diwan stop`,
  `kfk diwan start`, `kfk web stop`, `kfk web start`): a kfk from before this version cannot read a settings file
  that names `web_settings`.
