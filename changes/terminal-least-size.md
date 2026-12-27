- **A web terminal has at least 80 columns and 24 rows.** A node has one screen, at the size of whoever was active
  on it last, and keeps that size when they leave. So a terminal in a small window made the node itself small, down
  to 20 by 5, where Claude Code has no room and diwan can miss what it reads the screen for. Where a window has no
  room for 80 by 24, the terminal's box scrolls. A terminal page that was open before this update asks for the old
  sizes: load it again.
- **The edges of a web terminal are in sight again.** Every terminal had two columns and most of a row more than its
  box: the right edge and the last line, where Claude Code writes its status, were cut off. A terminal now takes
  what its box has room for.
- While a window is being dragged, its terminals no longer resize their nodes at every step, only to the size the
  window ends with.
