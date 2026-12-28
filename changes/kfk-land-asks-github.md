- **`kfk land` can ask GitHub, and knows as whom.** The new setting `land_as` says, by the owner of the repositories or
  by one of them, as which GitHub login a repository's work is to go there, and what stays out: `kfk config land_as
  'acme=me acme/secret=no'`. Nothing is named at first. A name that is no repository or owner that kfk knows is refused,
  so that a slip of the pen keeps out what you meant to keep out; and a session can keep more out, but not let more go.
  `kfk land` lists each repository with it. `kfk land --github` (`-g`) then asks GitHub, through `gh` and as that login,
  whether the branch of a finished milestone is there and how its pull request stands: open (`in review`), merged, closed,
  or without the commit on record. A public repository has to be named by itself. It asks, and sends and changes nothing.
