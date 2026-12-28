//! the forms of the command line: a short form beside every long one, the letters that were agreed, and what a
//! command line is parsed into
use super::*;
use crate::cli::{config::ConfigArgs, seats::AsArgs};
use clap::error::ErrorKind;

/// Every option that people type, by command: `letter:name`. The letters were agreed (one letter after one dash,
/// the usual letter where there is one, the same letter for the same option everywhere); a new option is added
/// here with its letter.
const AGREED: &[(&str, &str)] = &[
    ("kfk up", "d:dir F:fresh"),
    ("kfk down", "s:stop F:finish a:all n:nodes"),
    ("kfk status", "j:json"),
    ("kfk report", "d:days"),
    ("kfk auth", "p:paste f:from-log l:label K:api-key"),
    ("kfk check", "m:model"),
    ("kfk on", "u:usd"),
    ("kfk rm", "y:yes"),
    ("kfk swap", "n:no-restart"),
    ("kfk fresh", "n:now"),
    ("kfk handoff", "s:seat"),
    ("kfk run", "d:detach"),
    ("kfk exec", "j:jobs d:detach"),
    ("kfk land", "a:all g:github j:json"),
    ("kfk tidy", "y:yes d:days"),
    ("kfk config", "u:unset m:move-to"),
    ("kfk orch start", "m:model e:effort"),
    ("kfk task add", "p:parent k:kind o:owner s:spec d:dod c:check t:tests E:eval r:repo b:base C:class m:model e:effort T:timeout a:max-attempts D:dep R:reviews"),
    ("kfk task ls", "o:owner p:parent s:status k:kind O:open j:json n:limit"),
    ("kfk task show", "j:json"),
    ("kfk task branch", "r:repo"),
    ("kfk task done", "r:result f:force"),
    ("kfk task fail", "r:result"),
    ("kfk task block", "r:result"),
    ("kfk task cancel", "r:result"),
    ("kfk task pause", "s:stop F:finish"),
];

#[test]
fn the_command_tree_is_one_that_clap_accepts() {
    // (two options of one command with the same letter, or the same name, stop here)
    Cli::command().debug_assert();
}

#[test]
fn every_option_that_people_see_has_a_short_form_beside_its_long_one() {
    let mut bare = vec![];
    for (name, seen, c) in commands() {
        for a in c.get_arguments().filter(|a| seen && !a.is_hide_set() && a.get_long().is_some() && a.get_short().is_none()) {
            bare.push(format!("{name} {}", written(a)));
        }
    }
    assert!(bare.is_empty(), "without a short form: {bare:?}");
    // (and the walk went through the tree: `kfk task add` alone has 17 options, and `-h`)
    let add = commands().into_iter().find(|c| c.0 == "kfk task add").unwrap().2;
    assert_eq!(add.get_arguments().filter(|a| a.get_short().is_some()).count(), 18);
}

#[test]
fn the_short_forms_are_the_letters_that_were_agreed() {
    for (name, _, c) in commands().iter().filter(|c| c.1 && c.2.get_name() != "help") {
        let has: Vec<String> = c.get_arguments().filter(|a| own(a) && !a.is_hide_set() && a.get_long().is_some()).map(|a| format!("{}:{}", a.get_short().unwrap_or('?'), a.get_long().unwrap())).collect();
        let agreed = AGREED.iter().find(|a| a.0 == name).map(|a| a.1).unwrap_or("");
        assert_eq!(has.join(" "), agreed, "the options of `{name}`");
        // everywhere -h and --help; the version is asked of kfk itself, with a capital
        let help = c.get_arguments().find(|a| a.get_id() == "help").unwrap();
        assert_eq!((help.get_short(), help.get_long()), (Some('h'), Some("help")), "{name}");
        let version = c.get_arguments().find(|a| a.get_id() == "version").map(|v| (v.get_short(), v.get_long()));
        assert_eq!(version, (name == "kfk").then_some((Some('V'), Some("version"))), "{name}");
    }
    assert!(AGREED.iter().all(|a| commands().iter().any(|c| c.0 == a.0)), "a command that was agreed on is gone");
}

