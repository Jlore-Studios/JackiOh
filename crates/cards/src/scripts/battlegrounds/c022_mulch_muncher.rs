//! SPEC §8.18 BG #22 Mulch Muncher (R9249052, R9249053, R9253005).
//! C+ #64 fed by its entry in the shop. Cleave for a Trample with no hero to reach.

use jackioh_engine::prelude::*;

pub const ID: &str = "battlegrounds-022";

pub fn script() -> CardScripts {
    CardScripts::default()
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    #[test]
    fn both_faces_cleave() {
        for (radiant, dealt) in [(false, 4), (true, 8)] {
            let wall = "stand-in (1) 0/40";
            let mut s = scenario(json!({
                "p1": { "field": [card_spec(ID, radiant)], "library": crate::filler(4) },
                "p2": { "field": [wall, wall, wall], "library": crate::filler(4) },
            }));
            let (me, middle) = (s.unit_at(P1, 1).id, s.unit_at(P2, 2).id);
            s.attack(me.as_str(), middle.as_str());
            assert!(units_of(&s, P2).iter().all(|unit| unit.damage == dealt));
        }
    }
}
