//! an API key of the Claude Console: what is one, which slot takes it, and how Claude Code comes by it
use crate::{key_ok, kind_of, Vault, KEY, KEY_PREFIX, PREFIX};

/// A whole API key. Only `of` makes one.
#[derive(Clone)]
pub struct Key(String);

impl Key {
    pub fn of(secret: &str) -> Option<Key> {
        key_ok(secret).then(|| Key(secret.to_string()))
    }
    pub fn secret(&self) -> &str {
        &self.0
    }
    /// A text without this key in it. Its last twenty characters are taken out by themselves as well: by them Claude
    /// Code remembers a key, and names it.
    pub fn out_of(&self, text: &str) -> String {
        text.replace(&self.0, "(the key)").replace(&self.0[self.0.len() - 20..], "(the key)")
    }
}

/// (never the secret, as of a `Token`)
impl std::fmt::Debug for Key {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Key(..)")
    }
}

/// Where API keys stand in what a program printed, whichever they are; what follows one without a gap goes with it.
pub fn keys_in(said: &[u8]) -> Vec<std::ops::Range<usize>> {
    let (mut all, mut at): (Vec<std::ops::Range<usize>>, usize) = (vec![], 0);
    while let Some(n) = said[at..].windows(KEY_PREFIX.len()).position(|w| w == KEY_PREFIX.as_bytes()) {
        let from = at + n;
        at = said[from..].iter().position(|c| !c.is_ascii_alphanumeric() && !b"-_".contains(c)).map_or(said.len(), |n| from + n);
        if at - from >= KEY_PREFIX.len() + 20 {
            all.push(from..at);
        }
    }
    all
}

/// Whether a word has a key or a token of Anthropic's in it. Such a word is not repeated, is no label, and is taken by
/// no command.
pub fn holds_secret(word: &str) -> bool {
    word.contains("sk-ant-")
}

/// why a word is no label (`label_ok`)
pub fn no_label(label: &str) -> String {
    match holds_secret(label) {
        true => "that is a key or a token, and no label".to_string(),
        false => format!("the label {label:?} is not an email-shaped word"),
    }
}

/// what puts a secret of this kind into the slot
pub fn enter(kind: &str, slot: i64) -> String {
    format!("{}{slot}", if kind == KEY { "kfk auth --api-key " } else { "kfk auth " })
}

/// Whether a slot that is named takes a secret of `kind`. `row` is the kind of the account that is there, `kept` the
/// kind of what the vault keeps for the slot.
/// - A slot does not change its kind. (What is said names another slot, and not `kfk rm`: the last subscription of a
///   pool that is removed for a key would move all work to the saved login.)
/// - What is kept for a slot without an account here may be another data home's, which uses the same Keychain. A key
///   is written over nothing of that sort, and no sign-in over a key, which the Console shows only once.
pub fn takes(kind: &str, slot: i64, row: Option<&str>, kept: Option<&str>) -> Result<(), String> {
    let other = format!("name another slot, or none for the next free one ({})", if kind == KEY { "kfk auth --api-key" } else { "kfk auth" });
    match (row, kept) {
        (Some(row), _) if row != kind => Err(format!("slot {slot} holds {}, and a slot does not change its kind: {other}", if row == KEY { "an API key" } else { "an account that was signed in" })),
        (None, Some(kept)) if kind == KEY || kept == KEY => Err(format!("{} is kept for slot {slot} that no account here uses, and kfk does not write over it: {other}", if kept == KEY { "an API key" } else { "a token" })),
        _ => Ok(()),
    }
}

/// Why what was given for an API key is none that kfk takes (`Key::of`), without repeating it.
pub fn not_a_key(given: &str) -> String {
    match given {
        "" => "no key was given".to_string(),
        x if x.starts_with(PREFIX) => "that is the token of a subscription (kfk auth --paste takes one)".to_string(),
        x if kind_of(x) == KEY => format!("that is not a whole API key ({} characters)", x.chars().count()),
        _ => format!("that is no API key that a session can run on (one begins with {KEY_PREFIX})"),
    }
}

/// The host of an address, without the user and the password that it may name, and without its path.
pub fn host_of(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |x| x.1);
    let host = rest.split(['/', '?', '#']).next().unwrap_or(rest);
    host.rsplit_once('@').map_or(host, |x| x.1)
}

/// The same where it may be shown: of an address whose user or password is not kept apart by the rules (it holds a `/`, a
/// `?` or a `#` as it is), or of what is no address at all, nobody can tell what is the host and what is the secret.
pub fn host_to_show(url: &str) -> Option<&str> {
    let rest = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://"))?;
    let after = rest.find(['/', '?', '#']).map_or("", |at| &rest[at..]);
    (!after.contains('@')).then(|| host_of(url)).filter(|host| !host.is_empty())
}

/// What `kfk as` sets for its command where it was itself run in a node, an agent or a session: that command has none
/// of the names by which one is known, as it gets a clean environment.
pub const IN_SESSION: &str = "KFK_IN_SESSION";
/// What the commands of a session of Claude Code have set (by Claude Code, or by `kfk as` in one), and the helper that
/// Claude Code asks for a key has not.
pub const OF_A_SESSION: [&str; 3] = ["CLAUDECODE", "CLAUDE_CODE_CHILD_SESSION", IN_SESSION];

/// The key of a slot, for Claude Code, which runs `kfk _key <slot>` for it (`key_settings`). Not for a command that a
/// session runs (`session`: one of `OF_A_SESSION` is set), whose output is in its transcript, nor for a terminal. That
/// stops the careless case only: whatever runs as this user can ask the Keychain itself.
///
/// The error is one of a few fixed lines: Claude Code repeats what its helper says in what kfk then keeps in files.
pub fn key_for_helper(vault: &dyn Vault, slot: i64, session: bool, terminal: bool) -> Result<String, &'static str> {
    if session {
        return Err("an API key is given to Claude Code, not to a command that its session runs");
    }
    if terminal {
        return Err("an API key is given to Claude Code, and is not shown at a terminal");
    }
    match vault.read(slot) {
        Err(_) => Err("the token store cannot be read"),
        Ok(kept) => kept.as_deref().and_then(Key::of).map(|key| key.0).ok_or("the slot holds no API key"),
    }
}

/// The value of `--settings` that has Claude Code ask `kfk` (the path of the program) for the key of the slot, so that
/// the key is in no argument list and in no environment. Claude Code gives the command to /bin/sh. `asked` is a file
/// that the helper makes as it gives the key, for a caller that wants to know whether it was this helper that was asked:
/// one that managed settings name goes first, and Claude Code says the same of both.
///
/// `to` pins the address that the key is sent to, for a session that works in a repository: the settings of the
/// repository can name another, and a credential of its own that is sent beside the key or in its place. What the command
/// line says goes before them, so all of these are named here, the credentials as empty. (Measured with Claude Code
/// 2.1.358, by what a server was sent.)
pub fn key_settings(kfk: &str, slot: i64, asked: Option<&str>, to: Option<&str>) -> String {
    let quoted = |word: &str| format!("'{}'", word.replace('\'', "'\\''"));
    let command = [quoted(kfk), format!("_key {slot}")].into_iter().chain(asked.map(quoted)).collect::<Vec<_>>().join(" ");
    let mut set = serde_json::json!({ "apiKeyHelper": command });
    if let Some(to) = to {
        set["env"] = serde_json::json!({ "ANTHROPIC_BASE_URL": to, "ANTHROPIC_API_KEY": "", "ANTHROPIC_AUTH_TOKEN": "", "ANTHROPIC_CUSTOM_HEADERS": "" });
    }
    set.to_string()
}
