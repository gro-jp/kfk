//! the directory kfk starts in: how a path that was named is read, and what is offered when it cannot be used
use anyhow::{bail, Result};

/// A directory as it was named, on the command line or at a question, as a path from the root: `~` is the user's
/// home (the shell does not see what is typed at a question, nor `--dir=~/x`), and what does not start at the
/// root starts in `cwd`, the directory kfk was called in. Nothing is looked up, so the directory need not be
/// there. `cwd` is `None` when the system cannot say which directory kfk was called in (it was removed under the
/// shell that is still in it, or a directory above it cannot be read). A path that starts in it cannot be told
/// then, and is refused: read from the root instead, `.` would be `/`. A name of blanks names no directory: read
/// as a path from here, it would be the directory kfk was called in, taken without a word.
pub fn abs_dir(named: &str, cwd: Option<&str>, user_home: &str) -> Result<String> {
    let named = named.trim();
    if named.is_empty() {
        bail!("no directory was named (the path is empty)")
    } else if named == "~" {
        Ok(user_home.to_string())
    } else if let Some(rest) = named.strip_prefix("~/") {
        Ok(format!("{user_home}/{rest}"))
    } else if named.starts_with('/') {
        Ok(named.to_string())
    } else if let Some(cwd) = cwd {
        Ok(format!("{cwd}/{named}"))
    } else {
        bail!("{named:?} is a path from the current directory, which cannot be told (it was removed, or a directory above it cannot be read). Give a full path (/... or ~/...)")
    }
}

/// A path from the root without `.`, `..` and doubled or trailing slashes, by its words alone. For a directory
/// that is not there, which cannot be asked where it really is.
pub fn tidy_path(path: &str) -> String {
    let mut parts: Vec<&str> = vec![];
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => drop(parts.pop()),
            part => parts.push(part),
        }
    }
    format!("/{}", parts.join("/"))
}

/// A path as it is typed at a question, where no shell reads it: one pair of quotes around it is taken off, and
/// without quotes a backslash only says that the next character is meant as it is (a folder that is dragged into
/// a terminal arrives as `/Volumes/my\ data`).
pub fn typed_path(answer: &str) -> String {
    let answer = answer.trim();
    for quote in ['"', '\''] {
        if let Some(inner) = answer.strip_prefix(quote).and_then(|a| a.strip_suffix(quote)) {
            return inner.to_string();
        }
    }
    let (mut path, mut chars) = (String::new(), answer.chars());
    while let Some(c) = chars.next() {
        path.push(if c == '\\' { chars.next().unwrap_or(c) } else { c });
    }
    path
}

/// one thing `kfk up` offers when it has no directory to start in
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DirOffer {
    /// the directory that is saved as the default
    Default,
    /// the directory kfk was called in
    Here,
    /// make the directory that was asked for
    Create,
}

/// Whether a directory can be made at `path`, where there is none: the nearest thing that is there, at the path
/// or above it, has to be a directory. Under a file nothing can be made, nor at or under a link that leads
/// nowhere. `what_is_at` says of a path whether what is there is a directory, and `None` where nothing is; a
/// link that leads nowhere is there, and is no directory.
pub fn can_be_made(path: &str, what_is_at: &dyn Fn(&str) -> Option<bool>) -> bool {
    std::path::Path::new(path).ancestors().find_map(|a| what_is_at(&a.to_string_lossy())).unwrap_or(false)
}

/// What `kfk up` offers when the directory it was to start in cannot be used, in the order it is listed.
/// `wanted`: the directory that was asked for and is not a directory, with whether it cannot be made (something
/// else is at its path, or what is above it is no directory). `default`: the saved default, given only when it
/// is a directory and is not the one that was asked for. `here`: the directory kfk was called in, if it is still
/// there. A directory is offered once: where the default is also here, it is offered as the default.
pub fn dir_offers(wanted: Option<(&str, bool)>, default: Option<&str>, here: Option<&str>) -> Vec<(DirOffer, String)> {
    let mut offers = vec![];
    offers.extend(default.map(|d| (DirOffer::Default, d.to_string())));
    offers.extend(here.filter(|h| Some(*h) != default).map(|h| (DirOffer::Here, h.to_string())));
    offers.extend(wanted.filter(|w| !w.1).map(|w| (DirOffer::Create, w.0.to_string())));
    offers
}

/// what was answered to the question of `kfk up`
#[derive(Debug, PartialEq)]
pub enum DirAnswer {
    /// one of the offers, counted from 0
    Offer(usize),
    /// the path of another directory, as `typed_path` reads it
    Path(String),
    /// a number that no offer has
    NoSuch(String),
    /// nothing but the Enter key
    Nothing,
}

/// The answer to the question of `kfk up`, which lists `offers` things by number: a number takes one of them,
/// anything else is the path of another directory. (A directory whose name is a number is given as `./7`.)
pub fn dir_answer(answer: &str, offers: usize) -> DirAnswer {
    let answer = answer.trim();
    if answer.is_empty() {
        DirAnswer::Nothing
    } else if !answer.chars().all(|c| c.is_ascii_digit()) {
        DirAnswer::Path(typed_path(answer))
    } else {
        match answer.parse::<usize>() {
            Ok(n) if (1..=offers).contains(&n) => DirAnswer::Offer(n - 1),
            _ => DirAnswer::NoSuch(answer.to_string()),
        }
    }
}
