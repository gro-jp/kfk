- **A slot that is signed in again keeps its label.** `kfk auth <slot>` on a slot that holds an account offers the
  label it has (`account label (its email) [you@example.com]:`): Enter keeps it, anything typed replaces it, and
  `--label` still answers in advance. A new account is asked for its email as before: a token from
  `claude setup-token` cannot say whose it is, and kfk leaves the sign-in to Claude Code
  ([why](docs/faq.md#why-does-kfk-auth-ask-for-the-accounts-email)).
