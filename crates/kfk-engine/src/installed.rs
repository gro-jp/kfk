//! Whether the kfk that is installed is another one by now than a process was started as. An installer puts a new
//! file where the binary is, and a process that runs goes on as the kfk it was started as: a loop of `kfk exec`
//! for as long as its ticket has work, which can be weeks. Such a loop takes no mend that was made to it since,
//! and it stands still once the settings file names a key that only a later kfk knows, since it cannot read the
//! file then and starts nothing while it cannot. So a loop looks at its own binary in every round
//! (`exec_stream`'s `round`), and in one in which nobody depends on its process it goes on as the file that is
//! there (`kfk _exec`), once that one has stood there for a while and has said that it takes the loop over.
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::time::{Duration, Instant};

/// what tells the file at a path from another that is put in its place
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Seen {
    dev: u64,
    ino: u64,
    size: u64,
    written: (i64, i64),
}

/// the file at `path` as it is now; `None` where no file is there to run (nothing, or a directory)
pub fn seen(path: &Path) -> Option<Seen> {
    let m = std::fs::metadata(path).ok().filter(|m| m.is_file())?;
    Some(Seen { dev: m.dev(), ino: m.ino(), size: m.size(), written: (m.mtime(), m.mtime_nsec()) })
}

/// The variable in which a kfk tells a kfk that it starts in the background what file it is started from, as that
/// file was a moment before (`Seen::told`).
pub const STARTED_AS: &str = "KFK_STARTED_AS";

impl Seen {
    /// as it is told to a process that is started from the file (`STARTED_AS`)
    pub fn told(&self) -> String {
        format!("{}:{}:{}:{}:{}", self.dev, self.ino, self.size, self.written.0, self.written.1)
    }

    /// what was told that way; `None` where the text is not that
    pub fn heard(text: &str) -> Option<Seen> {
        let n: Vec<&str> = text.split(':').collect();
        let [dev, ino, size, secs, nanos] = n[..] else { return None };
        Some(Seen { dev: dev.parse().ok()?, ino: ino.parse().ok()?, size: size.parse().ok()?, written: (secs.parse().ok()?, nanos.parse().ok()?) })
    }
}

/// The file a process was started from. Whoever started it told it (`told`: the value of `STARTED_AS`), having
/// looked just before. Where it was not told (a kfk of before v0.0.28 started it, or a hand), it is taken to be the
/// file that is at `path` now. That is wrong where another file was put there after the process began and before
/// it looked: the process then takes the new file for its own, and never goes on as it. One that was told can only
/// take itself for an older file than it is, and then goes on as the same kfk once, which harms nothing.
pub fn started_as(told: Option<&str>, path: &Path) -> Option<Seen> {
    told.and_then(Seen::heard).or_else(|| seen(path))
}

/// What a kfk says, after its name and its version, when it is asked whether it takes a loop over
/// (`kfk _exec <ticket> <jobs> --fits`) and does: `kfk 0.0.28 takes the loop over`.
pub const TAKES: &str = "takes the loop over";

/// Whether what a file said, asked that way, is that answer: the one line, and nothing beside it. `None` is a file
/// that did not end well in time. A file that says nothing, something else, or more than that has not said it.
pub fn takes_over(said: Option<&str>) -> bool {
    said.map(str::trim_end).is_some_and(|said| said.starts_with("kfk ") && said.ends_with(TAKES) && !said.contains('\n'))
}

/// One that looks at a file from time to time, to tell when another has been put in its place and has stood there
/// unchanged for a while. A file that is still being written (copied over the old one, and not moved there whole)
/// changes from one look to the next, and is not one to run yet.
pub struct Watch {
    was: Option<Seen>,
    new: Option<(Seen, Instant)>,
}

impl Watch {
    /// `was` is the file as the process that looks was started from it
    pub fn of(was: Option<Seen>) -> Watch {
        Watch { was, new: None }
    }

    /// `now` is the file as it is at `at`. True once it is another than at the start and has been this one for
    /// `rest`. Where it could not be seen, at the start or now, nothing is known, and a process goes on as it is.
    pub fn replaced(&mut self, now: Option<Seen>, at: Instant, rest: Duration) -> bool {
        match (self.was, now, self.new) {
            (Some(was), Some(now), Some((new, since))) if was != now && new == now => at.duration_since(since) >= rest,
            (Some(was), Some(now), _) if was != now => {
                self.new = Some((now, at));
                rest.is_zero()
            }
            _ => {
                self.new = None;
                false
            }
        }
    }

    /// Whether the file is to be asked now whether it takes the process over: it has been `replaced`, and the round
    /// is a `quiet` one, in which nobody depends on the process. A round that is not quiet is looked in all the
    /// same: the time the file has stood there counts through it.
    pub fn due(&mut self, now: Option<Seen>, at: Instant, rest: Duration, quiet: bool) -> bool {
        self.replaced(now, at, rest) && quiet
    }

    /// The file that was told could not be gone on as (it does not run, or does not take the process over): from
    /// now on it is the one that is there, and only another after it is told.
    pub fn stay(&mut self) {
        self.was = self.new.take().map(|(new, _)| new).or(self.was);
    }
}
