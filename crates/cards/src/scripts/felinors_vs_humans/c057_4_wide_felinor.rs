//! FvH #57.4 Wide Felinor (SPEC §8.14 row 57.4; §6.1 Taunt).
//! Keywords only, the catalog's data, so there is nothing to run.

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-057-4";

pub fn script() -> CardScripts {
    let base = Script::default();
    // Same script on both faces: Radiant is catalog data only.
    let radiant = base.clone();
    CardScripts { base, radiant }
}

// FvH #57.4 Wide Felinor — SPEC §8.14 row 57.4.
#[cfg(test)]
mod tests {
    use super::ID;
    use jackioh_engine::testkit::*;

    use crate::scenario;

    const P1: PlayerId = PlayerId::P1;
    const P2: PlayerId = PlayerId::P2;

    const ATTACKER: &str = "stand-in (1) 3/3";
    const FILLER: &str = "stand-in (0) Spell";

    fn guarded(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": { "hand": [FILLER], "field": [ATTACKER] },
            "p2": { "hand": [FILLER], "field": [{ "def": ID, "radiant": radiant }] },
        }))
    }

    fn taunt_holds(s: &mut Scenario) {
        let attacker = s.unit_at(P1, 1);
        let felinor = s.unit_at(P2, 1);
        assert!(has_keyword(&s.stats(&felinor).keywords, KeywordKind::Taunt));
        s.expect_refused(|s| s.attack(&attacker, "hero"));
        s.expect_health(P2, HERO_HEALTH);
        s.attack(&attacker, &felinor);
    }

    mod base {
        use super::*;

        #[test]
        fn its_taunt_keeps_the_enemy_off_your_hero() {
            let mut s = guarded(false);
            taunt_holds(&mut s);
            let felinor = s.unit_at(P2, 1);
            s.expect_stats(&felinor, json!({ "health": 4 - 3 }));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn its_taunt_keeps_the_enemy_off_your_hero() {
            let mut s = guarded(true);
            taunt_holds(&mut s);
            let felinor = s.unit_at(P2, 1);
            s.expect_stats(&felinor, json!({ "health": 8 - 3 }));
        }
    }
}
