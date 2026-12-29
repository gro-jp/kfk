//! account tokens: reading one back out of a terminal transcript, and where they are kept
use anyhow::{bail, Result};
use regex::Regex;
use std::collections::BTreeMap;
use std::io::Write;
use std::process::{Command, Stdio};
mod key;
mod secret;
pub use key::*;
pub use secret::*;

pub const PREFIX: &str = "sk-ant-oat01-";
pub const LEN: usize = 108;

/// Read a setup-token out of a `script` transcript. Escape sequences become line breaks (the CLI places the next
/// sentence with cursor moves), and continuation lines are joined only while the token is short of a whole one.
pub fn from_log(raw: &str) -> Option<String> {
    let mut txt = raw.to_string();
    for re in [r"\x1b\][^\x07\x1b]*(\x07|\x1b\\)", r"\x1b\[[0-9;?<>=]*[ -/]*[@-~]", r"\x1b[()][A-Za-z0-9]|\x1b[78]|\x0f", "[\u{2500}-\u{257f}\u{2580}-\u{259f}\u{25a0}-\u{25ff}\u{2190}-\u{21ff}]"] {
        txt = Regex::new(re).unwrap().replace_all(&txt, "\n").into_owned();
    }
    let txt = txt.replace('\r', "\n");
    let hit = Regex::new(&format!("{}[A-Za-z0-9_-]+", regex::escape(PREFIX))).unwrap();
    let cont = Regex::new(r"^\n+[ \t]*([A-Za-z0-9_-]+)[ \t]*").unwrap();
    let mut cands = vec![];
    for m in hit.find_iter(&txt) {
        let (mut tok, mut pos) = (m.as_str().to_string(), m.end());
        while tok.len() < LEN {
            let Some(c) = cont.captures(&txt[pos..]) else { break };
            let end = pos + c.get(0).unwrap().end();
            if !(end == txt.len() || txt[end..].starts_with('\n')) {
                break;
            }
            tok.push_str(&c[1]);
            pos = end;
        }
        cands.push(tok);
    }
    cands.reverse(); // the CLI redraws its screen: newest first, a candidate of exactly the expected length wins
    cands.iter().find(|c| c.len() == LEN).or(cands.first()).cloned()
}

/// whether a secret is whole: its prefix, and as many of the characters it is made of as there have to be
fn whole(secret: &str, prefix: &str) -> bool {
    secret.starts_with(prefix) && secret.len() >= 90 && secret.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

pub fn shape_ok(tok: &str) -> bool {
    whole(tok, PREFIX)
}

pub fn label_ok(label: &str) -> bool {
    !label.is_empty() && !holds_secret(label) && label.chars().all(|c| c.is_ascii_alphanumeric() || "._%+@-".contains(c))
}

/// The label that is offered when an account is asked for and the slots to be written already hold accounts:
/// theirs, when they all carry one and the same. A slot without an account, or with a label that could not be
/// stored again, says nothing; with two different labels there is nothing to go by. (A slice, not anything that
/// can be gone through: one function whoever calls, so that the coverage gate counts its lines together.)
pub fn label_held<'a>(held: &[&'a str]) -> Option<&'a str> {
    let mut one = None;
    for label in held.iter().copied().filter(|l| label_ok(l)) {
        if one.is_some_and(|o| o != label) {
            return None;
        }
        one = Some(label);
    }
    one
}

/// What was answered when the label was asked for: an empty answer takes the label on offer.
pub fn label_answer(answer: &str, held: Option<&str>) -> String {
    if answer.is_empty() { held.unwrap_or_default() } else { answer }.to_string()
}

