//! R767000, R10308000, R10308003: how Mr. Wide's and The Great Wall's scripts stood them in three unit zones before issue
//! #10308 gave them the keyword Wide, run only for the versions `KEPT_SCRIPTS` files them under. The Wall could defend
//! then. It is here and not in the cards' files because a card's level is counted in its file's lines (R5558000).

use jackioh_engine::prelude::*;

use crate::scripts::meditative::c097_7_the_great_wall::TRIBUTE_COST;

/// A script that only stands its Unit in three unit zones, for `tribute` Units when it has one.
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
