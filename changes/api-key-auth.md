- **`kfk auth --api-key` takes an API key of the Claude Console**, for a pool that is not on subscriptions alone. kfk
  asks for the key without showing it, says who pays, tries it with one small call, and keeps it in the Keychain.
  `kfk check <slot>` asks it again. **Nothing runs on a key yet**: agents on one come next, and nodes after them. Both
  commands are for you alone: a node, an agent or a session of Claude Code is refused.
- **A key or a token that is typed as a word of a command is refused and not repeated**, in `kfk auth`, `check`,
  `label`, `on`, `off` and `rm`: it would stay in your shell's history.
- Upgrading: a kfk whose `kfk accounts` has no column `kind` does not know what kind of account a slot holds. Before you
  go back to such a version, take an account on an API key out with `kfk rm`.
