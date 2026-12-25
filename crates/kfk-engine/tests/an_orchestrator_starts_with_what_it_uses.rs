mod common;
use common::*;

/// An orchestrator's session lasts for hours, and what it starts with is sent again with every step. With the
/// settings as they come it is started with a short list of the skills it can call and without workflows, which
/// start agents that kfk neither places nor counts. Each is a setting, and nothing else is taken from it.
#[test]
fn the_settings_say_what_an_orchestrator_is_started_with() {
    let s = Store::temp();
    assert_eq!(orch_start(&s), [("CLAUDE_CODE_DISABLE_WORKFLOWS", "1".to_string()), ("SLASH_COMMAND_TOOL_CHAR_BUDGET", "1000".to_string())]);
    // a list of another length, or the list as Claude Code makes it
    s.set_cfg("orch_skills_list", "4000").unwrap();
    assert_eq!(orch_start(&s), [("CLAUDE_CODE_DISABLE_WORKFLOWS", "1".to_string()), ("SLASH_COMMAND_TOOL_CHAR_BUDGET", "4000".to_string())]);
    s.set_cfg("orch_skills_list", "0").unwrap();
    assert_eq!(orch_start(&s), [("CLAUDE_CODE_DISABLE_WORKFLOWS", "1".to_string())]);
    // an owner who gives the orchestrators their workflows back: then nothing is added
    s.set_cfg("orch_workflows", "on").unwrap();
    assert!(orch_start(&s).is_empty(), "{:?}", orch_start(&s));
    // what is set for agents says nothing about orchestrators
    s.set_cfg("agent_background", "on").unwrap();
    s.set_cfg("agent_skills_list", "0").unwrap();
    s.unset_cfg("orch_workflows").unwrap();
    s.unset_cfg("orch_skills_list").unwrap();
    assert_eq!(orch_start(&s).len(), 2);
}
