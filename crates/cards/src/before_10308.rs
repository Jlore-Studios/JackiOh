//! R767000: the wide cards' scripts before the keyword Wide (R10308000), out of the cards' files, whose lines set a
//! card's level (R5558000).

use jackioh_engine::prelude::*;

use crate::scripts::meditative::c097_7_the_great_wall::TRIBUTE_COST;

pub fn wide_by_script(tribute: Option<i32>) -> Script {
    Script {
        static_flags: Some(StaticFlags {
            tribute,
            stands_wide: Some(true),
            ..StaticFlags::default()
        }),
        ..Script::default()
    }
}

pub fn great_wall() -> CardScripts {
    CardScripts {
        base: wide_by_script(Some(TRIBUTE_COST)),
        radiant: wide_by_script(Some(TRIBUTE_COST)),
    }
}
