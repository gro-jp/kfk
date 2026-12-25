- **A ticket that was reopened no longer looks as if it still waited for you.** `kfk task block --result "needs
  owner: ..."` puts a question in front of the owner, and `kfk task reopen` after the answer left that question on
  the ticket as its result (on one fleet 19 tickets that were to do still said `needs owner`). The question is now
  taken off when the ticket is reopened, or closed without a new result, and kept among its notes (`it had asked:
  ...`). Tickets that an older kfk reopened keep what they say; `kfk task set <id> result=` clears one.
