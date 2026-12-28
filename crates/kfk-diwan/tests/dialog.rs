use kfk_diwan::{limit_notice, note_for, pane_wait, LimitNotice, Wait};

#[test]
fn dialogs_are_recognised_in_the_tail_of_a_pane() {
    assert_eq!(pane_wait(""), None);
    assert_eq!(pane_wait("❯ \n  cos | Fable 5.2 | ctx 0 | wk ?\n"), None);
    assert_eq!(pane_wait(" Security guide\n\n ❯ No, exit\n   Yes, I trust this folder\n\n Enter to confirm\n\n\n"), Some(Wait::Trust));
    assert_eq!(pane_wait("WARNING: Bypass Permissions mode\n 1. No, exit\n 2. Yes, I accept\n"), Some(Wait::Bypass));
    assert_eq!(pane_wait("Bypass permissions mode is on"), None);
    assert_eq!(pane_wait("Select login method:\n 1. Claude account"), Some(Wait::Login));
    assert_eq!(pane_wait("Paste code here if prompted >"), Some(Wait::Login));
    assert_eq!(pane_wait("Invalid API key · Please run /login"), Some(Wait::Login));
    assert_eq!(pane_wait("You've hit your limit · resets 3pm"), Some(Wait::Limit));
    assert_eq!(pane_wait("Usage limit reached"), Some(Wait::Limit));
    assert_eq!(pane_wait("5-hour limit reached · resets 9pm"), Some(Wait::Limit));
    // A limit that is named, and the dialog that follows it (Claude Code 2.1.337, a node on an account whose
    // window for fable is full; the screen as tmux shows it), and each by itself. A limit that is only talked
    // about is not one.
    let fable = "❯ Reply with the single word OK.\n  ⎿  You've hit your Fable limit · resets Dec 9 at 6pm (Asia/Tokyo)\n▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔\n  What do you want to do?\n  ❯ 1. Stop and wait for limit to reset\n    2. Wait here, then continue automatically at Dec 9 at 6pm\n  Enter to confirm · Esc to cancel\n";
    assert_eq!(pane_wait(fable), Some(Wait::Limit));
    assert_eq!(pane_wait("  ⎿  You've hit your Fable limit · resets Dec 9 at 6pm (Asia/Tokyo)"), Some(Wait::Limit));
    assert_eq!(pane_wait("You've hit your weekly limit · resets Dec 7 at 4pm (Asia/Tokyo)"), Some(Wait::Limit));
    assert_eq!(pane_wait("You've hit your five-hour limit"), Some(Wait::Limit));
    assert_eq!(pane_wait("  ❯ 1. Stop and wait for limit to reset"), Some(Wait::Limit));
    for not in ["what to do when you hit your head", "hit your  limit", "the limit is far", "hit your"] {
        assert_eq!(pane_wait(not), None, "{not}");
    }
    // only the tail counts: an old dialog that scrolled away is over
    let old = format!("Yes, I trust this folder\n{}", "line\n".repeat(30));
    assert_eq!(pane_wait(&old), None);
    for w in [Wait::Trust, Wait::Bypass, Wait::Login, Wait::Limit] {
        assert!(!w.note().is_empty());
    }
}

// Screens of Claude Code 2.1.337 as tmux shows them (the lines that are not empty), measured on 2026-12-06.
/// a node on an account whose window for fable is full: the limit, and the question after it
const AT_LIMIT: &str = r#"❯ Reply with the single word OK.
  ⎿  You've hit your Fable limit · resets Dec 9 at 6pm (Asia/Tokyo)
▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔
  What do you want to do?
  ❯ 1. Stop and wait for limit to reset
    2. Wait here, then continue automatically at Dec 9 at 6pm
  Enter to confirm · Esc to cancel
