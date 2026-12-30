//! SPEC §8.18 BG #78 Jlockeed's Spacerace Propaganda (R9249052, R9249053, R9965002).
//! S #125 in the shop alone: its entry's rule grows the Starship as the shop closes.

use jackioh_engine::prelude::*;

pub const ID: &str = "battlegrounds-078";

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
                "p1": { "backrow": [card_spec(ID, radiant)], "library": crate::filler(4) },
                "p2": { "library": crate::filler(4) },
            }));
            let held = s.hand(P1).len();
            crate::next_turn_of(&mut s, P1);
            assert_eq!(s.hand(P1).len(), held + 1, "a draw alone");
        }
    }
}