#[test]
fn the_same_option_has_the_same_letter_in_every_command() {
    let mut letters = std::collections::BTreeMap::new();
    for (name, _, c) in commands() {
        for a in c.get_arguments().filter(|a| a.get_short().is_some()) {
            let first = *letters.entry(a.get_long().unwrap().to_string()).or_insert(a.get_short());
            assert_eq!(a.get_short(), first, "--{} of `{name}`", a.get_long().unwrap());
        }
    }
}

#[test]
fn what_kfk_starts_for_itself_has_no_short_form() {
    for (name, seen, c) in commands() {
        for a in c.get_arguments().filter(|a| own(a) && (!seen || a.is_hide_set())) {
            assert_eq!(a.get_short(), None, "{name} {}", written(a));
        }
    }
    // (they are there, and are still parsed as before: what follows the log of `_launch` is handed on as it is)
    assert!(commands().iter().filter(|c| !c.1).count() >= 10);
    assert_eq!(parse("kfk _key 3").unwrap(), Cli { cmd: Cmd::Key { slot: 3, asked: None } });
    assert_eq!(parse("kfk _key 3 /tmp/asked").unwrap(), Cli { cmd: Cmd::Key { slot: 3, asked: Some("/tmp/asked".into()) } });
    assert!(parse("kfk _key").is_err() && parse("kfk _key 3 4 5").is_err());
    assert_eq!(parse("kfk task ls --streams").unwrap(), Cli { cmd: Cmd::Task { cmd: Some(TaskCmd::Ls(LsArgs { streams: true, limit: 60, ..Default::default() })) } });
    assert_eq!(parse("kfk _node o1 --resume 'kfk up'").unwrap(), Cli { cmd: Cmd::Node { seat: "o1".into(), resume: Some("kfk up".into()) } });
    assert_eq!(parse("kfk _node o1").unwrap(), Cli { cmd: Cmd::Node { seat: "o1".into(), resume: None } });
    assert_eq!(parse("kfk _hook stop").unwrap(), Cli { cmd: Cmd::Hook { event: "stop".into() } });
    assert_eq!(parse("kfk _launch run.log _exec 7 0 -x --y").unwrap(), Cli { cmd: Cmd::Launch { log: "run.log".into(), argv: ["_exec", "7", "0", "-x", "--y"].map(String::from).to_vec() } });
    // (also where its first word begins with a dash, -h among them)
    assert_eq!(parse("kfk _launch run.log -x -h _exec").unwrap(), Cli { cmd: Cmd::Launch { log: "run.log".into(), argv: ["-x", "-h", "_exec"].map(String::from).to_vec() } });
    assert_eq!(parse("kfk _exec 7 0").unwrap(), Cli { cmd: Cmd::ExecLoop { id: 7, jobs: 0, fits: false } });
    // (what a loop asks the kfk that is installed before it goes on as it: the same words, and the question after them)
    assert_eq!(parse("kfk _exec 7 0 --fits").unwrap(), Cli { cmd: Cmd::ExecLoop { id: 7, jobs: 0, fits: true } });
    assert_eq!(parse("kfk _runner 7").unwrap(), Cli { cmd: Cmd::Runner { id: 7 } });
    assert!(parse("kfk _runner T-1").is_err());
}

