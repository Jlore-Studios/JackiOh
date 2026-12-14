//! SPEC §8.16 VG #4.1 Top Mobile Loser (R5865100).
//! STUB (#5865): slice VG-E (docs/vainglorious-set.md VG5) replaces this with its script and tests; it
//! waits on A4 (attackable only by a rarity). Until then it runs no hook: its keywords and stats are
//! catalog data.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-004-1";

pub fn script() -> CardScripts {
    CardScripts { base: Script::default(), radiant: Script::default() }
}

// No mod tests: a stub (#5865) runs nothing; its slice writes them, and c001_cataclysm_black.rs
// proves every stub registered.
