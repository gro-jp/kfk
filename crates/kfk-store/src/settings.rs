//! The settings file of a data home, `settings.json`: one JSON object that names what was set. A setting it does
//! not name is at its default (`defaults::DEFAULTS`), so a default that a later version of kfk changes reaches a
//! data home that never set it (decided 2026-12-05).
//!
//! The file is read strictly. One that cannot be understood is an error for the kfk that reads it, and is never
//! taken for one that sets nothing: the flags that sessions are started with are settings, and a file that fell
//! back to the defaults without a word would start them with rights its owner had taken away. That goes for a file
//! with nothing in it as well, which is what an editor that writes in place, or a full disk, leaves for a moment:
//! what sets nothing is `{}`, or no file at all. kfk never leaves a file with nothing in it itself (`write`).
//!
//! No file is not taken at its word at once either. An editor that saves by renaming (vim and nvim, as they come)
//! takes the file away and writes a new one, which has nothing in it for a moment: a kfk that took that moment for
//! "nothing set" would start sessions on the defaults, and one that wrote then would leave a file that names only
//! its own setting. `read` looks again for a moment before it believes either.
//!
//! The file may be a link: kfk reads and writes the file it leads to, and the link stays. That is how the file is
//! kept where its owner's other configuration is (`kept::keep_at`: the installer keeps it in `~/.config/kfk`, and
//! a file among one's dotfiles works the same way), while every kfk goes on finding it in the data home. A link
//! that leads nowhere is an error, as a file that cannot be understood is: taken for no file, it would give the
//! defaults without a word.
use crate::{defaults::DEFAULTS, schema::RENAMES};
use anyhow::{anyhow, bail, Result};
use serde_json::Value;
use std::collections::BTreeMap;
use std::io::Write;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// How many more times a file that is not there, or cannot be understood, is looked at before that is believed, and
/// how long apart: a tenth of a second in all, many times the few milliseconds that an editor that saves by renaming
/// leaves the file away or empty.
const LOOKS: u32 = 4;
const APART: Duration = Duration::from_millis(25);

pub fn settings_path(kh: &str) -> String {
    format!("{kh}/settings.json")
}

/// The one text of a number, however it was written (`1e3`, `1000.0`, ` +1000`): a whole number without a point or
/// an exponent, anything else as the shortest decimal that is read back as the same number; never an exponent, and
/// no sign before a zero. A setting reaches what uses it as text (a port, the window of a session), and what
/// `kfk config` answers when a number is set must be what every later reading gives. `None`: it is no number, or
/// none that can be held (`inf`, `1e999`).
///
/// A number is what a 64-bit float holds. Whole numbers are exact up to 2^53 (9007199254740992). A larger one is
/// written as the shortest digits that are read back as the same number, filled up with zeros
/// (18446744073709551615 is 18446744073709552000), which is its text from then on.
fn one_spelling(said: &str) -> Option<String> {
    let n = said.trim().parse::<f64>().ok().filter(|n| n.is_finite())?;
    // Rust writes a float in just that text, but for the zero that has a sign
    Some(if n == 0.0 { "0".to_string() } else { n.to_string() })
}

/// The default of a setting, which also tells what it may be. A name that is no setting is an error, which says
/// the name of now for one that a setting had before: only a file is read under such a name (`parse`).
pub fn default_of(k: &str) -> Result<&'static str> {
    match (DEFAULTS.iter().find(|d| d.0 == k), RENAMES.iter().find(|r| r.0 == k)) {
        (Some(d), _) => Ok(d.1),
        (None, Some(r)) => bail!("unknown setting {k:?}: it is called {} now", r.1),
        (None, None) => bail!("unknown setting {k:?} (kfk config lists them)"),
    }
}

