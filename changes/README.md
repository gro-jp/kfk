# What the next release will say

A pull request says what it changes for a user in a file of its own here: `changes/<any-name>.md`, written as it
should read in the changelog (a list item, or a few). The release job gathers these files into the new version's
section of [`CHANGELOG.md`](../CHANGELOG.md) and removes them. Nobody edits the changelog by hand, so two pull
requests never meet in it. See [Releasing](../docs/development.md#releasing).
