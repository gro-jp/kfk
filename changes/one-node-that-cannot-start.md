- **A node that tmux does not start is started again, and holds up no other.** Where tmux refused to start the
  window of a node, diwan's whole round ended there: the other nodes were not looked after for a minute. And a node
  that was to get a new session could be left with none, or go on with the old one, which kfk no longer knew. Now
  the round goes on with the other nodes and writes what tmux said to its log, and a later round starts the node.
  Such a refusal is not counted as one of the three restarts within the hour.