/// A value for a setting, as kfk keeps it (text), from what the file or the command line gives. What a setting
/// may be is told from its default: a number, `on` or `off`, or text.
pub fn value_of(k: &str, v: &Value) -> Result<String> {
    let default = default_of(k)?;
    let (number, onoff) = (default.parse::<f64>().is_ok(), ["on", "off"].contains(&default));
    // a number of the file and one that is text (the command line, a row of before, quotes in the file) go the
    // same way to their one text
    let n = match v { Value::Number(n) if number => one_spelling(&n.to_string()), Value::String(s) if number => one_spelling(s), _ => None };
    match (n, v) {
        (Some(n), _) => Ok(n),
        (_, Value::Bool(b)) if onoff => Ok(if *b { "on" } else { "off" }.to_string()),
        (_, Value::String(s)) if onoff && ["on", "off"].contains(&s.as_str()) => Ok(s.clone()),
        (_, Value::String(s)) if !number && !onoff => Ok(s.clone()),
        _ => bail!("{k} must be {}, and {v} is not", if number { "a number" } else if onoff { "\"on\" or \"off\"" } else { "text in quotes" }),
    }
}

/// What a settings file says: the settings it names, each under the name it has now. A file with nothing in it
/// does not say that nothing is set (see the top of this file): that is `{}`.
pub fn parse(text: &str) -> Result<BTreeMap<String, String>> {
    if text.trim().is_empty() {
        bail!("it has nothing in it (a file that sets nothing is {{}})");
    }
    let said: Value = serde_json::from_str(text).map_err(|e| anyhow!("it is not JSON ({e})"))?;
    let Value::Object(said) = said else { bail!("it must be one JSON object: {{ \"key\": value, ... }}") };
    let mut vals = BTreeMap::new();
    for (k, v) in &said {
        // A setting that was renamed since the file was written is read under the name it has now, so the next
        // writing of the file names it so. Its value must fit all the same.
        let now = RENAMES.iter().find(|r| r.0 == k).map_or(k.as_str(), |r| r.1);
        let v = value_of(now, v).map_err(|e| if now == k { e } else { anyhow!("{e} ({k} is called {now} now)") })?;
        // named under both names, what the name of now says stands
        if now == k || !said.contains_key(now) {
            vals.insert(now.to_string(), v);
        }
    }
    Ok(vals)
}

/// The file for these settings: in the order `kfk config` lists them, a number as a number. The reading of JSON
/// is not exact for the longest numbers (some of more than fifteen digits come back as their neighbour): such a
/// one is written in quotes, as is one that JSON does not write, because text is read exactly (`one_spelling`).
pub fn render(vals: &BTreeMap<String, String>) -> String {
    let mut lines = vec![];
    for (k, default) in DEFAULTS.iter().filter(|d| vals.contains_key(d.0)) {
        let v = &vals[*k];
        let number = default.parse::<f64>().is_ok() && serde_json::from_str::<Value>(v).is_ok_and(|read| value_of(k, &read).is_ok_and(|read| read == *v));
        lines.push(format!("  {}: {}", Value::String(k.to_string()), if number { v.clone() } else { Value::String(v.clone()).to_string() }));
    }
    if lines.is_empty() { "{}\n".to_string() } else { format!("{{\n{}\n}}\n", lines.join(",\n")) }
}

/// The settings a data home's file names; none when there is no file, which is how a data home begins. An error
/// names the file.
///
/// A file that is not there, or cannot be understood, is looked at again (`LOOKS`) before that is believed: it may
/// be an editor's save in the middle (see the top of this file). The first look that reads the file is what it
/// says; when none does, the last one stands, so no file still sets nothing, a moment later, and a file that stays
/// broken is its error. After the first open of a data home the file is there (`Store::carry_over` writes it), so a
/// kfk does not wait for it; only a data home whose owner moved the file away pays the pause, at each start, which
/// is little.
pub fn read(kh: &str) -> Result<BTreeMap<String, String>> {
    let mut said = look(kh);
    for _ in 0..LOOKS {
        if matches!(said, Ok(Some(_))) {
            break;
        }
        std::thread::sleep(APART);
        said = look(kh);
    }
    Ok(said?.unwrap_or_default())
}

