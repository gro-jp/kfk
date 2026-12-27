- **An agent can run on an API key inside kfk, though nothing gives it one yet.** This is groundwork: no command says
  yes to paying for a key, and no agent is started on one. What is there: the store keeps an owner's yes, up to an
  amount in dollars, and counts what agents have cost since, on the high side where Claude Code gave no cost. An agent
  on a key is given it by the helper alone, and sends it to the address that was agreed to, whatever your shell or the
  repository it works in names. A busy server leaves the key alone for a while; a key that is refused is turned off, and
  the task is not failed for it.
- `kfk check <slot>` asks an API key the way an agent on it would: without your `ANTHROPIC_CUSTOM_HEADERS`.
