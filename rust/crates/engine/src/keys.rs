//! API keys a tenant calls the engine with: how one is made, what is stored in its place, and the
//! capability it carries. No I/O: the store in `key_store.rs` keeps these values.

use std::fmt;

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Every key starts with this, so a leaked one is recognisable in a log or a paste.
pub const PREFIX: &str = "bek_";

/// Random bytes behind a key. 256 bits, the same strength as the hash that protects it.
const KEY_BYTES: usize = 32;

/// `base64url` of [`KEY_BYTES`] without padding; a fixed length, so a malformed key is refused
/// before it costs a database lookup.
pub const SECRET_LEN: usize = 43;

/// How many characters of the secret part are kept for display in the admin API.
pub const DISPLAY_PREFIX_LEN: usize = 8;

/// What a key may do, as stored in `api_keys.capability`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Capability {
    Ask,
    Learn,
    Practice,
}

impl Capability {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ask => "ask",
            Self::Learn => "learn",
            Self::Practice => "practice",
        }
    }

    /// The opposite of [`as_str`](Self::as_str); `None` for anything else.
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "ask" => Some(Self::Ask),
            "learn" => Some(Self::Learn),
            "practice" => Some(Self::Practice),
            _ => None,
        }
    }
}

/// What a presented key allows: one grade's books, through one assistant. Environment keys and
/// stored keys both resolve to this.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Grant {
    pub grade: u8,
    pub capability: Capability,
}

/// The kind of call a route serves, so a key is held to the assistant it was issued for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Use {
    /// `/api/v1/chat/completions`: the ask and learn assistants.
    Chat,
    /// `/api/v1/practice/*`: the practice assistant.
    Practice,
}

impl Capability {
    /// Whether this key may make calls of `kind`. The subject and chapter lists are open to any
    /// key: every assistant needs them to show its books.
    pub const fn allows(self, kind: Use) -> bool {
        match kind {
            Use::Chat => matches!(self, Self::Ask | Self::Learn),
            Use::Practice => matches!(self, Self::Practice),
        }
    }
}

impl fmt::Display for Capability {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A fresh key, and the two values that take its place in the database.
pub struct NewKey {
    /// Shown once, in the response that creates it.
    pub plaintext: String,
    /// SHA-256 of `plaintext`.
    pub hash: Vec<u8>,
    /// The first [`DISPLAY_PREFIX_LEN`] characters after [`PREFIX`].
    pub display_prefix: String,
}

/// Makes a key from 32 bytes of the operating system's randomness.
pub fn generate() -> NewKey {
    let mut bytes = [0u8; KEY_BYTES];
    rand::rng().fill_bytes(&mut bytes);
    let secret = URL_SAFE_NO_PAD.encode(bytes);
    let plaintext = format!("{PREFIX}{secret}");
    // The prefix is a slice of the key we just made, which is base64url of ASCII, never UTF-8
    // that a later `take` could split mid-character.
    let display_prefix = secret.chars().take(DISPLAY_PREFIX_LEN).collect();
    NewKey {
        hash: hash_key(&plaintext),
        display_prefix,
        plaintext,
    }
}

/// SHA-256 of a key. Only this value is stored, and it is the lookup key.
pub fn hash_key(plaintext: &str) -> Vec<u8> {
    Sha256::digest(plaintext.as_bytes()).to_vec()
}

/// Whether `plaintext` has the shape [`generate`] produces: right prefix, right length, base64url.
pub fn is_well_formed(plaintext: &str) -> bool {
    let Some(secret) = plaintext.strip_prefix(PREFIX) else {
        return false;
    };
    secret.len() == SECRET_LEN
        && secret
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// Compares two secrets without letting the comparison time say where they differ. Both sides are
/// hashed first, so a difference in length is not observable either.
pub fn secrets_equal(provided: &str, expected: &str) -> bool {
    let provided = Sha256::digest(provided.as_bytes());
    let expected = Sha256::digest(expected.as_bytes());
    provided
        .iter()
        .zip(expected.iter())
        .fold(0u8, |acc, (a, b)| acc | (a ^ b))
        == 0
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "tests")]

    use super::*;

    #[test]
    fn a_generated_key_has_the_documented_shape() {
        let key = generate();
        assert!(key.plaintext.starts_with(PREFIX));
        assert_eq!(
            key.plaintext.len(),
            PREFIX.len() + SECRET_LEN,
            "32 bytes base64url without padding is 43 characters"
        );
        assert!(is_well_formed(&key.plaintext));
        assert_eq!(key.hash.len(), 32);
        assert_eq!(key.hash, hash_key(&key.plaintext));
        assert_eq!(
            key.display_prefix,
            key.plaintext
                .strip_prefix(PREFIX)
                .unwrap()
                .chars()
                .take(DISPLAY_PREFIX_LEN)
                .collect::<String>()
        );
    }

    #[test]
    fn two_keys_are_never_the_same() {
        assert_ne!(generate().plaintext, generate().plaintext);
    }

    #[test]
    fn only_the_generated_shape_is_well_formed() {
        assert!(!is_well_formed(""));
        assert!(!is_well_formed("bek_"));
        assert!(!is_well_formed("7.ask-abc"));
        assert!(!is_well_formed(&format!(
            "bek_{}",
            "a".repeat(SECRET_LEN - 1)
        )));
        assert!(!is_well_formed(&format!(
            "bek_{}",
            "a".repeat(SECRET_LEN + 1)
        )));
        assert!(!is_well_formed(&format!(
            "bek_{}",
            "a".repeat(SECRET_LEN - 1) + "+"
        )));
        assert!(is_well_formed(&format!("bek_{}", "a".repeat(SECRET_LEN))));
    }

    #[test]
    fn a_key_may_use_only_its_own_assistant() {
        assert!(Capability::Ask.allows(Use::Chat));
        assert!(Capability::Learn.allows(Use::Chat));
        assert!(!Capability::Practice.allows(Use::Chat));
        assert!(Capability::Practice.allows(Use::Practice));
        assert!(!Capability::Ask.allows(Use::Practice));
        assert!(!Capability::Learn.allows(Use::Practice));
    }

    #[test]
    fn capabilities_round_trip_and_nothing_else_parses() {
        for capability in [Capability::Ask, Capability::Learn, Capability::Practice] {
            assert_eq!(Capability::parse(capability.as_str()), Some(capability));
        }
        assert_eq!(Capability::parse("ASK"), None);
        assert_eq!(Capability::parse("admin"), None);
    }

    #[test]
    fn the_secret_comparison_is_exact() {
        assert!(secrets_equal("abc", "abc"));
        assert!(!secrets_equal("abc", "abd"));
        assert!(!secrets_equal("abc", "abcd"));
        assert!(!secrets_equal("", "a"));
    }
}
