- **diwan no longer takes words that a node prints for a usage limit or a refused sign-in.** It read "You've hit your
  limit" and "Please run /login" anywhere on a node's screen: in the output of a command, in an answer, in a message,
  typed in the input box. The node was then noted as at a limit and its account asked, and where the account gave no
  answer the node was restarted on another; or it stood under "Needs you" for a sign-in that nothing was wrong with,
  and after three minutes in Slack where notices are on. Now they count only as Claude Code draws them, a line of
  their own, and only while the node has not gone on. The words of a dialog (folder trust, bypass-permissions mode,
  sign-in) count only while the input box is not there.
- diwan sees a limit also when something is typed below it and not sent. Claude Code writes the node's name on the rule
  above the input box, which diwan did not know for the box: it took what was typed for a message that was sent, and
  the limit for one that was over. A full context ("Context limit reached") is no longer taken for a limit of the
  account.
