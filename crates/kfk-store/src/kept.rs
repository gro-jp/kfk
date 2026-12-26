//! Where the settings file of a data home is kept. Every kfk reads `settings.json` of its data home and no other
//! file, so that a data home is never run by the settings of another (the default directory, the tmux session and
//! the web address are facts of one data home, and tests make data homes by the hundred). The file itself may be
//! somewhere else, where its owner keeps configuration: `settings.json` of the data home is then a link to it. The
//! installer keeps it so in the config directory, `~/.config/kfk/settings.json`, and `kfk config --move-to` in any
//! file that is named.
pub use crate::settings::kept_at;
use crate::settings::{parse, read, render, settings_path};
use anyhow::{anyhow, bail, Result};
use std::collections::BTreeMap;
use std::io::Write;
use std::os::unix::fs::MetadataExt;
use std::path::{Component, Path};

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
    /// nothing: a link that is there already keeps it in this other file
    Elsewhere(String),
    /// the file is in the data home again; the file it was kept in is left as it is
    Home(String),
}

/// Keep the settings file of a data home in the file `to`, a path from the root, and leave a link to it in the
/// data home. Every kfk goes on reading `settings.json` of its data home and finds the file through the link, a
/// kfk of an earlier version that is still running among them; a change, by kfk or by hand, is made in the file.
/// With the data home's own `settings.json` for `to` the file comes back, and the link goes.
///
/// A file that is at `to` when kfk looks is not written over. A data home that has set nothing takes it as its
/// settings (that is how a new data home gets what its owner had set before); one that names the same takes it
/// too; one that names something else is an error, which says so: kfk does not choose between two files. A link
/// that is in the data home already, to another file, is left as it is: kfk cannot tell who made it.
///
/// Refused, each with its sentence: a path that goes through `..`, a link at `to` that leads nowhere, and a `to`
/// that is or may be the data home's own file by another road (a link that leads back to it, a second name
/// beside it): kept there, the file would be a link to itself.
///
/// The steps are in an order that leaves the settings whole whenever it is cut short: the file at `to` first, then
/// the link in the place of the data home's file, in one step, so that a kfk that reads meanwhile finds the file
/// or the link, and both say the same. Whoever calls this lets no other kfk of this data home write the file
/// meanwhile (`Store::keep_settings_at`); two data homes that are moved to one new file at one moment are not kept
/// apart by it, and are not to go by one file anyway.
pub fn keep_at(kh: &str, to: &str) -> Result<Moved> {
    let path = settings_path(kh);
    if !to.starts_with('/') {
        bail!("{to} is no path from the root: the settings file is kept where a full path says");
    }
    // (Where such a path leads is known only once the directories on its way are made, and by then the file it
    // leads back to would be written over unread. The command line has tidied what was typed.)
    if Path::new(to).components().any(|c| c == Component::ParentDir) {
        bail!("{to} goes through `..`: name the file by the path that leads straight to it");
    }
    let vals = read(kh)?;
    // Whether `to` names the data home's own file. It is told by which file it is, where there is one: the same
    // name is reached by more than one path (a directory that is named through a link, letters of the other case
    // where the disk does not tell them apart). Where the data home has no file yet, it is told from where the two
    // directories really are.
    let own = match same(Path::new(to), Path::new(&path)) {
        Some(true) => true,
        None => bail!("{to} and {path} are one file under two names (a hard link beside it, or the same name in other letters), and kfk cannot tell which: name another file"),
        Some(false) => match (std::fs::canonicalize(kh), Path::new(to).parent().map(std::fs::canonicalize), Path::new(to).file_name()) {
            (Ok(home), Some(Ok(dir)), Some(name)) => dir.join(name) == home.join("settings.json"),
            _ => false,
        },
    };
    // do the two lead to one file, each through whatever links are on its way?
    let one = || match (std::fs::canonicalize(to), std::fs::canonicalize(&path)) {
        (Ok(a), Ok(b)) => same(&a, &b),
        _ => Some(false),
    };
    match (kept_at(kh), own) {
        (None, true) => return Ok(Moved::There),
        (Some(was), true) => {
            put(Path::new(&path), &vals).map_err(|e| anyhow!("{path} cannot be written: {e}"))?;
            return Ok(Moved::Home(was));
        }
        // (a second name beside the file the settings are kept in is not known to be that file: the link is left)
        (Some(was), false) => return Ok(if one() == Some(true) { Moved::There } else { Moved::Elsewhere(was) }),
        (None, false) => {}
    }
    let bare = std::fs::symlink_metadata(&path).is_err();
    let did = match std::fs::symlink_metadata(to).is_ok() {
        true => {
            // (a link that is there and leads nowhere is said in words, as it is for the data home's own link)
            let text = std::fs::read_to_string(to).map_err(|e| match std::fs::read_link(to) {
                Ok(at) if e.kind() == std::io::ErrorKind::NotFound => anyhow!("{to} is a link to {} that leads nowhere: take it away, or name another file", at.display()),
                _ => anyhow!("{to} cannot be read: {e}"),
            })?;
            let theirs = parse(&text).map_err(|e| anyhow!("{to}: {e}. Put it right, or move it away"))?;
            if !vals.is_empty() && vals != theirs {
                bail!("{to} is there already, and does not say what {path} says: kfk does not choose between them. Move one of them away, or make them the same");
            }
            Moved::Taken
        }
        false => {
            let dir = Path::new(to).parent().unwrap_or(Path::new("/"));
            let made = std::fs::create_dir_all(dir).and_then(|_| put(Path::new(to), &vals));
            made.map_err(|e| anyhow!("{to} cannot be written: {e}"))?;
            // (The name is put on the disk before the data home's file gives way to a link to it: the two may be
            // on different disks, and nothing else puts their two renamings in order. A disk that does not do this
            // for a directory is not held against the move.)
            let _ = std::fs::File::open(dir).and_then(|d| d.sync_all());
            Moved::Moved
        }
    };
    // `to` is another name, and still it may lead to the data home's own file: through a link there that leads
    // back to it, or because the disk takes the two names for one (a data home without a file, and `settings.json`
    // in letters of the other case). A link to `to` in the place of that file would lead to itself, and the only
    // copy of the settings would be gone. Asked last, with everything as the link would find it.
    let leads = one();
    let made = match leads {
        Some(false) => put_link(to, &path).map_err(|e| anyhow!("{path} cannot be made a link to {to}: {e}")),
        Some(true) => Err(anyhow!("{to} leads to {path}, the data home's own file: kept there, the file would be a link to itself. Name another file, or take away the link at {to} if there is one")),
        None => Err(anyhow!("{to} leads to another name of {path}, the data home's own file (a hard link beside it, or the same name in other letters), and kfk cannot tell which: name another file")),
    };
    // (A file that this call wrote there is taken away again. Left behind where the link could not be made, it
    // would be met as a stranger's the next time, and no longer taken once a setting has changed. Where it turned
    // out to be the data home's own file by another name, it goes only if the data home had no file before, and
    // has none again: a file that was there is never taken away.)
    if made.is_err() && did == Moved::Moved && (leads == Some(false) || bare) {
        let _ = std::fs::remove_file(to);
    }
    made.map(|_| did)
}

