//! SPEC §8.18 BG #28 Salvage Tug (R9249052, R1852000).
//! A card new to the mode whose Cry is its entry's rule, so a Starship it is part of triggers none.

use jackioh_engine::prelude::*;

pub const ID: &str = "battlegrounds-028";

pub fn script() -> CardScripts {
    CardScripts::default()
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    #[test]
    fn it_dies_into_a_starship_on_both_faces() {
        for radiant in [false, true] {
            let mut s = scenario(json!({
                "p1": { "field": [card_spec(ID, radiant)], "hand": [HIT_JOB], "mana": 10, "library": crate::filler(4) },
                "p2": { "library": crate::filler(4) },
            }));
            let me = s.unit_at(P1, 1);
            let own = s.stats(&me).attack;
            s.play(HIT_JOB, pick::targets(pick::instance(&me)));
            let ship = dormant_starship_of(s.state(), P1).expect("a Starship").clone();
            assert_eq!(s.stats(&ship).attack, own);
            assert_eq!(starship_pieces_of(&ship)[0].def_id, ID);
        }
    }
}
