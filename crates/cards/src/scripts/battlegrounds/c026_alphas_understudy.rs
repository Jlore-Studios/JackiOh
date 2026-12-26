//! SPEC §8.18 BG #26 Alpha's Understudy (R9249052, R9249005).
//! A card new to the mode that acts in the shop alone, by its entry's rule. In a combat it is a body.

use jackioh_engine::prelude::*;

pub const ID: &str = "battlegrounds-026";

pub fn script() -> CardScripts {
    CardScripts::default()
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    #[test]
    fn it_is_a_body_whose_text_is_the_shops() {
        for (radiant, stats) in [(false, (2, 3)), (true, (4, 6))] {
            let s = scenario(json!({ "p1": { "field": [card_spec(ID, radiant)] } }));
            let view = s.stats(s.unit_at(P1, 1));
            assert_eq!((view.attack, view.health), stats);
        }
    }
}