pub trait Vault {
    /// The token of a slot; `None` also where it cannot be read (`read` tells the two apart).
    fn get(&self, slot: i64) -> Option<String> {
        self.read(slot).ok().flatten()
    }
    /// The token of a slot: `None` when none is kept for it, and an error when that cannot be told (a Keychain that
    /// is locked is not one without a token).
    fn read(&self, slot: i64) -> Result<Option<String>>;
    fn put(&self, slot: i64, tok: &str, label: &str) -> Result<()>;
    /// Another label on what holds the token of a slot, where that carries one; the token itself is not written.
    /// `false`: no token is kept for the slot, so there is nothing to carry a label.
    fn relabel(&self, slot: i64, label: &str) -> Result<bool>;
    /// Take away what is kept for a slot; where nothing is, that is done already. The error: it is still kept, or whether
    /// it is cannot be known.
    fn del(&self, slot: i64) -> Result<()>;
}

/// Why the token store cannot be read, by the first of these slots that says something of it: a slot for which no token
/// is kept says nothing (a Keychain that is locked answers for an entry that is not there as ever), nor does one that
/// holds an API key. `None` where a token was read, and where none of them has one. No slot is asked after the first
/// that says something: on a Mac each question may put up a dialog.
pub fn unread(vault: &dyn Vault, slots: &[i64]) -> Option<anyhow::Error> {
    slots.iter().find_map(|slot| token_of(vault, *slot).transpose()).and_then(Result::err)
}

/// tests only (KFK_TOKEN_FILE): a JSON file in place of the Keychain. The labels are in a file of their own beside
/// it (`<file>.labels`), so that a test sees what a command gave the vault, and the file of the tokens is only
/// written when a token is.
pub struct FileVault(pub String);

impl FileVault {
    fn load(&self) -> BTreeMap<String, String> {
        std::fs::read_to_string(&self.0).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }
    /// `label`: the one to keep for the slot; `None` takes it away
    fn labelled(&self, slot: i64, label: Option<&str>) -> Result<()> {
        let path = format!("{}.labels", self.0);
        let mut m: BTreeMap<String, String> = std::fs::read_to_string(&path).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        match label {
            Some(label) => drop(m.insert(slot.to_string(), label.to_string())),
            None => drop(m.remove(&slot.to_string())),
        }
        std::fs::write(&path, serde_json::to_string(&m)?).map_err(|e| anyhow::anyhow!("{path} cannot be written: {e}"))
    }
}

impl Vault for FileVault {
    /// No file is no token; a file that cannot be read, or is not a map of tokens, says nothing.
    fn read(&self, slot: i64) -> Result<Option<String>> {
        if slot < 0 {
            return Ok(None);
        }
        let text = match std::fs::read_to_string(&self.0) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            got => got.map_err(|e| anyhow::anyhow!("{} cannot be read: {e}", self.0))?,
        };
        let m: BTreeMap<String, String> = serde_json::from_str(&text).map_err(|e| anyhow::anyhow!("{} cannot be read: {e}", self.0))?;
        Ok(m.get(&slot.to_string()).cloned())
    }
    fn put(&self, slot: i64, tok: &str, label: &str) -> Result<()> {
        let mut m = self.load();
        m.insert(slot.to_string(), tok.to_string());
        std::fs::write(&self.0, serde_json::to_string(&m)?)?;
        self.labelled(slot, Some(label))
    }
    fn relabel(&self, slot: i64, label: &str) -> Result<bool> {
        if self.get(slot).is_none() {
            return Ok(false);
        }
        self.labelled(slot, Some(label)).map(|_| true)
    }
    fn del(&self, slot: i64) -> Result<()> {
        if self.read(slot)?.is_none() {
            return Ok(());
        }
        let mut m = self.load();
        m.remove(&slot.to_string());
        std::fs::write(&self.0, serde_json::to_string(&m)?).map_err(|e| anyhow::anyhow!("{} cannot be written: {e}", self.0))?;
        self.labelled(slot, None)
    }
}

