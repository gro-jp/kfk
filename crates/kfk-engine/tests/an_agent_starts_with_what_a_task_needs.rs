mod common;
use common::*;

/// what of the environment that `agent_start` gives says how the agent's session starts
fn set(s: &Store) -> Vec<(&'static str, String)> {
    agent_start(s).1
}

fn has(env: &[(&'static str, String)], name: &str) -> Option<String> {
    env.iter().find(|(k, _)| *k == name).map(|(_, v)| v.clone())
}

/// the built-in tools an agent is started with as the settings come
const TOOLS: &str = "Bash,Read,Edit,Write,WebFetch,WebSearch,Skill";

/// An agent does one task and ends. With the settings as they come it is started with no MCP server, the built-in
/// tools a task is done with, a short list of the skills it can call, and without what would wake it again after
/// it has answered or start agents that kfk does not count. Each of these is a setting.
#[test]
fn the_settings_say_what_an_agent_is_started_with() {
    let s = Store::temp();
    let (flags, env) = agent_start(&s);
    assert_eq!(flags, ["--dangerously-skip-permissions", "--strict-mcp-config", "--tools", TOOLS]);
    assert_eq!(has(&env, "CLAUDE_CODE_AUTO_COMPACT_WINDOW").as_deref(), Some("500000"));
    assert_eq!(["CLAUDE_CODE_DISABLE_BACKGROUND_TASKS", "CLAUDE_CODE_DISABLE_CRON", "CLAUDE_CODE_DISABLE_WORKFLOWS"].map(|name| has(&env, name)), [Some("1".to_string()), Some("1".to_string()), Some("1".to_string())]);
    assert_eq!(has(&env, "SLASH_COMMAND_TOOL_CHAR_BUDGET").as_deref(), Some("1000"));
    // with MCP servers: those its owner's Claude Code is set up with
    s.set_cfg("agent_mcp", "on").unwrap();
    assert_eq!(agent_start(&s).0, ["--dangerously-skip-permissions", "--tools", TOOLS]);
    // other tools than those: the ones that are named, however they are written; `default` is every tool Claude
    // Code has, and so is a setting that names none
    s.set_cfg("agent_tools", " Bash, Read ,NotebookEdit,").unwrap();
    assert_eq!(agent_start(&s).0, ["--dangerously-skip-permissions", "--tools", "Bash,Read,NotebookEdit"]);
    for all in ["default", " , "] {
        s.set_cfg("agent_tools", all).unwrap();
        assert_eq!(agent_start(&s).0, ["--dangerously-skip-permissions"], "{all:?}");
    }
    s.unset_cfg("agent_tools").unwrap();
    // the owner's flags come first, and what they say already is not said twice; servers they name are the ones
    // the agent has
    s.set_cfg("agent_mcp", "off").unwrap();
    s.set_cfg("agent_flags", "--permission-mode acceptEdits --strict-mcp-config --mcp-config /etc/mcp.json").unwrap();
    assert_eq!(agent_start(&s).0, ["--permission-mode", "acceptEdits", "--strict-mcp-config", "--mcp-config", "/etc/mcp.json", "--tools", TOOLS]);
    s.set_cfg("agent_flags", "--tools Bash,Read --strict-mcp-config").unwrap();
    assert_eq!(agent_start(&s).0, ["--tools", "Bash,Read", "--strict-mcp-config"]);
    s.set_cfg("agent_flags", "").unwrap();
    assert_eq!(agent_start(&s).0, ["--strict-mcp-config", "--tools", TOOLS]);
    // with work in the background, also scheduled tasks and workflows are left to it, and every built-in tool:
    // that work has tools of its own
    s.set_cfg("agent_background", "on").unwrap();
    assert!(!set(&s).iter().any(|(k, _)| k.starts_with("CLAUDE_CODE_DISABLE_")), "{:?}", set(&s));
    assert_eq!(agent_start(&s).0, ["--strict-mcp-config"]);
    // the list of skills as Claude Code makes it, or of another length; where its session compacts
    s.set_cfg("agent_skills_list", "0").unwrap();
    assert_eq!(has(&set(&s), "SLASH_COMMAND_TOOL_CHAR_BUDGET"), None);
    s.set_cfg("agent_skills_list", "4000").unwrap();
    s.set_cfg("agent_compact", "200000").unwrap();
    assert_eq!((has(&set(&s), "SLASH_COMMAND_TOOL_CHAR_BUDGET").as_deref(), has(&set(&s), "CLAUDE_CODE_AUTO_COMPACT_WINDOW").as_deref()), (Some("4000"), Some("200000")));
}

/// What the settings say reaches the agent's Claude Code: its flags after its model and effort, and its environment,
/// in which nothing of the kind is inherited from whoever started kfk.
#[test]
fn an_agent_is_started_with_what_the_settings_say() {
    let _g = env_lock();
    let s = Store::temp();
    let _w = with(&[("CLAUDE_CODE_DISABLE_CRON", "0"), ("CLAUDE_CODE_SOMETHING_OF_THE_CALLER", "1")]);
    std::env::set_var("KFK_CLAUDE", fake(&s.kh, &format!("echo \"$@\" > {0}/args; env | grep -E '^(CLAUDE_CODE_|SLASH_COMMAND_)' | grep -v OAUTH | sort > {0}/env\n{DONE}", s.kh)));
    let t = task(&s, "one small change", "x", "true", "");
    assert!(s.claim(t.id, me()).unwrap());
    run_task(&s, t.id).unwrap();
    let read = |name: &str| fs::read_to_string(format!("{}/{name}", s.kh)).unwrap();
    let run = &s.runs_of(t.id).unwrap()[0];
    assert_eq!(read("args").trim(), format!("-p --model {} --effort {} --output-format stream-json --verbose --dangerously-skip-permissions --strict-mcp-config --tools {TOOLS}", run.model, run.effort));
    assert_eq!(read("env").lines().collect::<Vec<_>>(), ["CLAUDE_CODE_AUTO_COMPACT_WINDOW=500000", "CLAUDE_CODE_DISABLE_BACKGROUND_TASKS=1", "CLAUDE_CODE_DISABLE_CRON=1", "CLAUDE_CODE_DISABLE_WORKFLOWS=1", "SLASH_COMMAND_TOOL_CHAR_BUDGET=1000"]);
    // an owner who gives agents their servers and their background work back
    for (key, value) in [("agent_mcp", "on"), ("agent_background", "on"), ("agent_skills_list", "0")] {
        s.set_cfg(key, value).unwrap();
    }
    let t = task(&s, "another", "x", "true", "");
    assert!(s.claim(t.id, me()).unwrap());
    run_task(&s, t.id).unwrap();
    assert!(read("args").trim().ends_with("--verbose --dangerously-skip-permissions"), "{}", read("args"));
    assert_eq!(read("env").lines().collect::<Vec<_>>(), ["CLAUDE_CODE_AUTO_COMPACT_WINDOW=500000"]);
}
