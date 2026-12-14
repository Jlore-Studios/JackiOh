//! SPEC §8.16 VG #38 Miho (R5865100).
//! STUB (#5865): slice VG-J (docs/vainglorious-set.md VG5) replaces this with its script and tests; it
//! waits on H3 (conditional Mighty: Unlucky N times while in hand, and Unlucky outcome tracking), H6
//! (options that grant keywords or activates), B3 (marked-to-steal hand cards), B4 (Unguarded: lasting
//! effects a turn sooner). Until then it runs no hook: its keywords and stats are catalog data.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-038";

pub fn script() -> CardScripts {
    CardScripts { base: Script::default(), radiant: Script::default() }
}

// No mod tests: a stub (#5865) runs nothing; its slice writes them, and c001_cataclysm_black.rs
// proves every stub registered.
