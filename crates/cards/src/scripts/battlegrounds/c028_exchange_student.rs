//! SPEC §8.18 BG #28 Exchange Student (R9249052, R9249054).
//! Its entry's rule gives as the shop closes.

use jackioh_engine::prelude::*;

pub const ID: &str = "battlegrounds-028";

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
    fn it_is_a_body_whose_text_is_the_shops() {
        for (radiant, stats) in [(false, (4, 4)), (true, (8, 8))] {
            let s = scenario(json!({ "p1": { "field": [card_spec(ID, radiant)] } }));
            let unit = s.unit_at(P1, 1);
            let view = s.stats(&unit);
            assert_eq!((view.attack, view.health), stats);
            assert!(tags_of(s.state(), &unit).is_empty());
        }
    }
}