"#;
/// a node resumed (`claude --resume <id> "<note>"`) on an account with room, 3 s after it started: its conversation,
/// which had hit the limit, is drawn again, and the note kfk gave it follows
const RESUMED: &str = r#" ▐▛███▛█   Claude Code v2.1.337
▝▜██████▀  Fable 5.2 · Claude API
 ▝▝   ▝▝   /Users/you/project
  Fable 5.2 is here for your longest and toughest coding tasks. It draws down usage faster than Opus 5.5. Switch with /model.
❯ Reply with the single word OK.
  ⎿  You've hit your Fable limit · resets Dec 9 at 6pm (Asia/Tokyo)
     /upgrade to increase your usage limit.
❯ kfk: this node was restarted (test); reply with the single word OK.
  ⎿  3 skills available
✢ Generating…
────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────
❯ 
────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────
  ⏵⏵ auto mode on (shift+tab to cycle) · esc to interrupt · ← for agents
"#;
/// the same node 15 s after it started, having answered
const RESUMED_AND_ANSWERED: &str = r#" ▐▛███▛█   Claude Code v2.1.337
▝▜██████▀  Fable 5.2 · Claude API
 ▝▝   ▝▝   /Users/you/project
  Fable 5.2 is here for your longest and toughest coding tasks. It draws down usage faster than Opus 5.5. Switch with /model.
❯ Reply with the single word OK.
  ⎿  You've hit your Fable limit · resets Dec 9 at 6pm (Asia/Tokyo)
❯ kfk: this node was restarted (test); reply with the single word OK.
  ⎿  3 skills available
⏺ OK
✻ Baked for 3s · done 8:18 PM
                                                                                                                                                   You've used 9
────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────
❯ 
────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────
  ⏵⏵ auto mode on (shift+tab to cycle)
"#;

#[test]
fn a_limit_counts_only_while_it_is_what_the_screen_is_at() {
    assert_eq!(pane_wait(AT_LIMIT), Some(Wait::Limit));
    // a node that was resumed draws the old limit again, and goes on below it: it is at no limit
    assert_eq!(pane_wait(RESUMED), None);
    assert_eq!(pane_wait(RESUMED_AND_ANSWERED), None);
    // the question taken away (Esc): the limit is still the last thing on the screen, above the input box, also
    // when something is typed there and not sent
    let (limit, rule) = ("❯ Reply with the single word OK.\n  ⎿  You've hit your Fable limit · resets Dec 9 at 6pm (Asia/Tokyo)\n", "─".repeat(40));
    let boxed = |typed: &str| format!("{limit}{rule}\n❯ {typed}\n{rule}\n  ⏵⏵ auto mode on (shift+tab to cycle)\n");
    assert_eq!(pane_wait(&boxed("")), Some(Wait::Limit));
    assert_eq!(pane_wait(&boxed("go on")), Some(Wait::Limit));
    // output after it, or a prompt that was sent: it is over
    assert_eq!(pane_wait(&format!("{limit}⏺ Done.\n{rule}\n❯ \n{rule}\n")), None);
    assert_eq!(pane_wait(&format!("{limit}❯ go on\n✢ Generating…\n{rule}\n❯ \n{rule}\n")), None);
    // and when the limit comes again after that, it counts again
    assert_eq!(pane_wait(&format!("{limit}❯ go on\n{limit}{rule}\n❯ \n{rule}\n")), Some(Wait::Limit));
    // the words of the question after a limit, in what a resumed node says or in a prompt that was sent, are no
    // question on the screen
    let resumed = |after: &str| format!("{limit}❯ kfk: this node was restarted (test); reply with the single word OK.\n{after}{rule}\n❯ \n{rule}\n");
    assert_eq!(pane_wait(&resumed("⏺ I am back. What do you want to do?\n")), None);
    assert_eq!(pane_wait(&resumed("❯ What do you want to do?\n")), None);
    assert_eq!(pane_wait(&format!("{limit}❯ What do you want to do?\n{rule}\n❯ \n{rule}\n")), None);
    assert_eq!(pane_wait(&format!("⏺ You may choose \"Stop and wait for limit to reset\".\n❯ go on\n⏺ Done.\n{rule}\n❯ \n{rule}\n")), None);
    // a "❯" further in than the start of its line is the cursor of a dialog, not a prompt that was sent
    assert_eq!(pane_wait(&format!("{limit}  ❯ 1. Yes\n    2. No\n")), Some(Wait::Limit));
    // the question of another dialog is no limit
    assert_eq!(pane_wait("  What do you want to do?\n  ❯ 1. Yes\n    2. No\n"), None);
}

