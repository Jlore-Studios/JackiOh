//! Codes, hashes and ids (SPEC §9.4, §9.5, R79); `Hashes` and `system_ids` are SURFACE §11.3's.
//!
//! The alphabet and `ROOM_CODE_LENGTH` come from `crate::config`; nothing here restates them.

use hmac::{Hmac, KeyInit, Mac};
use jackioh_engine::wire::codes::normalize_code_text;
use sha2::Sha256;

use crate::config::CODE_ALPHABET;

const _: () = assert!(
    CODE_ALPHABET.len() == 32,
    "CODE_ALPHABET must hold exactly 32 symbols (§9.4)"
);

/// Uniform because 256 is a multiple of 32: a byte masked to 5 bits has no modulo bias.
pub fn code_from_bytes(bytes: &[u8]) -> String {
    let alphabet = CODE_ALPHABET.as_bytes();
    bytes
        .iter()
        .map(|byte| alphabet[(byte & 31) as usize] as char)
        .collect()
}

/// `length` bytes from the operating system's random source.
pub(crate) fn random_bytes(length: usize) -> Vec<u8> {
    let mut bytes = vec![0_u8; length];
    getrandom::fill(&mut bytes).expect("the operating system's random source failed");
    bytes
}

pub fn random_code(length: usize) -> String {
    code_from_bytes(&random_bytes(length))
}

/// What the client typed, reduced to a code's own form: SPEC §11 R191's reading, shared with the client's code
/// field through the wire module. A string holding characters outside the alphabet is still returned.
pub fn normalize_code(input: &str) -> String {
    normalize_code_text(input)
}

pub fn is_well_formed_code(normalized: &str, length: usize) -> bool {
    if normalized.encode_utf16().count() != length {
        return false;
    }
    normalized.chars().all(|ch| CODE_ALPHABET.contains(ch))
}

/// The keyed digest of a client address.
#[derive(Clone, PartialEq, Eq)]
pub struct Hashes {
    ip_pepper: String,
}

/// Never prints the pepper.
impl std::fmt::Debug for Hashes {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Hashes { .. }")
    }
}

/// HMAC-SHA256 of `value` under `key`, as lower-case hex.
pub(crate) fn digest(key: &str, value: &str) -> String {
    let mut mac =
        <Hmac<Sha256> as KeyInit>::new_from_slice(key.as_bytes()).expect("HMAC takes a key of any length");
    mac.update(value.as_bytes());
    hex(&mac.finalize().into_bytes())
}

/// `bytes` in lowercase hex, two digits a byte.
pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Whether `a` and `b` hold the same bytes, in time that depends on their lengths and not on where they first differ.
/// The one way the server compares a caller's value with a secret or a stored token in code (README.md, Conventions);
/// `==` stops at the first wrong byte.
pub(crate) fn constant_time_eq(a: &str, b: &str) -> bool {
    use subtle::ConstantTimeEq;
    a.as_bytes().ct_eq(b.as_bytes()).into()
}

impl Hashes {
    /// §9.4, §9.8: a client address's hash, trimmed and lower-cased first.
    pub fn ip(&self, raw: &str) -> String {
        digest(&self.ip_pepper, &raw.trim().to_lowercase())
    }
}

/// §9.4, §9.8: `CODE_PEPPER`'s domain for addresses, `<pepper>:ip`, apart from the shop's `<pepper>:body`
/// (`economy::idempotency`), so a hash is reversible only with the pepper. Changing it would cut the cluster
/// watch and the address limit off from every row already stored.
pub fn hashes_for_pepper(pepper: &str) -> Hashes {
    Hashes {
        ip_pepper: format!("{pepper}:ip"),
    }
}

/// Every id and every seed comes from here.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SystemIds;

impl SystemIds {
    /// A random (v4) UUID in lowercase.
    pub fn uuid(&self) -> String {
        uuid::Uuid::new_v4().to_string()
    }

    /// A match seed: 16 random bytes as hex. The engine is seeded only from this (SPEC §9.3).
    pub fn seed(&self) -> String {
        hex(&random_bytes(16))
    }
}

#[expect(non_upper_case_globals, reason = "SURFACE §4.2 names it in lowercase")]
pub const system_ids: SystemIds = SystemIds;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constant_time_eq_holds_equal_text_equal() {
        let hash = digest("key", "value");
        assert!(constant_time_eq(&hash, &hash.clone()));
        assert!(constant_time_eq("", ""));
    }

    #[test]
    fn constant_time_eq_tells_a_difference_anywhere_and_another_length() {
        let hash = digest("key", "value");
        // `x` is no hex digit, so each variant differs from the hash at the character it replaces.
        let first = format!("x{}", &hash[1..]);
        let last = format!("{}x", &hash[..hash.len() - 1]);
        assert!(!constant_time_eq(&hash, &first));
        assert!(!constant_time_eq(&hash, &last));
        assert!(!constant_time_eq(&hash, &hash[..hash.len() - 1]));
        assert!(!constant_time_eq(&hash, &format!("{hash}0")));
        assert!(!constant_time_eq("", "0"));
    }
}
