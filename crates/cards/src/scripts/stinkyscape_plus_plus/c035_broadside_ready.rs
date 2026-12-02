//! SPEC §8.15 S++ #35 Broadside-Ready (R2657000, R1852000): keywords only, an empty script.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplusplus-035";

pub fn script() -> CardScripts {
    let base = Script::default();
    let radiant = base.clone();
    CardScripts { base, radiant }
}