/// Which file a path names, a link as itself: the file's disk and its number there, and those of the directory it
/// is in. The directory is part of it because a file can have a second name elsewhere (a hard link): to kfk that
/// is another file, since kfk writes a file by putting a new one in its place, which the second name does not
/// follow. None: there is no such file.
fn entry(p: &Path) -> Option<(u64, u64, u64, u64)> {
    let (file, dir) = (std::fs::symlink_metadata(p).ok()?, std::fs::metadata(p.parent()?).ok()?);
    Some((file.dev(), file.ino(), dir.dev(), dir.ino()))
}

/// Do the two paths name one file, a link as itself? They do where the four numbers of `entry` agree and the
/// paths end in the same word, or the file has one name only (the paths then differ in how they get there, or in
/// their letters on a disk that takes both). `None`: the numbers agree, the words differ and the file has a
/// second name. The two may then be two names of it in one directory (a hard link beside it), which to kfk are two
/// files, and no number tells that from one name in other letters: kfk cannot tell.
fn same(a: &Path, b: &Path) -> Option<bool> {
    let (one, other) = (entry(a), entry(b));
    if one.is_none() || one != other {
        return Some(false);
    }
    let names = std::fs::symlink_metadata(a).map_or(1, |m| m.nlink());
    (a.file_name() == b.file_name() || names < 2).then_some(true)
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