#[test]
fn a_short_form_means_what_its_long_form_means() {
    let same = |short: &str, long: &str| assert_eq!(parse(short).unwrap(), parse(long).unwrap(), "{short}");
    same("kfk up -d . -F", "kfk up --dir . --fresh");
    same("kfk down -n", "kfk down --nodes");
    // (the name it had before v0.0.19 is still taken)
    same("kfk down -f", "kfk down --nodes");
    same("kfk down --force", "kfk down --nodes");
    same("kfk down -s -a", "kfk down --stop --all");
    same("kfk down -Fa", "kfk down --finish --all");
    assert!(parse("kfk down --stop --finish").is_err() && parse("kfk down --stop --nodes").is_err() && parse("kfk down --finish --nodes").is_err() && parse("kfk down --all --nodes").is_err());
    same("kfk status -j", "kfk status --json");
    same("kfk report -d 7", "kfk report --days 7");
    same("kfk auth 3,12 -p -f sign-in.log -l you@example.com", "kfk auth 3,12 --paste --from-log sign-in.log --label you@example.com");
    same("kfk rm 3 -y", "kfk rm 3 --yes");
    same("kfk check 0,2 -m fable", "kfk check 0,2 --model fable");
    same("kfk swap o1 3 -n", "kfk swap o1 3 --no-restart");
    same("kfk fresh o1 -n", "kfk fresh o1 --now");
    same("kfk handoff 'T-4 runs' -s o1", "kfk handoff 'T-4 runs' --seat o1");
    same("kfk run T-1 -d", "kfk run T-1 --detach");
    same("kfk exec M-1 -j 2 -d", "kfk exec M-1 --jobs 2 --detach");
    same("kfk config max_agents -u", "kfk config max_agents --unset");
    same("kfk config -m f", "kfk config --move-to f");
    same("kfk orch start -m sonnet -e medium", "kfk orch start --model sonnet --effort medium");
    same(
        "kfk task add t -p M-1 -k task -o o1 -s x -d y -c 'make test' -t cases -E criteria -r . -b main -C hard -m opus -e high -T 600 -a 2 -D T-1 -D T-2",
        "kfk task add t --parent M-1 --kind task --owner o1 --spec x --dod y --check 'make test' --tests cases --eval criteria --repo . --base main --class hard --model opus --effort high --timeout 600 --max-attempts 2 --dep T-1 --dep T-2",
    );
    same("kfk task ls -o o1 -p M-1 -s todo -k task -O -j -n 5", "kfk task ls --owner o1 --parent M-1 --status todo --kind task --open --json --limit 5");
    same("kfk task ls -n 5 -O -j", "kfk task ls --limit 5 --open --json");
    same("kfk task show T-1 -j", "kfk task show T-1 --json");
    same("kfk task done T-1 -r 'on branch x' -f", "kfk task done T-1 --result 'on branch x' --force");
    same("kfk task fail T-1 -r why", "kfk task fail T-1 --result why");
    same("kfk task block T-1 -r why", "kfk task block T-1 --result why");
    same("kfk task cancel T-1 -r why", "kfk task cancel T-1 --result why");
    same("kfk task pause T-1 -s", "kfk task pause T-1 --stop");
    same("kfk task pause T-1 -F", "kfk task pause T-1 --finish");
    // short forms may be written together, and a value may follow its letter at once
    same("kfk task ls -Ojn5", "kfk task ls --open --json --limit 5");
    // and what was parsed is what was typed
    let Cmd::Task { cmd: Some(TaskCmd::Add(a)) } = parse("kfk task add t -c 'make test' -T 600 -a 2 -D T-1 -D T-2").unwrap().cmd else { panic!("not a task add") };
    assert_eq!((a.check.as_deref(), a.timeout, a.max_attempts, a.dep.len(), a.class.as_str()), (Some("make test"), Some(600), Some(2), 2, "impl"));
    assert_eq!(parse("kfk task pause T-1 -s -F").unwrap_err().kind(), ErrorKind::ArgumentConflict);
}

#[test]
fn a_hand_off_is_a_text_a_dash_for_standard_input_or_nothing_to_read_it_back() {
    let handoff = |line: &str| match parse(line).map(|c| c.cmd) {
        Ok(Cmd::Handoff(a)) => (a.text, a.seat),
        _ => panic!("not a hand-off: {line}"),
    };
    assert_eq!(handoff("kfk handoff 'M-2: T-4 runs'"), (Some("M-2: T-4 runs".into()), None));
    assert_eq!(handoff("kfk handoff -"), (Some("-".into()), None));
    assert_eq!(handoff("kfk handoff -s o2"), (None, Some("o2".into())));
    assert_eq!(handoff("kfk handoff"), (None, None));
    // a new session is asked for by seat, and a brief is the caller's own where no seat is named
    assert_eq!(parse("kfk fresh").unwrap_err().kind(), ErrorKind::MissingRequiredArgument);
    assert!(matches!(parse("kfk fresh cos").unwrap().cmd, Cmd::Fresh(a) if a.seat == "cos" && !a.now));
    assert!(matches!(parse("kfk brief").unwrap().cmd, Cmd::Brief(a) if a.seat.is_none()));
    assert!(matches!(parse("kfk brief o2").unwrap().cmd, Cmd::Brief(a) if a.seat.as_deref() == Some("o2")));
}