#[test]
fn a_limit_that_comes_while_diwan_may_not_move_the_node_is_noted_in_words_that_say_so() {
    let t = kfk_util::now() + 1800.0;
    let held = format!("its account hit a usage limit; diwan restarted it 3 times in the last hour, and does not move it before {}", kfk_util::until(Some(t)));
    assert_eq!(note_for(Some(Wait::Limit), "", Some(t)), held);
    assert_eq!(note_for(Some(Wait::Limit), &held, Some(t)), held);
    // one that was noted before stays as it was: its account was asked about it
    assert_eq!(note_for(Some(Wait::Limit), Wait::Limit.note(), Some(t)), Wait::Limit.note());
    // otherwise the note is what the screen waits for
    assert_eq!(note_for(Some(Wait::Limit), &held, None), Wait::Limit.note());
    assert_eq!(note_for(Some(Wait::Trust), "", Some(t)), Wait::Trust.note());
    assert_eq!(note_for(None, &held, Some(t)), "");
}

/// the rule above the input box of a session with a name (`claude -n o1`, as kfk starts each node), 2.1.358
const NAMED: &str = "─────────────────────────────────────────────────────────────────────────── o1 ─";
const RULE: &str = "────────────────────────────────────────────────────────────────────────────────";

/// a node's screen: its conversation, the input box with what is typed in it, and the lines below the box
fn screen(talk: &str, typed: &str, below: &str) -> String {
    format!("{talk}\n{NAMED}\n❯ {typed}\n{RULE}\n{below}  ⏵⏵ auto mode on (shift+tab to cycle)")
}

fn idle(talk: &str) -> String {
    screen(talk, "", "")
}

fn working(talk: &str) -> String {
    format!("{} · esc to interrupt\n", idle(talk))
}

fn notice(name: &str, resets: &str) -> Option<LimitNotice> {
    let some = |x: &str| Some(x.to_string()).filter(|x| !x.is_empty());
    Some(LimitNotice { name: some(name), resets: some(resets) })
}

// Screens of Claude Code 2.1.358 as tmux shows them, measured on 2026-12-28.
/// a limit that resets within hours: Claude Code asks nothing, and is set to go on by itself
const GOES_ON_BY_ITSELF: &str = r#"❯ Reply with OK.
  ⎿  You've hit your Fable limit · resets 1:24pm (Asia/Tokyo)
∷ Usage limit reached · set to continue automatically at 1:24pm
─────────────────────────────────────────────────────────────────────────── n1 ─
❯ 
────────────────────────────────────────────────────────────────────────────────
  ⚠ Usage limit reached · limit resets 1:24pm
    Continuing automatically at 1:24pm · esc to cancel
  ⏵⏵ auto mode on (shift+tab to cycle)
"#;
/// the same after Esc: it does not go on by itself any more
const DOES_NOT_GO_ON: &str = r#"❯ Reply with OK.
  ⎿  You've hit your Opus limit · resets 11:50am (Asia/Tokyo)
     /upgrade to increase your usage limit.
∷ Usage limit reached · set to continue automatically at 11:50am
∷ Automatic continue cancelled · /rate-limit-options to wait again
                                                                                automatic continue cancelled
───────────────────────────────────────────────────────────────────────────────────────────────────────── n1 ─
❯ 
──────────────────────────────────────────────────────────────────────────────────────────────────────────────
  ⏵⏵ auto mode on (shift+tab to cycle)
