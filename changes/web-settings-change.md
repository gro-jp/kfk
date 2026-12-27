- **The Settings page of the web view can set the numbers it shows.** `kfk config web_settings on` gives each of
  the 26 number settings a field with a **Set** button, and a **Default (N)** button where the settings file names
  the setting. A number is whole, in plain digits and within limits of its own, which stand under the field and in
  the web guide; `kfk config` and the file go on taking any number. A number that is in force already is not
  written, so a default typed into the field of a setting that the file does not name does not hold that setting
  against the default of a later kfk. The answer to a press is the whole list again, with one line in the row of
  the setting: what it is now and what it was, that nothing was changed, or why the number was not taken.
- **The switch is off unless you turn it on**, and it is apart from `web_actions`, so an upgrade brings no new
  button by itself. With the switch off the page only shows, and names the command. Turning it off holds from the
  moment `kfk config web_settings off` answers: a press that was still on its way is refused. The rule is that of
  the pause and resume buttons: the web view listens on this machine, and the request names this machine and comes
  from the page's own script. No page can turn the switch on, and none can set a flag, a tool, a model, a path, an
  address or another switch.
- **Each change from the page is on record**: an event of the kind `config`, which the History page lists, and
  `kfk diwan status` among its last ten events ("max_agents 12, set in the web view (it was 8)"). `kfk config` and
  a change in the file leave no event, as before.
- **Before you turn the switch on after the upgrade**, start the keeper and the web view again (`kfk diwan stop`,
  `kfk diwan start`, `kfk web stop`, `kfk web start`). Then wait until every task that was running at the upgrade
  has its verdict; or, in place of the waiting, run `kfk down --finish` and `kfk up`. A kfk from before this
  version cannot read a settings file that names `web_settings`, and the runner of a task is the kfk it was
  started as. A task that such a runner still holds says `waiting: ... unknown setting "web_settings"`, and the
  work under its ticket stands still until that runner is ended ([Troubleshooting](docs/troubleshooting.md#tasks)).
  The file is right: leave it where it is.
