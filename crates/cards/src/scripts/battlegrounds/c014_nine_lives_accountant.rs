//! SPEC §8.18 BG #14 Nine-Lives Accountant (R9249052, R9249005, R9249054).
//! A card new to the mode that acts between combats: its entry's rule counts the deaths and pays. In a combat it
//! is a body, so no script runs.

use jackioh_engine::prelude::*;

pub const ID: &str = "battlegrounds-014";

pub fn script() -> CardScripts {
    let base = Script::default();
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    #[test]
    fn it_is_a_felinor_whose_text_is_the_shops() {
        for (radiant, stats) in [(false, (4, 5)), (true, (8, 10))] {
            let s = scenario(json!({ "p1": { "field": [card_spec(ID, radiant)] } }));
            let unit = s.unit_at(P1, 1);
            let view = s.stats(&unit);
            assert_eq!((view.attack, view.health), stats);
            assert!(tags_of(s.state(), &unit).contains(&Tag::Felinor));
        }
    }
}
