- **The web view stays quick with thousands of tickets.** Measured in Chrome with 5,000:
  - *Goals*: the page holds what is open and no more; what a ticket holds is fetched when it is opened. It loads
    in 0.2 s (it took 2 s, and froze for seconds at every refresh once anything was open), and a goal opens in
    0.1 s. A refresh that changes nothing rebuilds nothing. With everything expanded the tree does hold
    everything, and is then refreshed less often.
  - *Grid*: the server filters, sorts and cuts the rows, 200 at a time, with **Show 200 more** and **Show all**.
    It loads in 0.3 s (it took 9 s) and sorts in 0.3 s (it took 2.5 to 4.5 s). The filter looks through every
    ticket, and the address follows the view (`/grid?q=...&sort=...&dir=desc&n=...`), so it can be kept or passed
    on. Kinds now sort from goal to sub task and states in the order of the board.
  - Reading every ticket from the store is three times as quick.
  Both pages still work without the page script, through ordinary links and a form.
- **The pages can be read without seeing them.** Every table has a name; headings go down one level at a time (the
  lanes of the board and the blocks of a ticket's page were a level too deep); and a ticket that opens in the
  drawer takes the keyboard focus, so that a screen reader says what opened and the next Tab is inside it (before,
  the drawer could only be reached by tabbing through the rest of the page). An automated pass in Chrome
  (accessibility tree, keyboard order and visible focus, contrast in the light and the dark scheme) finds nothing
  else; nobody has listened with a screen reader yet.
- The pages no longer ask for an icon that is not there.
