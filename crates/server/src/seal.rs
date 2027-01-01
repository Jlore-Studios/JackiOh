//! #5717, R5717000: a game's seed and checkpoints sealed at rest with AES-256-GCM, as `key id ‖ nonce ‖
//! ciphertext ‖ tag` for one column of one match (the associated data). Empty stays empty.
//!
//! Not covered: random nonces stay safe only to about 2^32 writes per key (SP 800-38D); rotate before.

use ring::aead::{AES_256_GCM, Aad, LessSafeKey, NONCE_LEN, Nonce, UnboundKey};
use ring::rand::{SecureRandom, SystemRandom};

use crate::config::{ENGINE_KEY_BYTES, SEALED_KEY_ID_BYTES};

pub const MATCH_SEED: &str = "matches.seed";
pub const DUOS_MATCH_SEED: &str = "duos_matches.seed";
pub const MATCH_CHECKPOINT: &str = "match_checkpoints.body";
pub const DUOS_MATCH_CHECKPOINT: &str = "duos_match_checkpoints.body";
pub const BATTLEGROUNDS_STATE: &str = "battlegrounds_games.state";
/// R9324002: an account's row rather than a match's.
pub const SECOND_FACTOR_SECRET: &str = "second_factors.secret";

const MARK_CONTEXT: &[u8] = b"jackioh mark v1\0";
const KEY_ID_CONTEXT: &[u8] = b"jackioh engine key id v1\0";

pub type EngineKey = [u8; ENGINE_KEY_BYTES];
pub type KeyId = [u8; SEALED_KEY_ID_BYTES];

/// `ENGINE_SECRET_KEY` and `ENGINE_SECRET_KEYS_OLD`; without the first, sealing fails naming it. `Debug`
/// prints only key ids.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct EngineKeys {
    current: Option<EngineKey>,
    old: Vec<EngineKey>,
}

impl std::fmt::Debug for EngineKeys {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EngineKeys")
            .field("current", &self.current.as_ref().map(|key| hex(&key_id(key))))
            .field(
                "old",
                &self.old.iter().map(|key| hex(&key_id(key))).collect::<Vec<_>>(),
            )
            .finish()
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

pub fn key_id(key: &EngineKey) -> KeyId {
    let mut context = ring::digest::Context::new(&ring::digest::SHA256);
    context.update(KEY_ID_CONTEXT);
    context.update(key);
    let digest = context.finish();
    let mut id = [0; SEALED_KEY_ID_BYTES];
    id.copy_from_slice(&digest.as_ref()[..SEALED_KEY_ID_BYTES]);
    id
}

/// The key id a sealed value names; `None` for an empty value, which holds nothing.
pub fn sealed_key_id(sealed: &[u8]) -> Option<KeyId> {
    sealed.get(..SEALED_KEY_ID_BYTES)?.try_into().ok()
}

const NOT_SET: &str = "ENGINE_SECRET_KEY is not set, so a game's seed or checkpoint can be neither sealed nor opened (#5717; crates/server/README.md, Settings)";

impl EngineKeys {
    pub fn new(current: Option<EngineKey>, old: Vec<EngineKey>) -> Result<EngineKeys, String> {
        let mut ids: Vec<KeyId> = current.iter().chain(&old).map(key_id).collect();
        ids.sort_unstable();
        if ids.windows(2).any(|pair| pair[0] == pair[1]) {
            return Err("ENGINE_SECRET_KEY and ENGINE_SECRET_KEYS_OLD hold the same key twice, or two keys whose ids clash: drop the repeat, or make the new key again".to_string());
        }
        Ok(EngineKeys { current, old })
    }

    pub fn has_current(&self) -> bool {
        self.current.is_some()
    }

    pub fn current_id(&self) -> Option<KeyId> {
        self.current.as_ref().map(key_id)
    }