"#;
/// a limit that was over: the session went on by itself
const WENT_ON: &str = r#"❯ Reply with OK.
  ⎿  You've hit your 5-hour limit · resets 11:46am (Asia/Tokyo)
∷ Usage limit reached · set to continue automatically at 11:46am
∷ Usage limit reset · Continuing automatically
⏺ I go on.
✻ Baked for 4s · done 11:48 AM
──────────────────────────────────────────────────────────────────────────────────────── n1-harmonic-phoenix ─
❯ 
──────────────────────────────────────────────────────────────────────────────────────────────────────────────
  ⏵⏵ auto mode on (shift+tab to cycle)
"#;
/// a limit in the middle of a turn, after a command, that resets in another year: the question stands below it
const AFTER_A_COMMAND: &str = r#"❯ Reply with OK.
  Ran 1 shell command
  ⎿  You've hit your Opus limit · resets Jan 2, 2027 at 2:33am (Asia/Tokyo)
▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔
  What do you want to do?
  ❯ 1. Stop and wait for limit to reset
    2. Wait here, then continue automatically at Jan 2, 2027 at 2:33am
    3. Upgrade your plan
  enter to confirm · esc to cancel
"#;

#[test]
fn a_limit_is_read_with_its_name_and_the_time_it_resets() {
    for (pane, name, resets) in [
        (AT_LIMIT, "Fable", "Dec 9 at 6pm (Asia/Tokyo)"),
        (GOES_ON_BY_ITSELF, "Fable", "1:24pm (Asia/Tokyo)"),
        (DOES_NOT_GO_ON, "Opus", "11:50am (Asia/Tokyo)"),
        (AFTER_A_COMMAND, "Opus", "Jan 2, 2027 at 2:33am (Asia/Tokyo)"),
    ] {
        assert_eq!(limit_notice(pane), notice(name, resets), "{pane}");
        assert_eq!(pane_wait(pane), Some(Wait::Limit), "{pane}");
    }
    for (line, name, resets) in [
        ("You've hit your weekly limit · resets Jan 3, 2027 at 6:18am (Asia/Tokyo)", "weekly", "Jan 3, 2027 at 6:18am (Asia/Tokyo)"),
        ("You've hit your 5-hour limit · resets 1:24pm (Asia/Tokyo)", "5-hour", "1:24pm (Asia/Tokyo)"),
        ("You've hit your Quill 7 limit · resets 3pm", "Quill 7", "3pm"),
        ("You’ve hit your Opus limit · resets 3pm", "Opus", "3pm"),
        ("You've hit your limit · resets 3pm", "", "3pm"),
        ("5-hour limit reached · resets 9pm", "", "9pm"),
        // no time, or none that is named: the limit counts all the same
        ("You've hit your limit", "", ""),
        ("You've hit your limit · resets", "", ""),
        ("You've hit your limit · /upgrade to increase your usage limit", "", ""),
        ("Usage limit reached · set to continue automatically at 6pm", "", ""),
        ("Goal paused · usage limit reached · continues automatically when it resets", "", ""),
    ] {
        for pane in [line.to_string(), idle(&format!("❯ go on\n  ⎿  {line}")), idle(&format!("⏺ Reading the queue.\n  ⎿  {line}\n     /upgrade to increase your usage limit."))] {
            assert_eq!(limit_notice(&pane), notice(name, resets), "{pane}");
            assert_eq!(pane_wait(&pane), Some(Wait::Limit), "{pane}");
        }
    }
    // the second entry under a tool call is Claude Code's, not the tool's
    assert_eq!(limit_notice(&idle("⏺ Bash(cargo build)\n  ⎿  Finished\n  ⎿  You've hit your limit · resets 3pm")), notice("", "3pm"));
    // under a sentence that names a function, or one with a bracket in it: neither is a call of a tool
    for said in ["⏺ pane_wait(pane) reads the tail.\n  Ran 1 shell command", "⏺ pane_wait(pane) reads the tail.", "⏺ Some(x) is what it returns.\n  Ran 1 shell command", "⏺ Reading the queue (3 left)."] {
        assert_eq!(limit_notice(&idle(&format!("{said}\n  ⎿  You've hit your Opus limit · resets 3pm"))), notice("Opus", "3pm"), "{said}");
    }
    // a line of Claude Code's that says it again takes no name and no time away
    let goal = "∷ Goal paused · usage limit reached · continues automatically when it resets";
    assert_eq!(limit_notice(&idle(&format!("❯ go on\n  ⎿  You've hit your Fable limit · resets 1:24pm\n{goal}"))), notice("Fable", "1:24pm"));
    // on a narrow window the line wraps: what is on it still counts
    assert_eq!(limit_notice(&idle("❯ go on\n  ⎿  You've hit your weekly limit · resets Jan 13, 2027 at 10:30am\n     (America/Los_Angeles)")), notice("weekly", "Jan 13, 2027 at 10:30am"));
    // and so does a limit with other lines of Claude Code's below it
    assert_eq!(limit_notice(&idle("❯ go on\n  ⎿  You've hit your limit · resets 3pm\n✻ Baked for 3s · done 8:18 PM\n                                        You've used 9")), notice("", "3pm"));
}

