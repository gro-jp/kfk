//! A change to a number setting that a page asks for: checked against what a page may set (`tunable`), then made
//! and recorded in one write transaction of the store, where the switch for such changes (`web_settings`) is on
//! in the file as that transaction finds it.
//!
//! `kfk config` does not come this way: it takes every setting and any number, and records nothing.
use crate::config::Read;
use crate::tunable::{default_of, Tunable, TUNABLES};
use crate::{settings, Store};
use anyhow::Result;

/// why a page's change is not taken
#[derive(Debug, PartialEq, Eq)]
pub enum Refused {
    /// the key is none of the settings that a page may change
    NoSuch,
    /// what was typed is not a whole number in digits
    NotDigits,
    /// the number is outside what a page may set for the key (`Tunable`: `from`, `to`, and whether 0)
    Outside,
    /// the switch `web_settings` is not on in the file as the change found it
    Off,
}

/// A change that a page may make. There is no way to one but `set` and `unset`, so what `Store::tune` is given
/// has been checked.
pub struct Change {
    t: &'static Tunable,
    /// the number to set, in its one text; none: back to the default
    number: Option<String>,
}

/// what a change came to
#[derive(Debug, PartialEq, Eq)]
pub enum Tuned {
    /// the file names the number now; `was` is what was in force before
    Set { now: String, was: String },
    /// the file no longer names the key, which is at its default, `now`; `was` is what the file said
    Unset { now: String, was: String },
    /// nothing was written: `now` is in force already
    Same { now: String },
}

/// the setting `key`, where it is one that a page may change
pub fn find(key: &str) -> Result<&'static Tunable, Refused> {
    TUNABLES.iter().find(|t| t.key == key).ok_or(Refused::NoSuch)
}

/// The setting `key` to the number that was typed as `text`. Digits and nothing else: no sign, no point, no
/// exponent and no space, all of which `kfk config` takes. What is kept is the number's one text (0012 is 12).
pub fn set(key: &str, text: &str) -> Result<Change, Refused> {
    let t = find(key)?;
    if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
        return Err(Refused::NotDigits);
    }
    // more digits than a number of 64 bits holds are above every upper end
    let n = text.parse::<u64>().unwrap_or(u64::MAX);
    if (t.from..=t.to).contains(&n) || (n == 0 && t.zero) {
        Ok(Change { t, number: Some(n.to_string()) })
    } else {
        Err(Refused::Outside)
    }
}

/// the setting `key` back to its default: the file no longer names it
pub fn unset(key: &str) -> Result<Change, Refused> {
    Ok(Change { t: find(key)?, number: None })
}

impl Store {
    /// Make a change that a page asked for, and record it (an event of the kind `config`, on no ticket). One
    /// write transaction of the store, in which the file is read as it is now: another kfk, or a hand, may have
    /// written it since the page was drawn. The switch is judged on that reading, whatever the caller saw
    /// before: a press that waited for the store while `kfk config web_settings off` was being made is refused
    /// (`Refused::Off`), and changes nothing.
    ///
    /// The event is written before the file, so that a file that cannot be written takes the event back with
    /// it, and an event that cannot be written leaves the file as it was. (A transaction that cannot be
    /// committed after the file was written leaves the change in force and unrecorded; the caller gets the
    /// error.)
    ///
    /// What is in force already is not written and not recorded. A page is drawn with each number in its field,
    /// and a default written into the file would hold the setting against the default of a later kfk
    /// (`kfk config <key> <number>` does that, for whoever wants it). Text is compared, not numbers: a file
    /// that says 90.5 is not at 90.
    pub fn tune(&self, c: &Change) -> Result<Result<Tuned, Refused>> {
        self.tx(|| {
            let (key, default) = (c.t.key, default_of(c.t));
            let mut vals = settings::read(&self.kh)?;
            if vals.get("web_settings").is_none_or(|v| v != "on") {
                return Ok(Err(Refused::Off));
            }
            let named = vals.get(key).cloned();
            let was = named.clone().unwrap_or_else(|| default.to_string());
            let (did, said) = match &c.number {
                Some(to) if *to == was => return Ok(Ok(Tuned::Same { now: was })),
                None if named.is_none() => return Ok(Ok(Tuned::Same { now: was })),
                Some(to) => {
                    vals.insert(key.to_string(), to.clone());
                    (Tuned::Set { now: to.clone(), was: was.clone() }, format!("{key} {to}, set in the web view (it was {was})"))
                }
                None => {
                    vals.remove(key);
                    (Tuned::Unset { now: default.to_string(), was: was.clone() }, format!("{key} at its default again ({default}), in the web view (the file said {was})"))
                }
            };
            self.record(None, "config", &said)?;
            settings::write(&self.kh, &vals)?;
            self.set.replace(Read { stamp: settings::stamp(&self.kh), vals });
            Ok(Ok(did))
        })
    }
}