#[test]
fn the_version_is_asked_for_with_a_capital_v_and_a_small_v_is_refused() {
    assert_eq!(parse("kfk -V").unwrap_err().kind(), ErrorKind::DisplayVersion);
    assert_eq!(parse("kfk --version").unwrap_err().kind(), ErrorKind::DisplayVersion);
    // (-v is left free for a later --verbose)
    assert_eq!(parse("kfk -v").unwrap_err().kind(), ErrorKind::UnknownArgument);
    assert_eq!(parse("kfk status -v").unwrap_err().kind(), ErrorKind::UnknownArgument);
}

#[test]
fn as_hands_on_the_command_line_after_the_command_as_it_is() {
    let Cmd::As(AsArgs { who, argv }) = parse("kfk as 0 sh -c 'echo \"$#\" \"$@\"' -- -p hello -d -j -h --help -V").unwrap().cmd else { panic!("not an as") };
    assert_eq!((who.as_str(), argv), ("0", ["sh", "-c", "echo \"$#\" \"$@\"", "--", "-p", "hello", "-d", "-j", "-h", "--help", "-V"].map(String::from).to_vec()));
    // (before the command there is no option to give)
    assert_eq!(parse("kfk as 0 -x echo").unwrap_err().kind(), ErrorKind::UnknownArgument);
}

#[test]
fn a_value_that_begins_with_a_dash_is_given_after_two_dashes() {
    let Cmd::Config(ConfigArgs { key, value, unset, .. }) = parse("kfk config agent_flags -- \"--permission-mode acceptEdits\"").unwrap().cmd else { panic!("not a config") };
    assert_eq!((key.as_deref(), value.as_deref(), unset), (Some("agent_flags"), Some("--permission-mode acceptEdits"), false));
    assert_eq!(parse("kfk config agent_flags -u").unwrap(), Cli { cmd: Cmd::Config(ConfigArgs { key: Some("agent_flags".into()), value: None, unset: true, move_to: None }) });
    // (without the two dashes it is taken for an option, and there is none of that name)
    assert_eq!(parse("kfk config agent_flags --flag").unwrap_err().kind(), ErrorKind::UnknownArgument);
    assert_eq!(parse("kfk config agent_flags -x").unwrap_err().kind(), ErrorKind::UnknownArgument);
}

#[test]
fn the_value_of_an_option_that_begins_with_a_dash_is_joined_to_the_option() {
    let spec = |line: &str| match parse(line).map(|c| c.cmd) {
        Ok(Cmd::Task { cmd: Some(TaskCmd::Add(a)) }) => Ok((a.spec.clone(), a.dod.clone())),
        Ok(_) => panic!("not a task add: {line}"),
        Err(e) => Err(e.kind()),
    };
    let x = Ok((Some("-x".to_string()), Some("-y".to_string())));
    assert_eq!(spec("kfk task add t --spec=-x --dod=-y"), x);
    assert_eq!(spec("kfk task add t -s-x -d-y"), x);
    assert_eq!(spec("kfk task add t -s=-x -d=-y"), x);
    // (a dash alone is a value: standard input)
    assert_eq!(spec("kfk task add t -s - -d -"), Ok((Some("-".to_string()), Some("-".to_string()))));
    // apart from the option it is taken for another option, or for none; two dashes do not help here
    assert_eq!(spec("kfk task add t --spec -d"), Err(ErrorKind::InvalidValue));
    assert_eq!(spec("kfk task add t --spec -x"), Err(ErrorKind::UnknownArgument));
    assert_eq!(spec("kfk task add t --spec -- -x"), Err(ErrorKind::UnknownArgument));
}
