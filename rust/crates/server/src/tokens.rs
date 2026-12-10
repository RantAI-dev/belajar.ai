//! One-time secrets: the session token (32 random bytes, base64url), the admin-issued setup code
//! (8 characters, shown `XXXX-XXXX`) and the first-run bootstrap token (16 random bytes, Crockford
//! base32). Only the SHA-256 is ever stored, so a leaked table cannot be replayed into a cookie or
//! typed into a form. Every one of them reaches the browser or the operator exactly once.

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use rand::Rng;
use rand::RngCore;
use sha2::{Digest, Sha256};

/// The alphabet a setup code uses: no 0/O and no 1/I/L, which people mistype. `random_range`
/// rejects rather than folds, so 31 characters still pick each one with the same chance.
const CODE_ALPHABET: &[u8] = b"23456789ABCDEFGHJKMNPQRSTUVWXYZ";

/// Crockford base32: digits and letters without I, L, O and U.
const CROCKFORD: &[u8] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

#[must_use]
pub fn new_token() -> String {
    let mut bytes = [0u8; 32];
    rand::rng().fill_bytes(&mut bytes);
    URL_SAFE_NO_PAD.encode(bytes)
}

/// The SHA-256 of a one-time secret: a session token, a setup code or the bootstrap token, in its
/// normalized form. These checks never see anything else.
#[must_use]
pub fn hash_token(token: &str) -> Vec<u8> {
    Sha256::digest(token.as_bytes()).to_vec()
}

/// An 8-character code, shown as `XXXX-XXXX`. Input is normalized before hashing, so a person may
/// type it in either case and with or without the dash.
#[must_use]
pub fn new_code() -> String {
    let mut rng = rand::rng();
    let mut code = String::with_capacity(9);
    for position in 0..8 {
        if position == 4 {
            code.push('-');
        }
        let index = rng.random_range(0..CODE_ALPHABET.len());
        if let Some(letter) = CODE_ALPHABET.get(index) {
            code.push(char::from(*letter));
        }
    }
    code
}

/// The form a code or token is hashed in: uppercase, no dashes, no spaces.
#[must_use]
pub fn normalize_code(input: &str) -> String {
    input
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_uppercase())
        .collect()
}

/// The first-run token: 16 random bytes as 26 Crockford base32 characters, grouped four at a time
/// (`XXXX-XXXX-XXXX-XXXX-XXXX-XXXX-XX`). Long enough that guessing is hopeless, short enough that
/// an operator can retype it from one log line.
#[must_use]
pub fn new_bootstrap_token() -> String {
    let mut bytes = [0u8; 16];
    rand::rng().fill_bytes(&mut bytes);
    group(&base32(&bytes))
}

fn base32(bytes: &[u8]) -> String {
    let mut out = String::new();
    let mut buffer: u32 = 0;
    let mut bits: u32 = 0;
    for byte in bytes {
        buffer = (buffer << 8) | u32::from(*byte);
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            let index = (buffer >> bits) & 0x1f;
            if let Some(letter) = CROCKFORD.get(index as usize) {
                out.push(char::from(*letter));
            }
        }
    }
    if bits > 0 {
        let index = (buffer << (5 - bits)) & 0x1f;
        if let Some(letter) = CROCKFORD.get(index as usize) {
            out.push(char::from(*letter));
        }
    }
    out
}

/// `ABCDEFGHIJ` → `ABCD-EFGH-IJ`.
fn group(plain: &str) -> String {
    let mut out = String::with_capacity(plain.len() + plain.len() / 4);
    for (position, character) in plain.chars().enumerate() {
        if position > 0 && position % 4 == 0 {
            out.push('-');
        }
        out.push(character);
    }
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "tests")]
mod tests {
    use super::*;

    #[test]
    fn a_token_is_43_url_safe_characters_and_hashes_stably() {
        let token = new_token();
        assert_eq!(token.len(), 43, "32 bytes, base64url, no padding");
        assert!(
            token
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        );
        assert_ne!(token, new_token(), "tokens do not repeat");
        assert_eq!(hash_token(&token), hash_token(&token));
        assert_ne!(hash_token(&token), hash_token("another"));
    }

    #[test]
    fn a_code_is_eight_unambiguous_characters_shown_in_two_groups() {
        for _ in 0..64 {
            let code = new_code();
            assert_eq!(code.len(), 9);
            assert_eq!(code.chars().filter(|c| *c == '-').count(), 1);
            let plain = normalize_code(&code);
            assert_eq!(plain.len(), 8);
            assert!(
                plain.bytes().all(|b| CODE_ALPHABET.contains(&b)),
                "{code} uses a mistakable character"
            );
            assert!(!plain.contains(['0', '1', 'O', 'I', 'L']));
        }
        assert_ne!(new_code(), new_code());
    }

    #[test]
    fn normalization_accepts_lowercase_and_missing_dashes() {
        assert_eq!(normalize_code("abcd-ef23"), "ABCDEF23");
        assert_eq!(normalize_code(" abcd ef23 "), "ABCDEF23");
        assert_eq!(normalize_code("ABCD-EF23"), "ABCDEF23");
    }

    #[test]
    fn the_bootstrap_token_is_sixteen_bytes_of_base32_in_groups_of_four() {
        let token = new_bootstrap_token();
        let plain = normalize_code(&token);
        assert_eq!(plain.len(), 26, "128 bits, five bits per character");
        assert_eq!(token.len(), 32, "six dashes in a 26-character token");
        assert!(
            plain.bytes().all(|b| CROCKFORD.contains(&b)),
            "{token} is not Crockford base32"
        );
        assert_ne!(token, new_bootstrap_token());
        assert_eq!(base32(&[0x00, 0x00]), "0000");
        assert_eq!(base32(&[0xff, 0xff]), "ZZZG");
    }
}