    pub fn holds(&self, id: &KeyId) -> bool {
        self.current.iter().chain(&self.old).any(|key| key_id(key) == *id)
    }

    /// What stands for `value` where the value itself is not to be kept, as hex: under the current key first, then
    /// under each old one. `kind` keeps equal values of two kinds apart.
    pub fn marks(&self, kind: &str, value: &str) -> Vec<String> {
        let mark = |key: &EngineKey| {
            let mut context =
                ring::hmac::Context::with_key(&ring::hmac::Key::new(ring::hmac::HMAC_SHA256, key));
            for part in [MARK_CONTEXT, kind.as_bytes(), b"\0", value.as_bytes()] {
                context.update(part);
            }
            hex(context.sign().as_ref())
        };
        self.current.iter().chain(&self.old).map(mark).collect()
    }

    fn aad(column: &str, match_id: &str) -> Vec<u8> {
        [column.as_bytes(), b"\0", match_id.as_bytes()].concat()
    }

    /// `plain` sealed under the current key for `column` of match `match_id`; empty stays empty.
    pub fn seal(&self, column: &str, match_id: &str, plain: &[u8]) -> Result<Vec<u8>, String> {
        if plain.is_empty() {
            return Ok(Vec::new());
        }
        let key = self.current.as_ref().ok_or(NOT_SET)?;
        let mut nonce = [0u8; NONCE_LEN];
        SystemRandom::new()
            .fill(&mut nonce)
            .map_err(|_| "the system's random source failed".to_string())?;
        let mut body = plain.to_vec();
        aead_key(key)
            .seal_in_place_append_tag(
                Nonce::assume_unique_for_key(nonce),
                Aad::from(Self::aad(column, match_id)),
                &mut body,
            )
            .map_err(|_| format!("{column} of match {match_id} could not be sealed"))?;
        Ok([&key_id(key)[..], &nonce, &body].concat())
    }

    /// Fails on another row's or column's value, a changed byte, or a key this server does not hold.
    pub fn open(&self, column: &str, match_id: &str, sealed: &[u8]) -> Result<Vec<u8>, String> {
        if sealed.is_empty() {
            return Ok(Vec::new());
        }
        let refused = || {
            format!("{column} of match {match_id} does not open: it was sealed for another row, or changed")
        };
        let id = sealed_key_id(sealed).ok_or_else(refused)?;
        let key = self
            .current
            .iter()
            .chain(&self.old)
            .find(|key| key_id(key) == id)
            .ok_or_else(|| {
                if self.current.is_none() {
                    NOT_SET.to_string()
                } else {
                    format!(
                        "{column} of match {match_id} was sealed under key {}, which neither ENGINE_SECRET_KEY nor ENGINE_SECRET_KEYS_OLD holds",
                        hex(&id)
                    )
                }
            })?;
        let rest = &sealed[SEALED_KEY_ID_BYTES..];
        if rest.len() < NONCE_LEN {
            return Err(refused());
        }
        let (nonce, body) = rest.split_at(NONCE_LEN);
        let nonce = Nonce::try_assume_unique_for_key(nonce).map_err(|_| refused())?;
        let mut body = body.to_vec();
        let plain = aead_key(key)
            .open_in_place(nonce, Aad::from(Self::aad(column, match_id)), &mut body)
            .map_err(|_| refused())?;
        Ok(plain.to_vec())
    }

    pub fn seal_text(&self, column: &str, match_id: &str, plain: &str) -> Result<Vec<u8>, String> {
        self.seal(column, match_id, plain.as_bytes())
    }

