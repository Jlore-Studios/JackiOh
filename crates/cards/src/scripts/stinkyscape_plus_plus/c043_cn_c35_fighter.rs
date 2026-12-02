//! CN C35 Fighter (S++ #43).

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplusplus-043";

pub fn script() -> CardScripts {
    let base = Script::default();
    let radiant = base.clone();
    CardScripts { base, radiant }
}
