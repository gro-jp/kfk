//! Where the settings file of a data home is kept. Every kfk reads `settings.json` of its data home and no other
//! file, so that a data home is never run by the settings of another (the default directory, the tmux session and
//! the web address are facts of one data home, and tests make data homes by the hundred). The file itself may be
//! somewhere else, where its owner keeps configuration: `settings.json` of the data home is then a link to it. The
//! installer keeps it so in the config directory, `~/.config/kfk/settings.json`, and `kfk config --move-to` in any
//! file that is named.
pub use crate::settings::kept_at;
use crate::settings::{parse, put, read, settings_path};
use anyhow::{anyhow, bail, Result};
use std::path::Path;

/// The file that holds the settings of a data home, as its owner finds it: where the link leads, or the data
/// home's own `settings.json`.
pub fn file_of(kh: &str) -> String {
    kept_at(kh).unwrap_or_else(|| settings_path(kh))
}

/// what `keep_at` did
#[derive(Debug, PartialEq, Eq, Clone)]
pub enum Moved {
    /// the file is there now, and the data home has a link to it
    Moved,
    /// a file that was there already is the data home's now: the data home had set nothing, or the same
    Taken,
    /// nothing: it was kept there already
    There,
    /// nothing: a link that was made by hand keeps it in this other file
    Elsewhere(String),
    /// the file is in the data home again; the file it was kept in is left as it is
    Home(String),
}

/// Keep the settings file of a data home in the file `to`, a path from the root, and leave a link to it in the
/// data home. Every kfk goes on reading `settings.json` of its data home and finds the file through the link, a
/// kfk of an earlier version that is still running among them; a change, by kfk or by hand, is made in the file.
/// With the data home's own `settings.json` for `to` the file comes back, and the link goes.
///
/// A file that is at `to` already is not written over. A data home that has set nothing takes it as its settings
/// (that is how a new data home gets what its owner had set before); one that names the same takes it too; one
/// that names something else is an error, which says so: kfk does not choose between two files. A link that was
/// made by hand, to another file, is left as it is.
///
/// The steps are in an order that leaves the settings whole whenever it is cut short: the file at `to` first, then
/// the link in the place of the data home's file, in one step, so that a kfk that reads meanwhile finds the file
/// or the link, and both say the same. Whoever calls this lets no other kfk write the file meanwhile
/// (`Store::keep_settings_at`).
pub fn keep_at(kh: &str, to: &str) -> Result<Moved> {
    let path = settings_path(kh);
    if !to.starts_with('/') {
        bail!("{to} is no path from the root: the settings file is kept where a full path says");
    }
    let vals = read(kh)?;
    // (whether `to` is the data home's own file is told from where the two directories really are: either may be
    // named through a link)
    let own = match (std::fs::canonicalize(kh), Path::new(to).parent().map(std::fs::canonicalize), Path::new(to).file_name()) {
        (Ok(home), Some(Ok(dir)), Some(name)) => dir.join(name) == home.join("settings.json"),
        _ => false,
    };
    match (kept_at(kh), own) {
        (None, true) => return Ok(Moved::There),
        (Some(was), true) => {
            put(Path::new(&path), &vals).map_err(|e| anyhow!("{path} cannot be written: {e}"))?;
            return Ok(Moved::Home(was));
        }
        (Some(was), false) => {
            let there = std::fs::canonicalize(to).is_ok_and(|to| to == Path::new(&was));
            return Ok(if there { Moved::There } else { Moved::Elsewhere(was) });
        }
        (None, false) => {}
    }
    let did = match std::fs::symlink_metadata(to).is_ok() {
        true => {
            let text = std::fs::read_to_string(to).map_err(|e| anyhow!("{to} cannot be read: {e}"))?;
            let theirs = parse(&text).map_err(|e| anyhow!("{to}: {e}. Put it right, or move it away"))?;
            if !vals.is_empty() && vals != theirs {
                bail!("{to} is there already, and does not say what {path} says: kfk does not choose between them. Move one of them away, or make them the same");
            }
            Moved::Taken
        }
        false => {
            let made = std::fs::create_dir_all(Path::new(to).parent().unwrap_or(Path::new("/"))).and_then(|_| put(Path::new(to), &vals));
            made.map_err(|e| anyhow!("{to} cannot be written: {e}"))?;
            Moved::Moved
        }
    };
    put_link(to, &path).map_err(|e| anyhow!("{path} cannot be made a link to {to}: {e}"))?;
    Ok(did)
}

/// A link to `to` in the place of the file `path`, in one step: made under another name first, which is not left
/// behind when that fails.
fn put_link(to: &str, path: &str) -> std::io::Result<()> {
    let new = format!("{path}.{}.link", std::process::id());
    let made = std::os::unix::fs::symlink(to, &new).and_then(|_| std::fs::rename(&new, path));
    if made.is_err() {
        let _ = std::fs::remove_file(&new);
    }
    made
}
