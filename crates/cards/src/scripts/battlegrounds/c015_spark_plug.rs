//! SPEC §8.18 BG #15 Plagiarized: Spark Plug (R9249052, R9249053, R9249005).
//! Its entry's rule pays, in the shop after a combat it attacked in, so no script runs.

use jackioh_engine::prelude::*;

pub const ID: &str = "battlegrounds-015";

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
    fn r9249005_its_attack_gains_no_mana() {
        for (radiant, stats) in [(false, (2, 3)), (true, (4, 6))] {
            let mut s = scenario(json!({ "p1": { "field": [card_spec(ID, radiant)], "mana": 1 }, "p2": { "field": ["stand-in (1) 0/40"] } }));
            let unit = s.unit_at(P1, 1);
            let view = s.stats(&unit);
            assert_eq!((view.attack, view.health), stats);
            s.attack(&unit, s.unit_at(P2, 1));
            assert_eq!(s.state().players[P1].mana.current, 1);
        }
    }
}
