//! SPEC §8.18 BG #64 Frequent Buyer Card (R9249052, R9249005).
//! A card new to the mode that acts in the shop alone, by its entry's rule.

use jackioh_engine::prelude::*;

pub const ID: &str = "battlegrounds-064";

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
