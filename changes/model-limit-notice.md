- **A node at a model's usage limit is moved.** diwan did not recognise Claude Code's notice when it named the model,
  and the node stood still for hours. It now reads the notice with any model name, asks the
  node's account, and moves the node to an account with room, at most three times an hour. When the account gives no
  answer (or is not asked, the node having had its three restarts), diwan marks it full for that model family until
  the reset the notice names (an hour when it cannot read one, at most eight days): no node or agent of that family is
  put on the marked account meanwhile, and `kfk accounts` and the web view show the mark.
- **A node that only prints the words of a notice is left alone.** diwan took them anywhere at the end of a screen,
  and restarted and moved a node that had quoted them. A notice now counts only when an idle node's transcript ends
  on it, and the old notice drawn again after a restart does not count. Trust, bypass-permissions and sign-in-method
  dialogs are read only where they replace the input box.
