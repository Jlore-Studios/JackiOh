//! SPEC §8.16 VG #158 Legendary Trace (R7767000, R7767001, R7778003).
//! Engine C's Trace (E13): never played as itself (`unplayable`), and at its holder's turn end a random
//! card of its printed rarity, which keeps the Trace until it is played; the Radiant face's is Radiant.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-158";

fn trace() -> Script {
    Script {
        static_flags: Some(StaticFlags {
            unplayable: Some(true),
            ..StaticFlags::default()
        }),
        hand_triggers: vec![trace_trigger()],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: trace(),
        radiant: trace(),
    }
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
