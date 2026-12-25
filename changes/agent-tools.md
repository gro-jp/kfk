- **Agents start with the built-in tools a task is done with.** Claude Code describes every built-in tool to the
  model at every step. On one fleet, over 200 runs, 95 of 100 tool calls of agents were Bash, and ten of the
  twenty-one built-in tools were not called once: the ones that message other sessions, schedule a wake-up, move to
  another worktree, edit notebooks. An agent now starts with Bash, Read, Edit, Write, WebFetch, WebSearch and Skill
  (new setting `agent_tools`, given to Claude Code as `--tools`): measured there in an empty directory, 12,200
  tokens a step where it was 17,500. `kfk config agent_tools default` gives every tool back, and so does
  `agent_background on`, since the work in the background has tools of its own; where `agent_flags` says `--tools`,
  those are the ones. Without `Skill` it is 3,600 tokens less again, and a task whose spec asks for a skill can
  then not call it ([what an agent starts with](docs/configuration.md#what-an-agent-starts-with)). Nodes are not
  changed.
