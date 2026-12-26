- **A task's check no longer inherits an API key from your shell.** The docs said that `ANTHROPIC_API_KEY`,
  `ANTHROPIC_AUTH_TOKEN` and every `CLAUDE_CODE_*` variable of the calling shell are dropped from nodes, agents,
  checks and `kfk as`. For a check only the account's token was: a key or a gateway's token in your shell
  reached the checks of what that shell started (`kfk run`, `kfk exec` and `kfk task done` typed there, and the
  loops that `kfk up` starts again), each a command that an orchestrator wrote. A check now loses these too. One
  whose tests need a key of their own has to get it another way, a file it reads or a secrets tool it calls
  ([Tasks and checks](docs/tasks-and-checks.md#writing-the-check)).
