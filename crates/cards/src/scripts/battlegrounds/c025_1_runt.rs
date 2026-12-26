//! SPEC §8.18 BG #25.1 Runt (R9249052, R9253003): what BG #25 Litter Runt leaves, a body and no text.

use jackioh_engine::prelude::*;

pub const ID: &str = "battlegrounds-025-1";

pub fn script() -> CardScripts {
    CardScripts::default()
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    #[test]
    fn it_is_a_1_1_and_2_2_radiant() {
        for (radiant, stats) in [(false, (1, 1)), (true, (2, 2))] {
            let s = scenario(json!({ "p1": { "field": [card_spec(ID, radiant)] } }));
            let view = s.stats(s.unit_at(P1, 1));
            assert_eq!((view.attack, view.health), stats);
        }
    }
}
