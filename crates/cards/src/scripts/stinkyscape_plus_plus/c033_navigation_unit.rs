//! SPEC §8.15 S++ #33 Navigation Unit (R49, R346, R1852000): keywords only, an empty script.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplusplus-033";

pub fn script() -> CardScripts {
    let base = Script::default();
    let radiant = base.clone();
    CardScripts { base, radiant }
}
