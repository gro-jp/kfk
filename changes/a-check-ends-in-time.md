- **`kfk check` and `kfk auth` no longer wait without end for Claude Code.** The small call that says whether a token works
  has 60 seconds; then it is stopped, with everything it started. It could also wait for something that Claude Code had left
  running. A call that fails now says why, as in `slot 2: call failed (no answer in 60s)`, where it said only that it was
  not an auth error.
