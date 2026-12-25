//! what the help says: something of everything people see, examples that are accepted, the defaults of the settings,
//! and no line wider than 80 columns
use super::*;
use clap::error::ErrorKind;

#[test]
fn every_command_argument_and_option_that_people_see_says_what_it_is_in_one_line() {
    let said = |text: Option<String>| text.is_some_and(|t| !t.trim().is_empty() && !t.contains('\n'));
    let mut silent = vec![];
    for (name, _, c) in commands().iter().filter(|c| c.1) {
        if !said(c.get_about().map(|a| a.to_string())) {
            silent.push(name.clone());
        }
        for a in c.get_arguments().filter(|a| !a.is_hide_set() && !said(a.get_help().map(|h| h.to_string()))) {
            silent.push(format!("{name} {}", written(a)));
        }
    }
    assert!(silent.is_empty(), "without a description of one line: {silent:?}");
}

#[test]
fn kfk_alone_says_its_help_and_every_command_has_one() {
    assert_eq!(parse("kfk").unwrap_err().kind(), ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand);
    for line in ["kfk -h", "kfk --help", "kfk help", "kfk up -h", "kfk help up", "kfk task add --help", "kfk help task add", "kfk task help add", "kfk orch start -h", "kfk seat set --help", "kfk help seat set", "kfk seat auto -h"] {
        assert_eq!(parse(line).unwrap_err().kind(), ErrorKind::DisplayHelp, "{line}");
    }
    // every command that people see, however deep, in the three ways
    let mut n = 0;
    for (name, _, _) in commands().iter().filter(|c| c.1 && c.2.get_name() != "help") {
        for line in [format!("{name} -h"), format!("{name} --help"), format!("kfk help{}", &name["kfk".len()..])] {
            assert_eq!(parse(&line).unwrap_err().kind(), ErrorKind::DisplayHelp, "{line}");
        }
        n += 1;
    }
    // (as many as there are: one that drops out of the lists is missed here; a command that is added counts one more)
    assert_eq!(n, 49, "commands that people see");
    // commands that do something when nothing more is said still do it
    for line in ["kfk task", "kfk seat", "kfk config", "kfk diwan", "kfk notify", "kfk logs", "kfk web", "kfk accounts", "kfk ls"] {
        assert!(parse(line).is_ok(), "{line}");
    }
}

#[test]
fn every_example_in_a_help_is_a_command_line_that_is_accepted() {
    let mut n = 0;
    for (name, _, mut c) in commands() {
        for line in examples(&c.render_long_help().to_string()) {
            if let Err(e) = parse(&line) {
                panic!("an example of `{name}` is not accepted: {line}\n{e}");
            }
            n += 1;
        }
    }
    assert!(n >= 40, "only {n} examples were found");
}

#[test]
fn the_commands_whose_form_is_not_obvious_end_their_help_with_examples_of_themselves() {
    for name in ["kfk up", "kfk down", "kfk auth", "kfk config", "kfk task add", "kfk task ls", "kfk task set", "kfk exec", "kfk swap", "kfk as", "kfk logs", "kfk fresh", "kfk handoff", "kfk brief"] {
        let mut c = commands().into_iter().find(|c| c.0 == name).unwrap().2;
        let (short, long) = (examples(&c.render_help().to_string()), examples(&c.render_long_help().to_string()));
        assert!(short.len() >= 2 && short == long, "{name} -h and --help: {short:?} {long:?}");
        assert!(short.iter().all(|l| l.starts_with(&format!("{name} ")) || l == name), "{name}: {short:?}");
    }
    let help = Cli::command().render_help().to_string();
    assert!(examples(&help).len() >= 5 && help.trim_end().ends_with("kfk <command> --help says more about one command"), "{help}");
    // `kfk --help` has the same examples and the same last line, and between them where the data is and what
    // the exit statuses mean
    let long = Cli::command().render_long_help().to_string();
    assert!(examples(&long) == examples(&help) && long.trim_end().ends_with(SAYS_MORE) && !help.contains(MORE_KFK), "{long}");
    assert!(long.contains(MORE_KFK) && MORE_KFK.contains("$KFK_HOME") && MORE_KFK.contains("Exit status: 0 success; 1 an error"), "{long}");
}

#[test]
fn a_default_that_a_help_names_is_the_default_of_the_setting() {
    let mut n = 0;
    for (name, _, mut c) in commands().into_iter().filter(|c| c.1) {
        let help = c.render_long_help().to_string().split_whitespace().collect::<Vec<_>>().join(" ");
        for said in help.split("the setting ").skip(1) {
            let key = said.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).next().unwrap();
            let default = kfk_store::DEFAULTS.iter().find(|d| d.0 == key).unwrap_or_else(|| panic!("`{name}` names a setting that is none: {key}")).1;
            if let Some(value) = said[key.len()..].strip_prefix(" (") {
                assert_eq!(value.split(')').next().unwrap(), default, "the default of {key}, as `{name}` says it");
                n += 1;
            }
        }
    }
    assert!(n >= 9, "only {n} defaults were found");
}

#[test]
fn no_line_of_a_help_is_wider_than_80_columns() {
    // (clap is built without `wrap_help` and breaks no line; what kfk is, the first line of `kfk -h`, is the one
    // line that is longer)
    let what = Cli::command().get_about().unwrap().to_string();
    let mut wide = vec![];
    for (name, _, mut c) in commands().into_iter().filter(|c| c.1) {
        for help in [c.render_help().to_string(), c.render_long_help().to_string()] {
            wide.extend(help.lines().filter(|l| l.chars().count() > 80 && *l != what).map(|l| format!("{name}: {l}")));
        }
    }
    wide.dedup();
    assert!(wide.is_empty(), "wider than 80 columns:\n{}", wide.join("\n"));
}
