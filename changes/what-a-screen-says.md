- **diwan no longer takes words that a node prints for a limit, a dialog or a refused sign-in.** It read "You've hit
  your limit" anywhere on a node's screen: in the output of a command, in an answer, in a message, typed in the input
  box. The node was then noted as at a limit and its account asked, and where the account gave no answer the node was
  restarted on another; the words of a sign-in or trust dialog put it under "Needs you", and after three minutes in
  Slack where notices are on. Now a limit and a refused sign-in count only as Claude Code draws them, a line of their
  own with nothing after it, and a dialog only where it stands in place of the input box.
- diwan sees a limit also when something is typed below it and not sent. Claude Code writes the node's name on the rule
  above the input box, which diwan did not know for the box: it took what was typed for a message that was sent, and
  the limit for one that was over. Limits named by more than one word ("Quill 7") are read too.
