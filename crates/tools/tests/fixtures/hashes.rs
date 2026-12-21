//! Every pinned golden seed and fold hash the integration tests assert, shared by the `golden`,
//! `replay_check` and `replay` tests. The bin's constants (`HANDICAP_FIXTURE_SEED`, `RUN_START_HASH`,
//! `START_FIXTURE_SEED`, the `*_HASH` of each start and format record and the rest in
//! `crates/tools/src/golden.rs`) are unreachable from integration tests, so this module is the single
//! test-side copy of them. Refresh a value here and its twin in `src/golden.rs` together, only with the
//! fixture itself, on a deliberate rules change, as the engine testkit's `HOTSEAT_HASH` is.

/// The handicapped wave's seed, the `--seeds` range `golden record` regenerates the fixture with.
pub const HANDICAP_SEED: &str = "224";

/// The handicapped record's final state hash, which `golden check`, `replay-check` and `replay` all fold to.
pub const HANDICAP_HASH: &str = "a3eb4b0b";

/// The dungeon-fight record's seed (`RUN_START_FIXTURE_SEED` in the bin).
pub const RUN_START_SEED: &str = "58";

/// The state hash the dungeon-fight record ends on.
pub const RUN_START_HASH: &str = "23fb22b3";

/// The seed the dealt, last-boards, Glitch-boards, Core, Classic and Meditative records share.
pub const START_FIXTURE_SEED: &str = "1";

/// The Stinkyscape format record's seed.
pub const STINKYSCAPE_FIXTURE_SEED: &str = "19";

/// The state hash the dealt-seats record ends on.
pub const DEALT_HASH: &str = "6b92ce42";

/// The state hash the last-boards record ends on.
pub const LAST_BOARDS_HASH: &str = "8a152476";

/// The state hash the Glitch-boards record ends on.
pub const GLITCH_BOARDS_HASH: &str = "20155213";

/// The state hash the Core-format record ends on.
pub const CORE_HASH: &str = "5190f12b";

/// The state hash the Classic-format record ends on.
pub const CLASSIC_HASH: &str = "3ea2e4f4";

/// The state hash the Meditative-format record ends on.
pub const MEDITATIVE_HASH: &str = "a0e27efa";

/// The state hash the Stinkyscape-format record ends on.
pub const STINKYSCAPE_HASH: &str = "dc620d32";

/// The Duos wave's seed the played co-op record plays (`DUOS_PLAYED_SEED` in the bin, #8559).
pub const DUOS_PLAYED_SEED: &str = "38";

/// The `duos_hash` the played co-op record folds to.
pub const DUOS_PLAYED_HASH: &str = "5c739577";

/// The endings-channel record's golden seed (`ENDINGS_FIXTURE_SEED` in the bin, #8559).
pub const ENDINGS_SEED: &str = "166";

/// The state hash the endings-channel record ends on.
pub const ENDINGS_HASH: &str = "e0117795";
