//! FvH #57.5 Narrow Felinor (SPEC §8.14 row 57.5; §6.1 Charge).
//! Keywords only, the catalog's data, so there is nothing to run.

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-057-5";

pub fn script() -> CardScripts {
    let base = Script::default();
    // Same script on both faces: Radiant is catalog data only.
    let radiant = base.clone();
    CardScripts { base, radiant }
}

// FvH #57.5 Narrow Felinor — SPEC §8.14 row 57.5.
#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const FILLER: &str = "stand-in (0) Spell";

    fn charged(radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, FILLER] },
            "p2": { "hand": [FILLER] },
        }));
        s.play(ID, json!({}));
        let felinor = s.unit_at(P1, 1);
        s.attack(&felinor, "hero");
        s
    }

    /// Played this turn, it attacks the enemy Unit `WALL` at once: the Wall's Health after the hit.
    fn charges_a_unit(radiant: bool) -> i32 {
        let mut s = scenario(json!({
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, FILLER] },
            "p2": { "hand": [FILLER], "field": [WALL] },
        }));
        s.play(ID, json!({}));
        let (felinor, wall) = (s.unit_at(P1, 1), s.unit_at(P2, 1));
        s.attack(&felinor, &wall);
        s.stats(&wall).health
    }

    const WALL: &str = "stand-in (1) 0/20";

    mod base {
        use super::*;

        #[test]
        fn its_charge_hits_the_enemy_hero_the_turn_it_lands() {
            let mut s = charged(false);
            s.expect_health(P2, HERO_HEALTH - 4);
        }

        #[test]
        fn its_charge_hits_an_enemy_unit_the_turn_it_lands() {
            assert_eq!(charges_a_unit(false), 20 - 4);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn its_charge_hits_the_enemy_hero_the_turn_it_lands() {
            let mut s = charged(true);
            s.expect_health(P2, HERO_HEALTH - 8);
        }

        #[test]
        fn its_charge_hits_an_enemy_unit_the_turn_it_lands() {
            assert_eq!(charges_a_unit(true), 20 - 8);
        }
    }
}
