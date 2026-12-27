//! what kind of secret an entry of the vault is, and the one kind that is handed to a session as its token
use crate::Vault;
use anyhow::Result;

/// how an API key of the Claude Console begins
pub const KEY_PREFIX: &str = "sk-ant-api03-";
/// The kinds of account, in the words of the store (`accounts.kind`): one that a subscription's token is kept for, and
/// one that an API key is kept for.
pub const SUB: &str = "sub";
pub const KEY: &str = "key";

/// `KEY` for a secret that begins as an API key does, whole or cut short; `SUB` for any other.
pub fn kind_of(secret: &str) -> &'static str {
    if secret.starts_with(KEY_PREFIX) { KEY } else { SUB }
}

/// a whole API key: what `shape_ok` is for a token
pub fn key_ok(key: &str) -> bool {
    crate::whole(key, KEY_PREFIX)
}

/// A secret that may be handed to a session as its token: any but an API key, for which Claude Code has another place,
/// and which is paid by use. Only `of` makes one.
#[derive(Clone)]
pub struct Token(String);

impl Token {
    pub fn of(secret: &str) -> Option<Token> {
        (kind_of(secret) == SUB).then(|| Token(secret.to_string()))
    }
    pub fn secret(&self) -> &str {
        &self.0
    }
}

/// (never the secret: a token can be part of what is printed when something goes wrong)
impl std::fmt::Debug for Token {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Token(..)")
    }
}

/// The token of a slot as `Vault::read` tells it, but that an entry which holds an API key is none. (`None` for the
/// saved login too, as there: whoever starts something looks at the slot first.)
pub fn token_of(vault: &dyn Vault, slot: i64) -> Result<Option<Token>> {
    Ok(vault.read(slot)?.as_deref().and_then(Token::of))
}

/// whether a token can be read for the slot
pub fn holds_token(vault: &dyn Vault, slot: i64) -> bool {
    matches!(token_of(vault, slot), Ok(Some(_)))
}
