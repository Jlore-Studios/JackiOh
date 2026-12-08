//! SPEC §8.10 Stinkyscape 101 Overdrive Module (§6.1, R77, R102, R1086, R1852000, R1852001).
//! Keywords only, an empty script. It prints no Equip (R4285001): an Equip pick, a lent Equip (S #16) or a granted one fuses
//! it into a host, which keeps its zone and takes the stats,
//! keywords and text; Starship Piece only into a piece. Played alone, its death fuses a copy into a Starship.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-101";

pub fn script() -> CardScripts {
    let base = Script::default();
    // Same script: the Radiant stats and Brittle are catalog data.
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jackioh_engine::testkit::*;

    use crate::scenario;
    use crate::filler;

    const MODULE: &str = "stinkyscape-101";
    const VANILLA: &str = "stand-in (1) 4/4 R12/12";
    const HIT_JOB: &str = "core-016"; // Hit Job: Destroy a Unit.
    const ANCHOR: &str = "core-010"; // Rapid Replenish: Spell (§2.5).

    fn live_kinds(s: &Scenario, card: &str) -> Vec<String> {
        s.stats(card)
            .keywords
            .iter()
            .map(|keyword| keyword.kind().as_str().to_string())
            .collect()
    }

    #[test]
    fn reborn_returns_it_at_1_health_with_brittle_2_ticking() {
        let mut s = scenario(json!({
            "p1": { "hand": [HIT_JOB, ANCHOR], "mana": 10, "field": [MODULE], "library": filler(4) },
            "p2": { "hand": [ANCHOR], "library": filler(4) },
        }));
        assert_eq!(s.card(MODULE).brittle.as_ref().map(|brittle| brittle.count), Some(2));
        let me = s.card(MODULE).clone();
        s.play(HIT_JOB, json!({ "targets": pick::instance(&me) }));

        let back = s.unit(PlayerId::P1, 1).expect("reborn at 1 health");
        assert_eq!(back.def_id, MODULE);
        s.expect_stats(back.id.as_str(), json!({ "attack": 5, "health": 1, "maxHealth": 5 }));
        assert!(dormant_starship_of(s.state(), PlayerId::P1).is_some());
    }

    #[test]
    fn r1852001_equipped_onto_a_unit_the_host_gains_5_5_and_reborn_and_stays_no_piece() {
        let mut s = scenario(json!({
            "p1": { "hand": [VANILLA, MODULE, ANCHOR], "mana": 10, "library": filler(4) },
            "p2": { "hand": [ANCHOR], "library": filler(4) },
        }));
        s.play(VANILLA, json!({ "zone": 1 }));
        crate::give_equip(&mut s, MODULE);
        s.play(MODULE, json!({ "zone": 1, "equip": true }));

        let host = s.unit(PlayerId::P1, 1).expect("the fused host");
        s.expect_stats(host.id.as_str(), json!({ "attack": 9, "health": 9 }));
        let host_kinds = live_kinds(&s, host.id.as_str());
        assert!(host_kinds.contains(&"Reborn".to_string()), "{host_kinds:?}");
        assert!(!host_kinds.contains(&"Starship Piece".to_string()), "{host_kinds:?}");
    }

    #[test]
    fn radiant_is_a_10_10_with_brittle_4_and_reborn() {
        let mut s = scenario(json!({
            "p1": { "hand": [{ "def": MODULE, "radiant": true }, ANCHOR], "mana": 10, "library": filler(4) },
            "p2": { "hand": [ANCHOR], "library": filler(4) },
        }));
        s.play(MODULE, json!({ "zone": 1 }));
        s.expect_stats(MODULE, json!({ "attack": 10, "health": 10 }));
        assert_eq!(s.card(MODULE).brittle.as_ref().map(|brittle| brittle.count), Some(4));
        assert!(live_kinds(&s, MODULE).contains(&"Reborn".to_string()));
    }
}
