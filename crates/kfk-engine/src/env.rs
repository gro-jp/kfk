//! the environment an agent or node gets
use kfk_store::Store;

pub fn claude_bin() -> String {
    std::env::var("KFK_CLAUDE").ok().filter(|s| !s.is_empty()).unwrap_or_else(|| "claude".into())
}

/// What points git at a repository whatever directory it runs in. A kfk that was started from inside a git hook has
/// these; neither its own git commands nor an agent's are to act on that repository.
pub const GIT_ELSEWHERE: [&str; 5] = ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "GIT_COMMON_DIR", "GIT_OBJECT_DIRECTORY"];

/// the environment a claude child gets: nothing inherited from the calling session, the token if there is one
pub fn clean_env(tok: Option<&str>, extra: &[(&str, String)]) -> Vec<(String, String)> {
    let drop = ["CLAUDECODE", "ANTHROPIC_API_KEY", "ANTHROPIC_AUTH_TOKEN", "KFK_SEAT", "KFK_SLOT", "KFK_MODEL", "KFK_ROLE", "KFK_ACCOUNT", "KFK_TASK", "KFK_ATTEMPT", "KFK_ATTEMPT_HOME", "KFK_ATTEMPT_CMD"];
    let mut e: Vec<(String, String)> = std::env::vars().filter(|(k, _)| !(k.starts_with("CLAUDE_CODE_") || drop.contains(&k.as_str()) || GIT_ELSEWHERE.contains(&k.as_str()))).collect();
    if let Some(t) = tok {
        e.push(("CLAUDE_CODE_OAUTH_TOKEN".into(), t.into()));
    }
    e.extend(extra.iter().map(|(k, v)| (k.to_string(), v.clone())));
    e
}

/// What the settings give an agent's Claude Code beyond its model: its flags, and what is added to its environment.
/// An agent does one task and ends. It is started with what a task needs, and not with all that its owner's Claude
/// Code is set up with: that is sent again with every step the agent takes (measured on a fleet of 2026-12: 48,300
/// tokens a step as it was, 33,000 so).
/// - The flags of its owner (`agent_flags`), and no MCP server (`--strict-mcp-config`) unless `agent_mcp` is on.
///   Servers that the owner's flags name (`--mcp-config`) are the ones it then has.
/// - The built-in tools a task is done with (`agent_tools`, given as `--tools`): each tool Claude Code has is
///   described to the model at every step, and on one fleet agents called ten of twenty-one not once in 200 runs
///   (measured there in an empty directory: 17,500 tokens a step with all of them, 12,200 with these). `default`
///   leaves every tool, and so does `agent_background` on, since work in the background has tools of its own; and
///   where the owner's flags say `--tools`, those are the ones.
/// - A short list of the skills it can call: `agent_skills_list` characters, in which each is still named (0: the
///   list as Claude Code makes it).
/// - Unless `agent_background` is on: no work in the background, no scheduled tasks and no workflows. Each would
///   wake the agent again after it has answered, or start agents that kfk neither places nor counts.
pub fn agent_start(s: &Store) -> (Vec<String>, Vec<(&'static str, String)>) {
    let mut flags: Vec<String> = s.cfg("agent_flags").split_whitespace().map(String::from).collect();
    if s.cfg("agent_mcp") != "on" && !flags.iter().any(|f| f == "--strict-mcp-config") {
        flags.push("--strict-mcp-config".into());
    }
    let tools = s.cfg("agent_tools").split(',').map(str::trim).filter(|t| !t.is_empty()).collect::<Vec<_>>().join(",");
    if !tools.is_empty() && tools != "default" && s.cfg("agent_background") != "on" && !flags.iter().any(|f| f == "--tools") {
        flags.extend(["--tools".to_string(), tools]);
    }
    let mut env = vec![("CLAUDE_CODE_AUTO_COMPACT_WINDOW", s.cfg("agent_compact"))];
    if s.cfg("agent_background") != "on" {
        env.extend(["CLAUDE_CODE_DISABLE_BACKGROUND_TASKS", "CLAUDE_CODE_DISABLE_CRON", "CLAUDE_CODE_DISABLE_WORKFLOWS"].map(|name| (name, "1".to_string())));
    }
    if s.cfgi("agent_skills_list") > 0 {
        env.push(("SLASH_COMMAND_TOOL_CHAR_BUDGET", s.cfg("agent_skills_list")));
    }
    (flags, env)
}
