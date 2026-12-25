- **Agents start with what a task needs.** An agent's session started with everything your Claude Code is set up
  with (every plugin's MCP servers and tools, the full list of skills, workflows, scheduled tasks), and all of it
  is sent again with every step the agent takes: on the fleet this was measured on, 48,300 tokens a step before
  the task had said a word, a quarter of all that its agents used. Now an agent starts with no MCP server, a short
  list of skills (each can still be called by its name) and neither scheduled tasks nor workflows: 33,000 tokens
  there. Your `CLAUDE.md` files, hooks and the built-in tools are as before. Each part is a setting:
  `kfk config agent_mcp on` gives agents your MCP servers back (or name the ones a task needs with `--mcp-config`
  in `agent_flags`), `kfk config agent_skills_list 0` the full list of skills, and `kfk config agent_background on`
  scheduled tasks and workflows, with the work in the background that it already stood for
  ([what an agent starts with](docs/configuration.md#what-an-agent-starts-with)). Nodes are not changed.