#[test]
fn the_words_of_a_limit_that_a_node_prints_writes_or_is_sent_are_no_limit() {
    let words = "You've hit your limit · resets 3pm";
    for talk in [
        // the output of a tool: its first line, a later one, one that is such a screen itself
        format!("⏺ Bash(cat banner.txt)\n  ⎿  {words}"),
        format!("⏺ Bash(cat a.txt && \\\n      cat banner.txt)\n  ⎿  {words}"),
        format!("● mcp__files__read(banner.txt)\n  ⎿  {words}"),
        format!("⏺ files - read (MCP)(path: \"banner.txt\")\n  ⎿  {words}"),
        format!("⏺ Bash(cat banner.txt)\n  ⎿  first line\n     {words}"),
        format!("⏺ Bash(cat screen.txt)\n  ⎿  ❯ go on\n       ⎿  {words}"),
        // a call, a sentence, a quote in an answer
        format!("⏺ Bash(echo \"{words}\")"),
        format!("⏺ {words} is the line it prints"),
        "⏺ The log says: Claude usage limit reached.".into(),
        format!("⏺ The screen said:\n\n  {words}"),
        "It said that we have hit your limit · resets soon".into(),
        "A reader that only looks for usage limit reached · resets 3pm".into(),
        "⏺ The question offers \"Stop and wait for limit to reset\".".into(),
        "⏺ The question offers:\n  1. Stop and wait for limit to reset".into(),
        "⏺ o2 waits · usage limit reached · resets 3pm".into(),
        "❯ o2 waits · 5-hour limit reached · resets 3pm".into(),
        // another limit than the account's, and one that the session went past with another model (both are words of
        // Claude Code 2.1.358; how it draws them is not measured)
        "❯ go on\n  ⎿  Context limit reached · /compact to continue".into(),
        "❯ go on\n  ⎿  Fable limit reached · continuing on Opus".into(),
        // a message that was sent
        format!("❯ {words}"),
        format!("❯ what does this mean?\n  {words}"),
    ] {
        assert_eq!(pane_wait(&idle(&talk)), None, "{talk}");
        assert_eq!(limit_notice(&idle(&talk)), None, "{talk}");
    }
    // typed in the input box, and not sent
    assert_eq!(pane_wait(&screen("⏺ Done.", &format!("echo \"{words}\""), "")), None);
}

