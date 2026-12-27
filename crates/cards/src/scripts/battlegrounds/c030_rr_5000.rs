//! SPEC §8.18 BG #30 RR-5000 (R9249052, R9249053, R9249004).
//! S #107 without its Start of turn, which every combat would run: its entry's rule grows it as the shop closes.

use jackioh_engine::prelude::*;

pub const ID: &str = "battlegrounds-030";

pub fn script() -> CardScripts {
    CardScripts::default()
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    #[test]
    fn neither_face_grows_as_a_turn_starts() {
        for (radiant, attack) in [(false, 2), (true, 4)] {
            let mut s = scenario(json!({
                "p1": { "field": [card_spec(ID, radiant)], "library": crate::filler(6) },
                "p2": { "library": crate::filler(6) },
            }));
            crate::next_turn_of(&mut s, P1);
            let unit = s.unit_at(P1, 1);
            assert_eq!(s.stats(&unit).attack, attack);
            assert!(is_starship_piece(s.state(), &unit) && unit_has(s.state(), &unit, KeywordKind::Ranged));
        }
    }
}
