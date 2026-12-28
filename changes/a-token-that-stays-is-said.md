- **`kfk rm` says when the token of the account may still be in the Keychain.** Where the Keychain did not delete the entry,
  because it is locked for one, kfk said `slot 2 removed` and nothing else, and the token worked on until it expired. It now
  names the command that takes it away, and ends with status 1. `kfk notify off` says the same of the webhook.
