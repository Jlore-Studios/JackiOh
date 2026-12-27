//! SPEC §8.18 BG #56 Plagiarized: Compute Cluster (R9249052, R9249053, R9249004).
//! No script in a combat: its entry's rule gives the Buffs for good as the shop closes.

use jackioh_engine::prelude::*;

pub const ID: &str = "battlegrounds-056";

pub fn script() -> CardScripts {
    CardScripts::default()
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    #[test]
    fn neither_face_does_a_thing_in_a_combat() {
        for radiant in [false, true] {
            let mut s = scenario(json!({
                "p1": { "field": [VANILLA], "backrow": [card_spec(ID, radiant)], "library": crate::filler(4) },
                "p2": { "library": crate::filler(4) },
            }));
            crate::next_turn_of(&mut s, P1);
            let unit = s.stats(s.unit_at(P1, 1));
            assert_eq!((unit.attack, unit.health), (4, 4));
        }
    }
}
