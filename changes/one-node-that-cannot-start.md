- **A node that tmux does not start holds up no other, and is started again.** Where tmux refused to start the window
  of a node, diwan's whole round ended there, and the other nodes were not looked after for a minute; a node that was
  to get a new session could be left without one; and `kfk up` ended before it had started the rest of the fleet, diwan
  among it. Now both go on with the other nodes and say what tmux said, and a later round of diwan starts the node.
  Such a refusal is not counted as one of the three restarts within the hour.
