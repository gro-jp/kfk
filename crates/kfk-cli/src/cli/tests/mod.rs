//! What was agreed of the command line, and that its help says what kfk does, held against the tree as clap builds
//! it. Here are the helpers; forms.rs holds the short forms and what is parsed, help.rs what the help says.
use super::*;
use clap::{Arg, Command, CommandFactory};

mod forms;
mod help;

/// The commands of the tree as clap has them once it is built for parsing (`-h`, `-V` and `help` in place), each
/// with its full name (`kfk task add`) and whether people see it: not a command that is hidden or under one.
/// The copies of the tree that clap puts under `help` are left out.
fn commands() -> Vec<(String, bool, Command)> {
    fn walk(c: &Command, name: String, seen: bool, out: &mut Vec<(String, bool, Command)>) {
        let seen = seen && !c.is_hide_set();
        out.push((name.clone(), seen, c.clone()));
        for sub in c.get_subcommands().filter(|_| c.get_name() != "help") {
            walk(sub, format!("{name} {}", sub.get_name()), seen, out);
        }
    }
    let mut root = Cli::command();
    root.build();
    let mut out = vec![];
    walk(&root, "kfk".into(), true, &mut out);
    out
}

/// what clap adds to every command by itself
fn own(a: &Arg) -> bool {
    !["help", "version"].contains(&a.get_id().as_str())
}

/// what an argument or option is written as, for a message: `<SLOT>`, `--dir`
fn written(a: &Arg) -> String {
    match a.get_long() {
        Some(long) => format!("--{long}"),
        None => format!("<{}>", a.get_value_names().unwrap_or_default().iter().map(|v| v.to_string()).collect::<Vec<_>>().join(" ")),
    }
}

/// A command line in words, as a shell splits it, for the plain quoting the examples use: words, `'...'` and
/// `"..."`, and a comment from a `#` that begins a word to the end of the line.
fn words(line: &str) -> Vec<String> {
    let (mut out, mut word, mut quote, mut open) = (vec![], String::new(), None, false);
    for c in line.chars() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), c) => word.push(c),
            (None, '\'' | '"') => (quote, open) = (Some(c), true),
            (None, '#') if !open => break,
            (None, c) if c.is_whitespace() => {
                out.extend(open.then(|| std::mem::take(&mut word)));
                open = false;
            }
            (None, c) => {
                word.push(c);
                open = true;
            }
        }
    }
    assert!(quote.is_none(), "a quote is left open in: {line}");
    out.extend(open.then_some(word));
    out
}

fn parse(line: &str) -> Result<Cli, clap::Error> {
    Cli::try_parse_from(words(line))
}

/// the command lines of the examples in a help text: what begins with `kfk ` between `Examples:` and an empty line
fn examples(help: &str) -> Vec<String> {
    let mut lines = help.lines();
    let mut out = vec![];
    while lines.by_ref().any(|l| l.trim() == "Examples:") {
        out.extend(lines.by_ref().map(str::trim).take_while(|l| !l.is_empty()).filter(|l| l.starts_with("kfk ")).map(str::to_string));
    }
    out
}

#[test]
fn words_are_split_as_a_shell_splits_them() {
    assert_eq!(words("kfk task add 'the release' -k goal"), ["kfk", "task", "add", "the release", "-k", "goal"]);
    assert_eq!(words("kfk config agent_flags -- \"--permission-mode acceptEdits\""), ["kfk", "config", "agent_flags", "--", "--permission-mode acceptEdits"]);
    assert_eq!(words("  kfk up -d .    # here, and it's kept"), ["kfk", "up", "-d", "."]);
    assert_eq!(words("kfk task note T-1 '' a#b"), ["kfk", "task", "note", "T-1", "", "a#b"]);
    assert_eq!(examples("Examples:\n  kfk up    # start\n  then wait\n  kfk down\n\nkfk <command> --help"), ["kfk up    # start", "kfk down"]);
}
