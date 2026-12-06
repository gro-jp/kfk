//! The settings file of a data home, `settings.json`: one JSON object that names what was set. A setting it does
//! not name is at its default (`defaults::DEFAULTS`), so a default that a later version of kfk changes reaches a
//! data home that never set it (decided 2026-12-05).
//!
//! The file is read strictly. One that cannot be understood is an error for the kfk that reads it, and is never
//! taken for one that sets nothing: the flags that sessions are started with are settings, and a file that fell
//! back to the defaults without a word would start them with rights its owner had taken away. That goes for a file
//! with nothing in it as well, which is what an editor that writes in place, or a full disk, leaves for a moment:
//! what sets nothing is `{}`, or no file at all. kfk never leaves a file with nothing in it itself (`write`).
use crate::{defaults::DEFAULTS, schema::RENAMES};
use anyhow::{anyhow, bail, Result};
use serde_json::Value;
use std::collections::BTreeMap;
use std::io::Write;
use std::os::unix::fs::MetadataExt;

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
pub fn read(kh: &str) -> Result<BTreeMap<String, String>> {
    let path = settings_path(kh);
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(BTreeMap::new()),
        Err(e) => bail!("{path} cannot be read: {e}"),
    };
    parse(&text).map_err(|e| anyhow!("{path}: {e}. Put it right, or move it away to start from the defaults"))
}

/// Write the file whole, under another name first: a kfk that reads meanwhile sees the old file or the new one,
/// and never one with nothing in it yet. This is the only place kfk writes the file from.
pub fn write(kh: &str, vals: &BTreeMap<String, String>) -> Result<()> {
    let path = settings_path(kh);
    let new = format!("{path}.{}.new", std::process::id());
    // (through to the disk before it takes the name: after a power cut the file is the old one or the new one)
    let put = || -> std::io::Result<()> {
        let mut f = std::fs::File::create(&new)?;
        f.write_all(render(vals).as_bytes())?;
        f.sync_all()?;
        std::fs::rename(&new, &path)
    };
    put().map_err(|e| {
        let _ = std::fs::remove_file(&new);
        anyhow!("{path} cannot be written: {e}")
    })
}

/// What tells one state of the file from another without reading it: which file it is, when it was written and
/// how long it is. `None`: there is no file.
pub fn stamp(kh: &str) -> Option<(u64, i64, i64, u64)> {
    let m = std::fs::metadata(settings_path(kh)).ok()?;
    Some((m.ino(), m.mtime(), m.mtime_nsec(), m.len()))
}
