# Security

kfk starts AI sessions that read and change your code and run shell commands, without a person approving each
step. Read this page before you point it at anything you care about.

## What sessions are allowed to do

By default every node and every agent is started with `--dangerously-skip-permissions`. That means:

- they run any shell command, and read and write any file your user account can, **without asking**;
- they have your network access, your SSH keys, your cloud credentials and whatever else your shell has;
- a prompt injection in a file, a web page or a dependency that an agent reads can become a command it runs.

This default exists because an unattended agent that stops to ask a question nobody is there to answer cannot
finish. It is a real trade. To reduce it:

- **Narrow the flags.** `node_flags` and `agent_flags` are yours to set
  ([Configuration](configuration.md#flags-passed-to-claude-code)). They are kept in the settings file
  (`<data home>/settings.json`, or the file that a link of that name leads to: `~/.config/kfk/settings.json`
  after an install). kfk stops with an error on a settings file it cannot understand, an empty one
  included, and does not fall back to the defaults, so a slip in the file, or a write of it that was cut short,
  does not widen what sessions may do. `settings.json` of the data home moved away or deleted is not an error:
  that is the way to start over, and both flags are then at their default again, `--dangerously-skip-permissions`.
  So taking it away widens what sessions may do if you had narrowed the flags: set them again before anything
  starts. After an install it is the link in the data home that does this. The file in the config directory
  taken away leaves a link that leads nowhere, which stops kfk and widens nothing. The link and the file are
  ordinary files of yours: a session that can run shell commands can change or remove them, as it can run
  `kfk config`.
- **Run kfk as a user that has little.** A separate macOS user, a virtual machine or a container limits what "any
  file your user can" means.
- **Keep secrets out of reach.** Do not leave production credentials in the environment or the repository that
  agents work in.
- **Review before it leaves the machine.** Milestones deliver branches that kfk does not push, not deploys. Tasks say
  "do not push" unless the spec says otherwise, but that is an instruction to a model, not a control.
- **Write checks that cannot be gamed cheaply**, and review the diff, not just the check.

What kfk does on its side:

- Each agent works in its own git worktree on its own branch, so parallel agents do not overwrite each other and
  nothing lands on your main branch by itself. A worktree is not a sandbox: an agent can still reach outside it.
- Sessions get a clean environment: `ANTHROPIC_API_KEY`, `ANTHROPIC_AUTH_TOKEN` and every `CLAUDE_CODE_*` variable
  of the calling shell are dropped, and so are the variables that point git at a repository (`GIT_DIR`,
  `GIT_WORK_TREE`, `GIT_INDEX_FILE`, `GIT_COMMON_DIR`, `GIT_OBJECT_DIRECTORY`), from nodes, agents, checks and `kfk
  as`. Other variables in your shell are inherited.
- Checks run without the account token in their environment, and without the `ANTHROPIC_API_KEY`,
  `ANTHROPIC_AUTH_TOKEN` and `CLAUDE_CODE_*` variables of whoever started the work
  ([Tasks and checks](tasks-and-checks.md#writing-the-check)). That keeps a tool in a check from using such a key
  unasked; it is no wall: other variables are inherited, and a check runs as you.

## The folder trust dialog

Claude Code asks whether you trust a folder the first time it runs there. kfk never answers that dialog, and never
pre-accepts it. It tells you a node is waiting (`kfk status`, the web view) and you accept it yourself with
`kfk attach`. The same goes for the one-time bypass-permissions warning and for sign-in prompts.

## Account tokens

- A token is minted with `claude setup-token` and stored in the **macOS Keychain** (service `kfk`, account
  `slot<N>`). It is not in the kfk database and not in any file kfk writes.
- It is written to the Keychain through standard input of the `security` tool and handed to sessions through the
  environment. It never appears in a process's argument list.
- During `kfk auth`, the sign-in is recorded to a file in the data home so the token can be read back. The file is
  made readable only by you and is deleted as soon as the token is stored. If storing fails, the file is kept and
  kfk prints its path so you can retry; delete it afterwards.
- `kfk label <slot> <email>` writes the comment of the Keychain entry, where the account's label is kept, and
  nothing else of it. The token is not written: it is read before and after, only to see that it is the same.
- `kfk rm <slot>` deletes the Keychain entry. It does **not** revoke the token: revoke it from the account's own
  settings if it may have leaked.
- The Slack webhook of the notices, if you set one (`kfk notify slack`), is kept the same way, in an entry of
  its own (account `slot9000000`): read from standard input, never in an argument list, a file or a log.
  `kfk notify off` deletes the entry.
- Any process running as you can ask the Keychain for these entries, and any session on an account holds that
  account's token in its environment. A session that can run shell commands can therefore read its own token.
- `KFK_TOKEN_FILE` stores tokens in a clear-text JSON file. It exists for the test suite. Do not use it for real
  accounts.

### An API key

An [API key](accounts.md#an-api-key) is kept as a token is, in the same place (service `kfk`, account `slot<N>`), and
costs money when it leaks. On top of what holds for a token:

- It is read without being shown at a terminal, or as one line of standard input. A key or a token among the words of
  `kfk auth`, `check`, `label`, `on`, `off` or `rm` is refused, and not repeated.
- When you enter it, it is tried before it is stored: it is then in the environment of one `claude` process, which has
  no tools, no MCP servers and an empty configuration of its own, and ends within 30 seconds.
- Once it is stored, it is in no environment and no argument list. Claude Code asks for it through its
  `apiKeyHelper`, which is `kfk _key <slot>`. That command gives it to no terminal and to no command that a session
  of Claude Code runs, also not through `kfk as`. This stops the careless case only: as with a token, any process
  running as you can ask the Keychain itself.
- It is taken out of all that kfk repeats of what Claude Code said, and it is not in the kfk database or an event. Where
  the address that an agent's requests go to repeats the key in an answer, it is covered in the files of that run once
  the agent has gone; the log archive, if you use it, may have copied it before.
- It is sent where Claude Code sends its requests. Where `ANTHROPIC_BASE_URL` is set, kfk names that host before it
  uses the key. None of the headers in your `ANTHROPIC_CUSTOM_HEADERS` is sent with a key that is stored (while you enter
  one, all but `x-api-key` are): they can hold a secret, and would have to stand in an argument list. A gateway that
  needs one takes no key of kfk's.
- An agent works in a repository, whose own `.claude/settings.json` can name another address for Claude Code's requests,
  or a credential to send beside the key. For an agent on a key kfk names the address and empties those credentials on
  the command line, which goes before a repository's settings. Settings that an organization manages go before those of
  the command line: they can name another address, and kfk does not see it.
- **It is paid for only after your yes** (`kfk on <slot> --usd <dollars>`), which a node, an agent or a session of Claude
  Code cannot give. This too stops the careless case only: an agent that runs as you without permission prompts could
  write to the database of kfk, or leave out what marks it as a session. Within your yes, any task can use it up. The
  amount bounds it by an estimate ([what agents may spend](accounts.md#what-agents-may-spend-on-it)).
- `kfk rm <slot>` deletes the entry and does not revoke the key: that is done in the Claude Console. The spend limit
  there is the only bound on what a key that leaked can cost, and the one bound that nothing on this machine can move.

Using several accounts is your responsibility: make sure it is allowed by the terms that apply to them.

## The web view

- No authentication, no TLS.
- Listens on `127.0.0.1` by default. Bind it elsewhere only behind something that authenticates.
- Three things on the pages change something. The terminal of a node (`/ws/node/<seat>`) types into that node's
  session, and nodes run with the permissions described above. The pause and resume buttons
  (`POST /item/<label>/...`) hold and release a ticket, and can stop the agents at work under it. The fields of the
  Settings page (`POST /setting/<key>/...`) set a number setting, and are there only after
  `kfk config web_settings on`. Everything else only shows.
- A terminal is served only when all of this holds: `web_shell` is not `off`; the server listens on a loopback
  address; the request's `Host` names this machine (which defeats DNS rebinding); and its `Origin`, when a browser
  sends one, is the web view itself (which stops other sites' pages). Otherwise the answer is `403` and the reason.
- A terminal shows the node it was opened for, or it ends. Its tmux session is given that node's window before the
  browser is attached to it; it ends when the window goes and when the viewer switches windows, whatever the tmux
  configuration says about a client whose session ends (`detach-on-destroy`). tmux also names the window that the
  terminal shows, before it draws it, and the web view ends the terminal at any other name: where the fleet's
  windows are swapped by hand, nothing of the other window is passed on. Two things are outside this. A viewer can
  take a terminal to another tmux session with the tmux keys for that (the prefix, then `(` or `)`): it is a tmux
  client, and the web view is not told. And a tmux configuration that takes the title feature from xterm terminals
  takes the check of the name with it.
- A ticket is paused or resumed only when all of this holds: `web_actions` is not `off`; the server listens on a
  loopback address; the request's `Host` names this machine; its `Origin` is present and is exactly that address;
  and it was made by the page's own script. A request with no `Origin` is refused here, unlike for a terminal: a
  button is only ever pressed in a browser. Otherwise the answer is `403` and the reason. No page may be shown
  inside another site's page (`X-Frame-Options: DENY`), so a click cannot be steered onto a button.
- A number setting is changed from the Settings page only when all of this holds: `web_settings` is `on`, which it
  is not unless you turned it on, and the rule for a ticket: a loopback listener, a `Host` that names this machine,
  an `Origin` that is exactly that address, and the page's own script. Where the request comes from is judged on
  its headers, before its body is read; a body of more than 64 bytes is not taken at all (its value counts as
  none). A press from elsewhere is refused without a word on how the switch stands. The switch is asked first,
  and again as the change is made, in the store's turn to write: once `kfk config web_settings off` has answered,
  no press is made. A press changes one of the numbers of that page and nothing else, to a whole number within
  [limits](web.md#changing-a-number-from-the-page) that kfk keeps, not the page; the switch itself is not among
  them, so no page turns it on.
- Within those limits a press can still slow the fleet down, set work aside, or make it do more at once. It can
  slow it down or set work aside: one agent at a time, tasks failed after two attempts, tasks that wait set
  aside sooner (for an account at once, for a worktree after a minute, for a check that says "not yet" after ten
  minutes), nodes made to hand over or moved to another account, idle orchestrators stopped, a node at its limit
  placed again only a day later, more worktrees of closed tasks due for tidying, the keeper's notices an hour
  late. It can make the fleet spend more and sooner: up to 64 agents at once and 32 orchestrators allowed, ten
  attempts for a task, two hours for an agent or for a check, sessions that compact only at a million tokens,
  accounts used up to their limit. A number that is set back stops nothing that has started. A press cannot
  change what a session may do: no flags, no tools, no models, no paths, no addresses.
- Each change is an event of the kind `config` in the store, which [History](web.md#history-history) lists. The
  event says that the change came from the web view. It cannot say who pressed (the web view has no login);
  History puts it down to `owner`, as it does every press on a page.
- A terminal is a tmux client, so whoever can open one can do anything you can do in a shell on that machine, not
  only talk to Claude.
- That guard is about the network and the browser, not about local users: there is no password, so any process on
  the machine that can open `127.0.0.1` can open a terminal or pause a ticket, and can set those numbers where
  `web_settings` is on. On a shared machine, run `kfk config web_shell off` and `kfk config web_actions off`, and
  leave `web_settings` off.
- It shows prompts, transcripts and check output, which can contain whatever your code and tools print, including
  secrets an agent happened to display.
- Of the settings it shows the default directory (on the overview), the sizes, limits, waits and intervals (on
  the Settings page) and where the settings file is; the pages of the nodes show the model and effort each node
  was started with. It shows neither `node_flags` nor `agent_flags`, no tools and no addresses. As kfk is installed
  it changes no setting, and with `web_settings` on only those numbers.

## The log archive

- A private PostgreSQL cluster in the data home, reachable only through a Unix socket there; it opens no network
  port.
- It uses trust authentication on that socket: any process running as you can read it. The transcript files it
  copies have the same exposure.
- It keeps everything for ever, by design. A secret that appeared in a transcript stays in the archive until you
  delete the rows yourself.

## What leaves your machine

kfk itself makes no network requests, with two exceptions that wait for you:

- Once you have given it a Slack webhook (`kfk notify slack`), diwan posts a line there when the fleet as a whole is in
  trouble ([Notices](diwan.md#notices)). Such a line names seats and what stands in the way, and never a ticket. The
  webhook is kept in the Keychain like a token, and is given to `curl` on its standard input.
- `kfk land --github` asks GitHub about your repositories, through `gh`, each time you run it and at no other. What
  goes there are the names of the repository, the branches that work lands on and those on record, the ids of commits,
  and the names of the repositories that `land_as` keeps out, to learn what they are called now. Every question is a
  GET, and `gh` is told not to report on its use. The token is the one `gh` keeps for the login that you name in
  [`land_as`](configuration.md#landing): kfk asks `gh` for it, hands it back in the environment of the process that
  asks, and keeps it nowhere. Of your own environment `gh` is given only what it needs to find its logins and the
  network.

The Claude Code sessions kfk starts talk to Anthropic's service exactly as
they would if you ran them by hand, and whatever tools an agent runs can reach whatever your network allows. To
learn how full an account is, kfk starts Claude Code for one small call of its own:
`claude -p "Reply with the single word OK."` with a one-line system prompt, no tools, in an empty directory of its
own and with nothing of a session kept. That sends the prompt and nothing of your code. The same call tries an API key as
you enter it, and asks it at `kfk check <slot>` and `kfk on <slot>`.

## Reporting a vulnerability

Please do not open a public issue for a security problem. Report it privately: on the repository's
[Security tab](https://github.com/gro-jp/kfk/security), choose **Report a vulnerability**, and give the steps to
reproduce it. The report is seen by you and the maintainers only.