/// the macOS Keychain: the service named here ("kfk"), account "slotN"; written through `security -i` on stdin,
/// never in an argv
pub struct Keychain(pub &'static str);

impl Keychain {
    /// the label on the entry of a slot (its comment, as Keychain Access shows it); `None` when there is no entry,
    /// or none that says it in plain letters
    pub fn label(&self, slot: i64) -> Option<String> {
        let o = Command::new("security").args(["find-generic-password", "-s", self.0, "-a", &format!("slot{slot}")]).output().ok()?;
        let said = String::from_utf8_lossy(&o.stdout).into_owned();
        let label = said.lines().find_map(|l| l.trim().strip_prefix("\"icmt\"<blob>=\""))?;
        label.strip_suffix('"').map(str::to_string)
    }
}

impl Vault for Keychain {
    /// As `relabel` tells them apart: no entry (the exit status 44 of `security`) is no token, an entry that holds
    /// none is none, and any other answer is an error.
    fn read(&self, slot: i64) -> Result<Option<String>> {
        if slot < 0 {
            return Ok(None);
        }
        let o = Command::new("security").args(["find-generic-password", "-s", self.0, "-a", &format!("slot{slot}"), "-w"]).output()?;
        if o.status.code() == Some(44) {
            return Ok(None);
        }
        if !o.status.success() {
            bail!("the Keychain could not be asked for the token of slot {slot} (Keychain locked? security unlock-keychain)");
        }
        let t = String::from_utf8_lossy(&o.stdout).trim().to_string();
        Ok((!t.is_empty()).then_some(t))
    }
    fn put(&self, slot: i64, tok: &str, label: &str) -> Result<()> {
        let mut p = Command::new("security").arg("-i").stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn()?;
        writeln!(p.stdin.take().unwrap(), "add-generic-password -U -s {} -a slot{slot} -j \"{label}\" -w \"{tok}\"", self.0)?;
        p.wait()?;
        if self.get(slot).as_deref() != Some(tok) {
            bail!("slot {slot} did not read back what was written (Keychain locked?)");
        }
        Ok(())
    }
    /// Only the comment of the entry is written: `add-generic-password -U` without a password changes what it is
    /// given and leaves the token alone. The token is never put back from what was read, which would undo a
    /// sign-in of this slot made at the same moment; it is read, before and after, only to see that it is the same.
    ///
    /// The look comes first because the same call makes an entry, an empty one, where there is none. It asks for
    /// the entry and not for its token, and tells "there is none" (the exit status 44 of `security`) from "it
    /// cannot be asked": a Keychain that is locked is not one without a token. (An entry that `kfk rm` takes
    /// away between the look and the write is made again by the write, empty; `get` reads an empty entry as
    /// none, and the next sign-in of the slot writes over it.)
    fn relabel(&self, slot: i64, label: &str) -> Result<bool> {
        let acct = format!("slot{slot}");
        let there = Command::new("security").args(["find-generic-password", "-s", self.0, "-a", &acct]).output()?.status;
        if there.code() == Some(44) {
            return Ok(false);
        }
        if !there.success() {
            bail!("the Keychain could not be asked for the entry of slot {slot} (Keychain locked? security unlock-keychain)");
        }
        let before = self.get(slot);
        let _ = Command::new("security").args(["add-generic-password", "-U", "-s", self.0, "-a", &acct, "-j", label]).stdin(Stdio::null()).output();
        if self.label(slot).as_deref() != Some(label) {
            bail!("the Keychain entry of slot {slot} did not take the label (Keychain locked? security unlock-keychain)");
        }
        if self.get(slot) != before {
            bail!("the token of slot {slot} is not the one that was there before its label was written: kfk auth {slot} or kfk rm {slot} ran at the same moment. Look at kfk accounts, and give the label again if it is still wanted");
        }
        Ok(true)
    }
    fn del(&self, slot: i64) -> Result<()> {
        let said = Command::new("security").args(["delete-generic-password", "-s", self.0, "-a", &format!("slot{slot}")]).output()?.status;
        if !said.success() && said.code() != Some(44) {
            bail!("the Keychain did not delete the entry of slot {slot} (Keychain locked? security unlock-keychain)");
        }
        Ok(())
    }
}

pub fn vault() -> Box<dyn Vault> {
    match std::env::var("KFK_TOKEN_FILE") {
        Ok(f) if !f.is_empty() => Box::new(FileVault(f)),
        _ => Box::new(Keychain("kfk")),
    }
}
