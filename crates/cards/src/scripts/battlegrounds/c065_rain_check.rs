//! SPEC §8.18 BG #65 Rain Check (R9249052, R9254004).
//! A card new to the mode, a tavern spell of the shop alone: its entry's rule keeps the Unit.

use jackioh_engine::prelude::*;

pub const ID: &str = "battlegrounds-065";

pub fn script() -> CardScripts {
    CardScripts::default()
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    #[test]
    fn neither_face_does_a_thing_outside_the_shop() {
        for radiant in [false, true] {
            let mut s = scenario(json!({
                "p1": { "field": [VANILLA], "hand": [card_spec(ID, radiant)], "mana": 9, "library": crate::filler(4) },
                "p2": { "field": [VANILLA], "library": crate::filler(4) },
            }));
            s.play(&s.hand(P1)[0].clone(), json!({}));
            assert_no_prompt(&s);
            assert_eq!((units_of(&s, P1).len(), units_of(&s, P2).len()), (1, 1));
        }
    }
}
