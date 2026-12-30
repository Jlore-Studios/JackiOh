//! SPEC §8.18 BG #73 Commander of the Guard (R9249052, R9249053, R9255000).
//! VG #123 without Catherine: its entry's rule gives as the warband is built.

use jackioh_engine::prelude::*;

pub const ID: &str = "battlegrounds-073";

pub fn script() -> CardScripts {
    CardScripts::default()
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    #[test]
    fn neither_face_does_a_thing_in_a_combat() {
        for (radiant, stats) in [(false, (5, 8)), (true, (10, 16))] {
            let mut s = scenario(json!({
                "p1": { "field": [card_spec(ID, radiant), VANILLA], "library": crate::filler(6) },
                "p2": { "library": crate::filler(6) },
            }));
            crate::next_turn_of(&mut s, P1);
            assert_no_prompt(&s);
            let units = units_of(&s, P1);
            assert_eq!(units.len(), 2);
            let (own, beside) = (s.stats(&units[0]), s.stats(&units[1]));
            assert_eq!((own.attack, own.health), stats);
            assert_eq!((beside.attack, beside.health), (4, 4));
            assert!(tags_of(s.state(), &units[0]).contains(&Tag::Human));
        }
    }
}
