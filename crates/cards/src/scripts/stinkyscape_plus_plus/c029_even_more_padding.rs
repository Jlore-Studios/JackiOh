//! SPEC §8.15 S++ #29 Even More Padding (R1852000): keywords only, an empty script.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplusplus-029";

pub fn script() -> CardScripts {
    let base = Script::default();
    let radiant = base.clone();
    CardScripts { base, radiant }
}
