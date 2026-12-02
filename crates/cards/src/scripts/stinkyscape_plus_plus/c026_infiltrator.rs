//! Infiltrator (S++ #26).

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplusplus-026";

pub fn script() -> CardScripts {
    let base = Script::default();
    let radiant = base.clone();
    CardScripts { base, radiant }
}
