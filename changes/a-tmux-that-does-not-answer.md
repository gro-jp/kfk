- **A tmux that hangs no longer holds up kfk.** kfk waited for every answer of tmux without a limit, so a tmux server that
  hangs (on macOS that happens when the system opens no new terminals) hung diwan, `kfk status` and the web view with it.
  A question to tmux now has 10 seconds, and one that starts or ends a window 30; a process that got no answer sends no
  other question while that one waits, so a status over many nodes waits once. That tmux does not answer is never taken for a fleet that
  is down or a node that is gone: `kfk status` and the web view say `unknown`, diwan looks at no node in that round and
  goes on with the rest, the commands that would start, stop or move a node change nothing and say why, and a notice,
  where you have set a place for it, says that tmux gives no answer. A window that tmux was told to open when it stopped
  answering comes up once it goes on (tmux carries the order out), so that node counts as one that starts and is not
  started twice.
