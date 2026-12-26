//! SPEC §8.18 BG #25 Plagiarized: Group Project (R9249052, R9249054).
//! New to the mode: its entry's rule gives as the shop closes. In a combat it is a body, so no script runs.

use jackioh_engine::prelude::*;

pub const ID: &str = "battlegrounds-025";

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
    fn it_is_a_plagiarized_unit_whose_text_is_the_shops() {
        for (radiant, stats) in [(false, (3, 4)), (true, (6, 8))] {
            let s = scenario(json!({ "p1": { "field": [card_spec(ID, radiant)] } }));
            let unit = s.unit_at(P1, 1);
            let view = s.stats(&unit);
            assert_eq!((view.attack, view.health), stats);
            assert!(tags_of(s.state(), &unit).contains(&Tag::Plagiarized));
        }
    }
}
