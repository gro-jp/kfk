- **A node that is at work is not started a second time where tmux does not show it.** kfk took a node for gone as soon
  as tmux showed no window of it. That is so for a moment where the machine can start no process, and for as long as kfk
  asks another tmux than the one the fleet is on (another `tmux_session` or `KFK_TMUX_SOCKET`): diwan or `kfk up` then
  started a second node on the same session, and `kfk down` put nodes on record as stopped that went on working. Now kfk
  looks at the node's process as well, known by its id and when it started. While that is alive the node counts as
  `unknown`: diwan leaves it as it is and says so once, `kfk up`, `kfk down` and `kfk swap` change nothing and name the
  processes, and a notice, where you have set a place for it, says that and not that the fleet is down. It holds for
  nodes from their next start on.
