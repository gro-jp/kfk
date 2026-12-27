- **A terminal in the web view shows its node or ends.** Two rare cases let a terminal type into another node,
  cos as a rule. Where a node was stopped in the moment its terminal opened, the terminal stayed, on the window
  that the fleet's session showed, and what was typed went to that node. And where your tmux configuration says
  `detach-on-destroy off`, a terminal whose node was stopped was moved to the fleet's own session instead of
  ending. The terminal's tmux session is now given the node's window before the browser is attached to it, and
  ends with its node whatever that option says: a terminal that cannot show its node ends at once and leaves
  nothing behind.
- The web guide said that a terminal disconnects when diwan starts its node again. It does not: it stays and
  shows the new session, and disconnects when the node is stopped. The guide says so now.
