- **`kfk up` starts again only the loops it should.** It started every loop of `kfk exec` on record whose process
  was gone, whatever ended it: one that you had killed by hand came back with the next `kfk up`, however long
  after. Now `kfk down` marks the loops it ends, and `kfk up` starts again those, the ones that went with the
  machine (a loop whose process started before the machine did), and the ones that went with the whole fleet
  (nothing took the fleet down and nothing of it is left, no node, keeper or loop: a logout ends everything, and
  is no restart of the machine). A loop that ended by itself is not started again: kfk says so, names the ticket,
  and takes its record off; `kfk exec <ticket>` starts it. `kfk down` on a fleet that went as a whole keeps its
  loops for `kfk up` too. After a `kfk down` of v0.0.19 to v0.0.21, which marked nothing, every loop that is gone
  is started again, as before.
- **`kfk down` lets a runner say its last word.** A runner whose attempt had just ended as an error, or at a usage
  limit, could have its task taken from it before it had set the task aside or taken the attempt off the count:
  the task went back to the queue as if nothing had happened, and was run again after `kfk up` although kfk could
  not run it. Such a task is now left to its runner for up to ten seconds, and `kfk down` waits that long for it.
- **A loop passes over a task that cannot run yet.** A task with no spec, no definition of done or no check ended
  the loop that met it, and with it the work on every other task under the ticket. `kfk exec` refuses to start a
  loop over such a task, but one could be added while the loop ran, and a loop that `kfk up` starts again is not
  checked. The loop now leaves it as `todo` and runs the rest; it is run once it is whole.
