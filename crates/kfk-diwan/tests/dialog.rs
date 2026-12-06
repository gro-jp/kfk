use kfk_diwan::{note_for, pane_wait, Wait};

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