#[test]
fn a_node_that_has_gone_on_is_at_no_limit() {
    let limit = "❯ go on\n  ⎿  You've hit your Fable limit · resets Dec 9 at 6pm (Asia/Tokyo)\n     /upgrade to increase your usage limit.";
    assert_eq!(pane_wait(&idle(limit)), Some(Wait::Limit));
    // something is typed below it and not sent: it is at the limit still, whatever name the box carries
    assert_eq!(pane_wait(&screen(limit, "go on", "")), Some(Wait::Limit));
    assert_eq!(pane_wait(&screen(limit, "why does it say esc to interrupt?", "")), Some(Wait::Limit));
    // so it is after a command of Claude Code's own, which sends nothing
    assert_eq!(limit_notice(&idle(&format!("{limit}\n❯ /context\n  ⎿  Context usage"))), notice("Fable", "Dec 9 at 6pm (Asia/Tokyo)"));
    // (one that sends something has output after it; a message that begins with a path is no command)
    let asks = |sent: &str| format!("{limit}\n❯ {sent}\n{NAMED}\n Do you want to proceed?\n   1. Yes\n   2. No\n");
    assert_eq!(pane_wait(&asks("/ask\n  Ran 2 shell commands")), None);
    assert_eq!(pane_wait(&asks("/srv/app is broken, look at it")), None);
    // at work, before the first line of its answer
    assert_eq!(pane_wait(&working(limit)), None);
    // restarted by kfk, sent a message, or having answered
    for after in ["❯ kfk: this node was restarted (its account hit a usage limit); your session is kept.\n  ⎿  4 skills available", "› Message from a peer: go on", "⏺ Reading the record.", "● Reading the record."] {
        assert_eq!(pane_wait(&idle(&format!("{limit}\n{after}"))), None, "{after}");
        // a new limit after that counts again
        assert_eq!(limit_notice(&idle(&format!("{limit}\n{after}\n  ⎿  You've hit your Opus limit · resets 9pm"))), notice("Opus", "9pm"), "{after}");
    }
    // it went on by itself after the reset, also before the first line of its answer, with a question of its own
    assert_eq!(pane_wait(WENT_ON), None);
    for line in ["∷ Usage limit reset · Continuing automatically", "∷ Usage limit available again · continuing now"] {
        // (the second is a text of Claude Code 2.1.358 that was not seen on a screen)
        assert_eq!(pane_wait(&format!("{limit}\n{line}\n  Ran 2 shell commands\n{NAMED}\n ☐ Release\n Which version?\n ❯ 1. v1\n   2. v2\n")), None, "{line}");
    }
    // while it waits for the reset Claude Code says so below the input box, whatever has come above it
    for came in ["› Message from a peer: go on", "⏺ Background command \"make\" completed (exit code 0)", "❯ go on"] {
        let (above, below) = GOES_ON_BY_ITSELF.split_once("\n───").unwrap();
        assert_eq!(limit_notice(&format!("{above}\n{came}\n───{below}")), notice("Fable", "1:24pm (Asia/Tokyo)"), "{came}");
        // (the notice has left the screen, or is that of an earlier limit)
        assert_eq!(limit_notice(&format!("{came}\n───{below}")), notice("", "1:24pm"), "{came}");
        assert_eq!(limit_notice(&format!("{}\n{came}\n───{below}", above.replace("1:24pm (", "9:10am ("))), notice("", "1:24pm"), "{came}");
    }
    assert_eq!(limit_notice(&screen("⏺ Done.", "", "  ⚠ Usage limit reached\n")), notice("", ""));
    // a message that comes while the question stands is drawn above the question
    let (above, below) = AFTER_A_COMMAND.split_once("\n▔").unwrap();
    assert_eq!(limit_notice(&format!("{above}\n› Message from a peer: go on\n▔{below}")), notice("Opus", "Jan 2, 2027 at 2:33am (Asia/Tokyo)"));
    // while the question stands in place of the input box, what comes after it takes nothing away
    let asked = "  ⎿  You've hit your Fable limit\n  What do you want to do?\n  1. Stop and wait for limit to reset\n⏺ Done.\n";
    assert_eq!(pane_wait(asked), Some(Wait::Limit));
    assert_eq!(pane_wait("  ⎿  You've hit your Fable limit\n⏺ It asked: What do you want to do?\n"), None);
    assert_eq!(pane_wait("  ⎿  You've hit your Fable limit\n❯ what do you want to do?\n"), None);
}