/// One look at the file: the settings it names, or `None` when there is no file. `read` looks again where this
/// does not read the file; the carrying over at the first open of a data home looks once (`Store::carry_over`).
pub(crate) fn look(kh: &str) -> Result<Option<BTreeMap<String, String>>> {
    let path = settings_path(kh);
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        // (a link that is there is not "no file", wherever it leads. What it leads to may be a link that is there in
        // its turn, so the error says that the link leads nowhere, which holds either way.)
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => match std::fs::read_link(&path) {
            Ok(to) => bail!("{path}: it is a link to {} that leads nowhere. Put it right, or move it away to start from the defaults", to.display()),
            Err(_) => return Ok(None),
        },
        Err(e) => bail!("{path} cannot be read: {e}"),
    };
    // (where the file is kept elsewhere, the error names that file too: it is the one its owner wrote)
    let named = kept_at(kh).map_or(path.clone(), |at| format!("{path} (a link to {at})"));
    parse(&text).map(Some).map_err(|e| anyhow!("{named}: {e}. Put it right, or move it away to start from the defaults"))
}

/// Where the settings file of a data home is kept when that is not the data home itself: the file that its link
/// leads to (`kept::keep_at`). `None`: the file is in the data home, or there is none, or its link leads nowhere.
pub fn kept_at(kh: &str) -> Option<String> {
    let path = settings_path(kh);
    std::fs::read_link(&path).ok()?;
    Some(std::fs::canonicalize(&path).ok()?.to_string_lossy().into_owned())
}

/// Write the file whole, under another name first: a kfk that reads meanwhile sees the old file or the new one,
/// and never one with nothing in it yet. This is the only place kfk writes the file from.
///
/// A file that is a link is written where the link leads, and the link stays: renamed onto the link, the new file
/// would take its place, and what its owner writes into the file the link led to would no longer reach kfk. A link
/// that leads nowhere is not written over, for the same reason. Where there is nothing yet, the file is made.
///
/// The file a link leads to is written as kfk writes its own, by a new file in the same directory, so kfk must be
/// let write in that directory too. When it is not (a link into a directory that is read only), the error names the
/// file the link leads to and its directory: the link's own directory is the data home, where kfk may write, and
/// the reason would be looked for there.
pub fn write(kh: &str, vals: &BTreeMap<String, String>) -> Result<()> {
    let path = settings_path(kh);
    // (told from the file itself, and not from where its path resolves to: the path of a data home may go through
    // a link of its own, as the temporary directory of macOS does, and its file is no link)
    let (to, link): (PathBuf, bool) = match (std::fs::read_link(&path), std::fs::canonicalize(&path)) {
        (Ok(_), Ok(to)) => (to, true),
        (Ok(first), Err(_)) => bail!("{path} cannot be written: it is a link to {} that leads nowhere", first.display()),
        (Err(_), _) => (path.clone().into(), false),
    };
    put(&to, vals).map_err(|e| {
        if link {
            return anyhow!("{path} cannot be written: it is a link to {}, which is written by making a new file in {}: {e}", to.display(), to.parent().unwrap_or(&to).display());
        }
        anyhow!("{path} cannot be written: {e}")
    })
}

/// The settings as the file `to`, written whole under another name first: beside the file it is to be, so that the
/// renaming stays on one disk, and through to the disk before it takes the name, so that after a power cut the
/// file is the old one or the new one. What was written under the other name is not left behind when that fails.
pub(crate) fn put(to: &Path, vals: &BTreeMap<String, String>) -> std::io::Result<()> {
    let mut new = to.to_path_buf().into_os_string();
    new.push(format!(".{}.new", std::process::id()));
    let put = || -> std::io::Result<()> {
        let mut f = std::fs::File::create(&new)?;
        f.write_all(render(vals).as_bytes())?;
        f.sync_all()?;
        std::fs::rename(&new, to)
    };
    let made = put();
    if made.is_err() {
        let _ = std::fs::remove_file(&new);
    }
    made
}

/// What tells one state of the file from another without reading it: which file it is, when it was written and
/// how long it is; through a link, of the file it leads to. Of a link that leads nowhere it is the link's own, so
/// that taking the link away is a change as well. `None`: there is no file.
pub fn stamp(kh: &str) -> Option<(u64, i64, i64, u64)> {
    let path = settings_path(kh);
    let m = std::fs::metadata(&path).or_else(|_| std::fs::symlink_metadata(&path)).ok()?;
    Some((m.ino(), m.mtime(), m.mtime_nsec(), m.len()))
}