    pub fn open_text(&self, column: &str, match_id: &str, sealed: &[u8]) -> Result<String, String> {
        String::from_utf8(self.open(column, match_id, sealed)?)
            .map_err(|_| format!("{column} of match {match_id} opened to bytes that are not text"))
    }
}

fn aead_key(key: &EngineKey) -> LessSafeKey {
    LessSafeKey::new(UnboundKey::new(&AES_256_GCM, key).expect("an EngineKey is an AES-256 key"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A test-only key, made fresh here, never a deployment's.
    fn test_only_key() -> EngineKey {
        let mut key = [0; ENGINE_KEY_BYTES];
        SystemRandom::new().fill(&mut key).expect("random bytes");
        key
    }

    #[test]
    fn r10222009_a_mark_hides_its_value_and_outlives_a_change_of_key() {
        let (old, new) = (test_only_key(), test_only_key());
        let before = EngineKeys::new(Some(old), Vec::new())
            .expect("one key")
            .marks("address", "max");
        let now = EngineKeys::new(Some(new), vec![old]).expect("two keys");
        let marks = now.marks("address", "max");
        assert_eq!(
            (marks.len(), &marks[1..]),
            (2, &before[..]),
            "the current key's first"
        );
        assert!(marks.iter().all(|mark| mark.len() == 64 && !mark.contains("max")));
        assert!(!now.marks("jlore id", "max").contains(&marks[0]), "another kind");
        assert!(EngineKeys::default().marks("address", "max").is_empty());
    }

    #[test]
    fn r5717000_a_sealed_value_opens_only_for_its_own_column_and_match() {
        let keys = EngineKeys::new(Some(test_only_key()), Vec::new()).expect("one key");
        let sealed = keys.seal_text(MATCH_SEED, "m1", "seed-123").expect("sealed");
        assert!(
            !sealed.windows(8).any(|window| window == b"seed-123"),
            "no plain text"
        );
        assert_eq!(
            keys.open_text(MATCH_SEED, "m1", &sealed).expect("opens"),
            "seed-123"
        );
        assert!(
            keys.open_text(MATCH_SEED, "m2", &sealed).is_err(),
            "another match"
        );
        assert!(
            keys.open_text(DUOS_MATCH_SEED, "m1", &sealed).is_err(),
            "another column"
        );
        let mut changed = sealed.clone();
        *changed.last_mut().expect("a tag") ^= 1;
        assert!(
            keys.open_text(MATCH_SEED, "m1", &changed).is_err(),
            "a changed byte"
        );
        assert_ne!(
            sealed,
            keys.seal_text(MATCH_SEED, "m1", "seed-123")
                .expect("sealed again")
        );
        assert!(keys.seal_text(MATCH_SEED, "m1", "").expect("empty").is_empty());
    }

    #[test]
    fn r5717001_an_old_key_still_opens_and_a_missing_one_is_named() {
        let (old, new) = (test_only_key(), test_only_key());
        let before = EngineKeys::new(Some(old), Vec::new()).expect("the old key");
        let sealed = before.seal_text(MATCH_CHECKPOINT, "m1", "body").expect("sealed");
        let rotated = EngineKeys::new(Some(new), vec![old]).expect("rotated");
        assert_eq!(
            rotated.open_text(MATCH_CHECKPOINT, "m1", &sealed).expect("opens"),
            "body"
        );
        assert!(rotated.holds(&sealed_key_id(&sealed).expect("an id")));
        let resealed = rotated
            .seal_text(MATCH_CHECKPOINT, "m1", "body")
            .expect("resealed");
        assert_eq!(sealed_key_id(&resealed), rotated.current_id());
        let forgot = EngineKeys::new(Some(new), Vec::new()).expect("the new key alone");
        let refused = forgot
            .open_text(MATCH_CHECKPOINT, "m1", &sealed)
            .expect_err("no old key");
        assert!(refused.contains("ENGINE_SECRET_KEYS_OLD"), "{refused}");
        assert!(EngineKeys::new(Some(new), vec![new]).is_err(), "one key twice");
        let unset = EngineKeys::default()
            .seal_text(MATCH_SEED, "m1", "seed")
            .expect_err("no key");
        assert!(unset.contains("ENGINE_SECRET_KEY"), "{unset}");
    }
}
