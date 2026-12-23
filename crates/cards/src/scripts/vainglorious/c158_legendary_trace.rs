//! SPEC §8.16 VG #158 Legendary Trace (R7767000, R7767001, R7778003).

use crate::scripts::series::trace;
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-158";

pub fn script() -> CardScripts {
    trace::script()
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    #[test]
    fn r7767001_its_holders_turn_end_makes_it_a_legendary_card_that_keeps_the_trace() {
        for radiant in [false, true] {
            let became = trace_held_to_turn_end(ID, radiant);
            assert_eq!(became.rarity, Rarity::Legendary, "radiant {radiant}");
        }
    }
}
