- **A node that is stopped takes its own web terminals with it, and no other.** With terminals of several nodes
  open, in tabs or windows, stopping one of the nodes could end the terminal of another one, while its own stayed
  and went on with a node that was still running, cos as a rule: what was typed there went to that node. The tmux
  command that ends a terminal did not say whose, and tmux then takes the session that was used last. It names the
  terminal's own session now.
