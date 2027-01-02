//! Every pinned golden seed and fold hash the integration tests assert, shared by the `golden`,
//! `replay_check` and `replay` tests. The bin's constants (`HANDICAP_FIXTURE_SEED`, `RUN_START_HASH`,
//! `START_FIXTURE_SEED`, the `*_HASH` of each start and format record and the rest in
//! `crates/tools/src/golden.rs`) are unreachable from integration tests, so this module is the single
//! test-side copy of them. Refresh a value here and its twin in `src/golden.rs` together, only with the
//! fixture itself, on a deliberate rules change, as the engine testkit's `HOTSEAT_HASH` is.

/// The handicapped wave's seed, the `--seeds` range `golden record` regenerates the fixture with.
pub const HANDICAP_SEED: &str = "224";

/// The handicapped record's final state hash, which `golden check`, `replay-check` and `replay` all fold to.
pub const HANDICAP_HASH: &str = "636750ca";

/// The dungeon-fight record's seed (`RUN_START_FIXTURE_SEED` in the bin).
pub const RUN_START_SEED: &str = "32";

/// The state hash the dungeon-fight record ends on.
pub const RUN_START_HASH: &str = "77205b5c";

/// The seed the dealt, last-boards, Glitch-boards, Core, Classic and Meditative records share.
pub const START_FIXTURE_SEED: &str = "58";

/// The Stinkyscape format record's seed.
pub const STINKYSCAPE_FIXTURE_SEED: &str = "92";

/// The Vainglorious format record's seed.
pub const VAINGLORIOUS_FIXTURE_SEED: &str = "67";

/// The state hash the dealt-seats record ends on.
pub const DEALT_HASH: &str = "928fe3bd";

/// The state hash the last-boards record ends on.
pub const LAST_BOARDS_HASH: &str = "11eb4b16";

/// The state hash the Glitch-boards record ends on.
pub const GLITCH_BOARDS_HASH: &str = "66c0d833";

/// The state hash the Core-format record ends on.
pub const CORE_HASH: &str = "9ab4db79";

/// The state hash the Classic-format record ends on.
pub const CLASSIC_HASH: &str = "78106798";

/// The state hash the Meditative-format record ends on.
pub const MEDITATIVE_HASH: &str = "48ae00fe";

/// The state hash the Stinkyscape-format record ends on.
pub const STINKYSCAPE_HASH: &str = "eace4e05";

/// The state hash the Vainglorious-format record ends on.
pub const VAINGLORIOUS_HASH: &str = "5648baac";

/// The Duos wave's seed the played co-op record plays (`DUOS_PLAYED_SEED` in the bin, #8559).
pub const DUOS_PLAYED_SEED: &str = "354";

/// The `duos_hash` the played co-op record folds to.
pub const DUOS_PLAYED_HASH: &str = "92b71f95";

/// The endings-channel record's golden seed (`ENDINGS_FIXTURE_SEED` in the bin, #8559).
pub const ENDINGS_SEED: &str = "69";

/// The state hash the endings-channel record ends on.
pub const ENDINGS_HASH: &str = "f967897c";

/// The Jlards record's seed (`JLARDS_SEED` in the bin).
pub const JLARDS_SEED: &str = "215";

/// The state hash the Jlards record ends on.
pub const JLARDS_HASH: &str = "0672e51f";

/// The Battlegrounds record's lobby (`BG_SEED` in the bin, #10819).
pub const BG_SEED: &str = "1";

/// The state hash the Battlegrounds record ends on.
pub const BG_HASH: &str = "74c1650c";

/// The day the Assault record plays (`ASSAULT_DATE` in the bin, #10819).
pub const ASSAULT_DATE: &str = "2026-11-23";

/// The hash the Assault record ends on.
pub const ASSAULT_HASH: &str = "bfff4b3c";
