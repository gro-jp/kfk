- **kfk asks every account before it places a node, and leaves one that is full for the node's model.** Requests
  on fable count against a window of fable's own beside the weekly one, and when that window is full Claude Code
  says "You've hit your Fable limit" though the weekly window has room. kfk never saw that window: a node's status
  line has only the general windows, and `kfk check` asked on haiku. So cos was kept on, and restarted on, an
  account that was full for fable, and stopped there. Now `kfk up`, `kfk orch start`, a restart by diwan and
  `kfk swap <seat>` without a slot first ask every account that is on and holds a token, with one small request
  on the node's model (about 400 input tokens, 8 at a time, each for at most 30 s and all for at most 60 s; an
  answer younger than `probe_fresh_s`, 600 s, is used as it is). A node keeps its account while that has room,
  and goes elsewhere when it is full, when its token is refused, or when another account has 10 points more room
  or fewer other nodes on it. `kfk up` says what it asked and where a node went:
  `kfk: cos goes to slot 2 (wk 20%, wk fable 5%); it was on slot 0, which is full for fable until Sat 18:00`.
  When no account answers (an older Claude Code that does not know the options of the call), nothing is moved,
  and kfk says why. Agents are chosen as before.
- **diwan asks while nodes run, and moves a node on what its account answers.** Each round, after it has seen to
  the nodes, it asks the account each running node runs on again once its answer is older than `probe_fresh_s`,
  and every other account about the models of the running nodes every `probe_every_s` (1800 s; `0`: never), at
  most 8 accounts in a round. A question costs a small request on that model, and one to an account whose weekly
  window has reset starts its new window. When a node's screen shows a limit ("You've hit your Fable limit", and
  the question after it, which diwan did not recognise before) or its account is at `node_max_util`, diwan asks
  the account the node runs on first (always when the limit first shows on the screen; after that,
  `probe_fresh_s` after an answer that was served while the limit was on the screen or at `node_max_util`, and a
  minute after any other; its log says so) and moves the node when the account is at the limit after that; the
  screen alone moves it only when no account has answered about the node's model lately, and then not to one
  whose token was just refused. The node goes to an account that answered with room, or stays; a running node
  that stays keeps the question on its screen until it is answered, and when every account has said how it
  stands, every account is asked for it again at most every `probe_every_s` (not by itself when that is `0`; one
  that was not asked in time, or gave no answer, is asked again sooner). A running node whose account has room is
  not moved. A limit counts only while it is the last thing on the screen, or the question after it stands below
  it before anything else: a node that is resumed draws its old conversation again, a limit it hit included, and
  `kfk up` and diwan no longer take that for a limit. A limit that comes while diwan may not restart a node (3
  times an hour) is noted so in `kfk status`, and its account is asked as soon as diwan may.
- **An error of the API for too many requests is not taken for a full account.** A question that ends with a 429
  or "rate limit" error which names no usage window says nothing of how full the account is, and is counted as no
  answer. Before, the account would have been marked full for a quarter of an hour, and a node moved off it.
- **Of two windows that are as full, the one that resets later counts** for when an account is free again: an
  account whose five hours at 100% end in two hours, but whose week refused the request for six days, is free in
  six days. The order of full accounts and the time kfk names follow it.
- **A slot you name pins the seat there.** `kfk swap cos 4` and `kfk seat set cos 4` put cos on slot 4 and keep it
  there while that account has room for it; when the account is full, cos is moved and the pin is off.
  `kfk seat auto <seat>` takes the pin off, and so do `kfk swap <seat>` without a slot and `kfk rm` of the account.
  `kfk seat ls`, `kfk status` and `kfk up` show a pinned seat's slot as `4 pinned`. A node that runs on another
  account than the slot set for its next start (`kfk seat set`, `kfk swap -n`) goes there when diwan finds it at a
  limit where it runs, if the slot has room: `cos goes to slot 4, which was set for it; it ran on slot 2, which is
  full for fable until Sat 18:00`.
- **`kfk check -m <model>`** (`--model`) asks on that model, as kfk asks before it places a node, and keeps the
  answer: `slot 0: ok | wk 20%, wk fable 5%`, `slot 1: full for fable until Sat 18:00`, `REJECTED`,
  `call failed (<why>)`, or `not asked: <why>`. Without it, `kfk check` is as it was.
- An account whose turn did not come in the 60 seconds all the questions have is not asked, is not put on record,
  and is asked the next time (`2 were not asked`). Stopping kfk while it asks (Ctrl-C on `kfk up`,
  `kfk diwan stop`) stops the questions with it.
- A slot that is named (`kfk swap`, `kfk seat set`) must be on, as it must hold a token; a seat that is put on
  another account as its node starts (its slot was turned off later, or lost its token) is pinned no longer.
  `kfk swap <seat>` without a slot that finds no other account changes nothing, its pin included.
- A window of one model family is named by the family everywhere: `wk fable` in `kfk accounts` and `kfk seat ls`,
  `week · fable` in the web view.
- **A Keychain that is locked is no longer taken for one without tokens when a node is placed or started.** kfk
  says so, moves no seat and takes no pin off, and starts no node: before, a node was put on another slot and
  started without a token, on the saved login. `kfk up` says `cos is not started without its token`,
  `kfk orch start` is refused, and diwan does not restart a node that is gone until the store can be read. A node
  whose window starts just as the store becomes unreadable waits in it, says why, and starts once it can be read.
  With every account off no token is read to place or start a node, and nodes run on the saved login as before.
