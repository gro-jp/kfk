- **diwan can tell you when the fleet as a whole is in trouble.** `kfk notify slack` asks for a Slack webhook of
  yours (without showing it, or from standard input), keeps it in the Keychain and sends a line to try it. From
  then on diwan posts one line there when the tmux session is gone while nodes were to run, when a node is at a
  usage limit and no other account has room for it, and when a node cannot start or waits for what only you can
  give (a trust dialog, a sign-in). Each trouble is said once, when it has lasted three minutes (`notice_after_s`),
  and never twice within an hour. A line names seats and never a ticket. It is off until you turn it on
  (`kfk notify off` turns it off again and forgets the webhook), and it is the one request to a network that kfk
  makes itself: `curl` is given the webhook on its standard input. diwan cannot say that the machine went down, or
  that diwan itself was stopped.