#[test]
fn the_words_of_a_dialog_above_the_input_box_are_no_dialog() {
    for talk in [
        "⏺ Bash(cat dialogs.txt)\n  ⎿  ❯ No, exit\n     Yes, I trust this folder",
        "⏺ Bash(cat dialogs.txt)\n  ⎿  WARNING: Bypass Permissions mode\n     2. Yes, I accept",
        "⏺ The sign-in screen says \"Select login method\" and then \"Paste code here\".",
    ] {
        assert_eq!(pane_wait(&idle(talk)), None, "{talk}");
        // (the same words in a message that was sent)
        assert_eq!(pane_wait(&idle(&format!("❯ {}", talk.replace('⏺', "what is")))), None, "{talk}");
        // nor while the node asks something of its own: Claude Code asks for trust, and about bypass-permissions mode,
        // before there is any conversation
        assert_eq!(pane_wait(&format!("{talk}\n{NAMED}\n Which version?\n ❯ 1. v1\n   2. v2\n")).filter(|w| *w != Wait::Login), None, "{talk}");
    }
    // the sign-in can be asked for in the middle of a session (/login)
    assert_eq!(pane_wait("⏺ Done.\n❯ go on\n▔▔▔▔▔▔\n  Login\n  Select login method:\n  ❯ 1. Claude account with subscription\n  esc to cancel"), Some(Wait::Login));
}

#[test]
fn a_refused_sign_in_counts_only_as_claude_code_says_it() {
    // (measured on 2026-12-28, Claude Code 2.1.358; the words in the input box are Claude Code's own)
    for said in ["∷ Please run /login · API Error: 401 Invalid bearer token", "  ⎿  OAuth token revoked · Please run /login", "  ⎿  Not logged in · Please run /login"] {
        let pane = |after: &str| screen(&format!("❯ Reply with OK.\n{said}{after}"), "Once fixed, send a message", "");
        assert_eq!(pane_wait(&pane("")), Some(Wait::Login), "{said}");
        // a node that was signed in and restarted, or that answered, has gone on
        assert_eq!(pane_wait(&pane("\n❯ kfk: this node was restarted (test); your session is kept.")), None, "{said}");
        assert_eq!(pane_wait(&pane("\n⏺ Reading the record.")), None, "{said}");
        assert_eq!(pane_wait(&working(&format!("❯ Reply with OK.\n{said}\n❯ /ask"))), None, "{said}");
    }
    // /login that was left with Esc mended nothing (measured), one that went through did
    let login = |said: &str| idle(&format!("❯ Reply with OK.\n  ⎿  OAuth token revoked · Please run /login\n❯ /login\n  ⎿  {said}"));
    assert_eq!(pane_wait(&login("Login interrupted")), Some(Wait::Login));
    assert_eq!(pane_wait(&login("Login successful")), None);
    assert_eq!(pane_wait(&idle("⏺ pane_wait(pane) reads the tail.\n  ⎿  OAuth token revoked · Please run /login")), Some(Wait::Login));
    for talk in ["⏺ files - read (MCP)(path: \"log.txt\")\n  ⎿  Not logged in · Please run /login", "⏺ Bash(cat log.txt)\n  ⎿  Not logged in · Please run /login", "⏺ Bash(cat log.txt)\n  ⎿  first line\n     Please run /login", "⏺ It says: Please run /login.", "❯ what does \"Please run /login\" mean?"] {
        assert_eq!(pane_wait(&idle(talk)), None, "{talk}");
    }
    assert_eq!(pane_wait(&screen("⏺ Done.", "Please run /login", "")), None);
}
