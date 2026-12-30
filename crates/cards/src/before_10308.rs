//! R767000, R10308003: The Great Wall's script issue #10308 replaced, run only for the versions `KEPT_SCRIPTS` files it
//! under. Its script stood it in three unit zones, where the keyword Wide does now, and it could defend. It is here and
//! not in the card's file because the card's level is counted in that file's lines (R5558000).

use jackioh_engine::prelude::*;

use crate::scripts::meditative::c097_7_the_great_wall::TRIBUTE_COST;

fn wide_by_script() -> Script {
    Script {
        static_flags: Some(StaticFlags {
            tribute: Some(TRIBUTE_COST),
            stands_wide: Some(true),
            ..StaticFlags::default()
        }),
        ..Script::default()
    }
}

pub fn great_wall() -> CardScripts {
    CardScripts {
        base: wide_by_script(),
        radiant: wide_by_script(),
    }
}
