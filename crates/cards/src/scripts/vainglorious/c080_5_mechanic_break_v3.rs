//! SPEC §8.16 VG #80.5 Mechanic Break v3 (R5865100).
//! STUB (#5865): slice VG-I (docs/vainglorious-set.md VG5) replaces this with its script and tests; it
//! waits on B8 (a fixed random effect stamped on a made card), B15 (Mechanic Break's options: either exile,
//! any card, unlowerable Armor, infinite luck), B9 (Fusatron's exile aura and fuse-from-exile). Until then
//! it runs no hook: its keywords and stats are catalog data.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-080-5";

pub fn script() -> CardScripts {
    CardScripts { base: Script::default(), radiant: Script::default() }
}

// No mod tests: a stub (#5865) runs nothing; its slice writes them, and c001_cataclysm_black.rs
// proves every stub registered.
