- **A terminal in the web view shows its node or ends.** Three rare cases let a terminal type into another node, cos
  as a rule. Where a node was stopped in the moment its terminal opened, the terminal stayed, on the window that the
  fleet's session showed. Where your tmux configuration says `detach-on-destroy off`, a terminal whose node was
  stopped was moved to the fleet's own session instead of ending. And where two windows of the fleet were swapped by
  hand (tmux's window menu offers it), a terminal went on with the window that had come to its node's place. The
  terminal's tmux session is now given the node's window before the browser is attached to it, ends with its node
  whatever that option says, and is ended by the web view as soon as tmux says that it shows another window. A
  terminal that cannot show its node ends at once and leaves nothing behind.
- The web view opens terminals one at a time. Where several are opened in one moment macOS can refuse one, or leave
  the process that asked for it hanging.
- The web guide said that a terminal disconnects when diwan starts its node again. It does not: it stays and
  shows the new session, and disconnects when the node is stopped. The guide says so now.
