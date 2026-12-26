- **A loop that could not be put on the installed kfk says so in its log too.** In v0.0.28, where the kfk that is
  installed answered that it takes a loop over and then could not be started, the loop's log ended with "this loop
  goes on as the kfk that is installed now", and the reason was on the ticket only (`exec-not-renewed`). The log
  now says that the loop stays the kfk it was, and why.
- **After an upgrade, `kfk down --finish` and then `kfk up` puts the whole fleet on the installed kfk.** The
  installer's hint and Troubleshooting now name that way first: it needs no key, no process id and no `--jobs`,
  because `kfk up` starts every loop again with the limit on its record. The loop-by-loop way stays, for a fleet
  whose nodes are to stay up. Troubleshooting also says that a runner ended by hand counts as a runner that died,
  and what to do where a loop is gone.
