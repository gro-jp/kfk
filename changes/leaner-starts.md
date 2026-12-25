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
- **Orchestrators start with a short list of skills and without workflows.** An orchestrator's session lasts for
  hours, and what it starts with is sent again with every step. On one fleet, in a month and 61,000 tool calls,
  the orchestrators had called a skill nine times and a workflow never. An orchestrator is now shown the skills by
  name (new setting `orch_skills_list`, 1000 characters; each can still be called) and has no workflows, which
  start agents that kfk neither places nor counts (new setting `orch_workflows`, off). Measured there in an empty
  directory: 21,500 tokens a step where it was 29,000. Its MCP servers, its work in the background and its
  scheduled tasks are left as they are, and so is cos altogether
  ([what an orchestrator starts with](docs/configuration.md#what-an-orchestrator-starts-with)). An orchestrator
  that is up has the new start from its next session on (`kfk fresh <seat>` gives it one at once).
