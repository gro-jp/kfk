- **`kfk auth` finds the slot itself.** With no slot named, the account goes into the next free slot: the lowest
  number that holds no account (a slot that `kfk rm` emptied is filled again before the pool grows).
  `kfk auth <slot>` still writes the slot it is given, whatever it holds: that is how an account is signed in again,
  or replaced. A slot that holds a token without an account (another data home's, or what a deleted one left in the
  Keychain) is passed over and named, never written over; and when another `kfk auth` fills the chosen slot during
  the sign-in, the account goes into the next free one, so two that are added at once never share a slot.
- When storing fails after a browser sign-in, `kfk auth` now says where the kept transcript is and how to retry
  from it, as it did for the failures before that point.
