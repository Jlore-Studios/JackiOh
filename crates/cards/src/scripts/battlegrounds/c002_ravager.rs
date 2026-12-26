//! SPEC §8.18 BG #2 Ravager (R9249052, R9249053): TG #9's script on a smaller body, its gain the declared `buff`.

use jackioh_engine::prelude::*;

pub const ID: &str = "battlegrounds-002";

pub fn script() -> CardScripts {
    crate::scripts::training_grounds::c009_ravager::script()
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    fn after_a_kill(radiant: bool) -> (i32, i32) {
        let mut s = scenario(json!({
            "p1": { "field": [card_spec(ID, radiant)], "library": crate::filler(4) },
            "p2": { "field": ["stand-in (1) 1/2"], "library": crate::filler(4) },
        }));
        let (me, prey) = (s.unit_at(P1, 1).id, s.unit_at(P2, 1).id);
        s.attack(me.as_str(), prey.as_str());
        s.expect_in_zone(prey.as_str(), "graveyard");
        let stats = s.stats(me.as_str());
        (stats.attack, stats.max_health)
    }

    #[test]
    fn base_a_kill_gives_3_3() {
        assert_eq!(after_a_kill(false), (7, 8));
    }

    #[test]
    fn radiant_a_kill_gives_6_6() {
        assert_eq!(after_a_kill(true), (14, 16));
    }
}
