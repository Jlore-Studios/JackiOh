//! SPEC §8.16 VG #6 Reflex Block (R5865100).
//! STUB (#5865): slice VG-E (docs/vainglorious-set.md VG5) replaces this with its script and tests; it
//! waits on A8 (a Trap that reveals on a damaging Spell (the catalog's `dealsDamage`, R1748001,
//! classifies)). Until then it runs no hook: its keywords and stats are catalog data.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-006";

pub fn script() -> CardScripts {
    CardScripts { base: Script::default(), radiant: Script::default() }
}

// No mod tests: a stub (#5865) runs nothing; its slice writes them, and c001_cataclysm_black.rs
// proves every stub registered.
