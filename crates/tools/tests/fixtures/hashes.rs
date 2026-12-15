//! The pinned handicapped fixture's seed and fold hash, shared by the `golden`,
//! `replay_check` and `replay` integration tests. The bin's `HANDICAP_FIXTURE_SEED` and `HANDICAP_HASH`
//! (`crates/tools/src/golden.rs`) are unreachable from integration tests, so this module is the
//! single copy the assertions pin. Refresh both values only with the fixture itself, on a
//! deliberate rules change, as the engine testkit's `HOTSEAT_HASH` is.

/// The handicapped wave's seed, the `--seeds` range `golden record` regenerates the fixture with.
pub const HANDICAP_SEED: &str = "224";

/// The handicapped record's final state hash, which `golden check`, `replay-check` and `replay` all fold to.
pub const HANDICAP_HASH: &str = "a3eb4b0b";
