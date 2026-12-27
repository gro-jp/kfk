- **An API key is never handed to a session as an account's token.** A key of the Claude Console that was put by hand
  where kfk keeps a token was given to Claude Code as one, and refused at every start. Now that account counts as one
  that holds no token (`NO TOKEN` in `kfk accounts`), and its work goes to the others. Groundwork for accounts on an
  API key, which kfk does not have yet: the store records of what kind an account is, and of every attempt where its
  session said it had its key from.
