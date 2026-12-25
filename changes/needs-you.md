- **"Needs you" lists what is asked of you, and nothing else.** A task that its check set aside with exit status
  69 was marked `needs owner`, and stood under "Needs you" with its milestone and goal. Checks that say 69 for
  "the review asks for changes" or "set aside" filled the list: on one fleet 146 of 149 entries came from a check,
  and the three questions that cos and an orchestrator had for the owner stood among them. Now only a ticket that
  a node, or you, block with `needs owner` waits for you. A task that its check set aside is marked `set aside:`
  and is its orchestrator's to mend or to ask about; it stands under Stuck. Tasks that were marked before are
  read the same way: nothing needs to be changed on them.
- **`kfk status` names what waits for you.** It printed the twenty newest blocked tickets, whatever they waited
  for. Now each ticket that waits for you has a line, `needs you: <ticket> (<owner>): <what it asks>`, and one line
  says how many others are blocked, by the node that owns them. In `--json` output every ticket says so with
  `asks_owner`: `kfk status --json | jq '.blocked[] | select(.asks_owner)'`.
