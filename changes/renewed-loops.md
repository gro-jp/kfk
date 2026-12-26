- **A loop of `kfk exec` goes on as the kfk that is installed.** A loop runs for as long as its ticket has work,
  and until now it stayed the kfk it was started as, whatever was installed since. It took no fix that was made to
  it, and a setting that came with a later kfk stopped it: it could not read a settings file that named the new
  key, and started nothing while it could not (on one fleet two loops stood still for eight hours, with nothing
  on their tickets). A loop now knows which file it was started from and looks at that path in every round. Another file
  that has stood there for two seconds is asked whether it takes the loop over (`kfk _exec <ticket> <jobs> --fits`,
  answered with `kfk <version> takes the loop over`) as soon as none of the loop's runners is at work, and is then
  put in the place of the loop's process: the same process, on the same record, so `kfk down`, `kfk up` and a
  `kfk exec` that waits for it see no difference. The ticket says so (`exec-renewed`, with the version). A file
  that does not give that answer (an earlier kfk, one that cannot read the settings file, a file that is no kfk)
  is not gone on as: the loop stays the kfk it was and says why (`exec-not-renewed`). What stays as it was: a
  runner is the kfk it was started as until its task has its verdict, and the keeper, the web view and the nodes
  are started again by hand after an upgrade ([Architecture](docs/architecture.md#processes)).
- **Upgrading:** loops that a kfk of before v0.0.28 started do not do this. After this upgrade, end each of them
  once when none of its agents is at work, and start it again: `kill` the process `kfk _exec <key> <jobs>`, where
  `<key>` is what `kfk task show <ticket> --json` gives as `key` (not the number in the ticket's label), then
  `kfk exec <ticket> --detach`, with `--jobs <jobs>` if that number is not 0
  ([Troubleshooting](docs/troubleshooting.md#tasks)). Until then, set no key that their kfk does not have.
