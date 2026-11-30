- **A click on a ticket right after the page refreshed no longer leaves the page.** For a moment after the goals
  tree (or any part that refreshes itself) was replaced, its links were not yet wired up: a click then followed
  the plain link to the ticket's own page instead of opening the drawer. What is new now works from the moment it
  is shown.
- **The web pages are checked in a real browser on every change.** The page script ran only in a browser and had
  no test in the repository; the checks that found its bugs lived outside it. `tests/browser.sh` now drives
  headless Chrome through the goals tree, the drawer, the board, the grid (also with 5,000 tickets) and an
  accessibility pass, and CI runs it on every pull request. The checks that need a real Claude Code session
  (work outliving the session that started it; a pilot with real agents) are in `tests/manual/`, run by hand.
