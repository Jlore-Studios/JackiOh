//! SPEC §8.10 Stinkyscape 48 Ultralight Chassis (R1852000, R1852001, R767000).
//! Keywords only (§6.1): its script is empty. It prints no Equip (R4285001): an Equip pick, a lent Equip (S #16) or a granted one
//! (R1086) fuses it into a host, the host keeping its zone and taking its stats, keywords and text (R77, R102), Starship Piece only
//! into a piece (R1852001); played alone its death fuses a copy into its owner's Dormant Starship (R1852000).

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-048";

pub fn script() -> CardScripts {
    let base = Script::default();
    // Radiant doubles the stats: catalog data only.
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const CHASSIS: &str = "stinkyscape-048";
    const ANCHOR: &str = "core-010"; // Rapid Replenish: a Spell (§2.5)

    fn kinds(s: &Scenario, card: &str) -> Vec<String> {
        s.stats(card)
            .keywords
            .iter()
            .map(|keyword| keyword.kind().as_str().to_string())
            .collect()
    }

    #[test]
    fn rush_may_attack_a_unit_the_turn_it_is_played_but_not_the_hero() {
        let mut s = scenario(json!({
            "p1": { "hand": [CHASSIS, ANCHOR], "mana": 10, "library": filler(4) },
            "p2": { "hand": [ANCHOR], "field": [VANILLA], "library": filler(4) },
        }));
        s.play(CHASSIS, json!({ "zone": 1 }));

        // §4.2: Rush cannot hit the hero on its summon turn, but may hit a unit.
        s.expect_refused(|s| s.attack(CHASSIS, "hero"));
        s.attack(CHASSIS, VANILLA);
        // Its 3 Attack leaves the 4/4 on 1; the 4 struck back kills it.
        s.expect_stats(VANILLA, json!({ "health": 1 }));
        s.expect_in_zone(CHASSIS, "graveyard");
    }

    #[test]
    fn death_fuses_a_copy_into_the_dormant_starship() {
        let mut s = scenario(json!({
            "p1": { "hand": [HIT_JOB, ANCHOR], "mana": 10, "field": [CHASSIS], "library": filler(4) },
            "p2": { "hand": [ANCHOR], "library": filler(4) },
        }));
        let me = s.card(CHASSIS).clone();
        s.play(HIT_JOB, json!({ "targets": pick::instance(&me) }));

        s.expect_in_zone(CHASSIS, "graveyard");
        let ship = dormant_starship_of(s.state(), PlayerId::P1).cloned();
        assert!(ship.is_some(), "a piece that died fuses a copy into a Dormant Starship");
        assert_eq!(
            starship_pieces_of(&ship.expect("the ship"))
                .iter()
                .map(|piece| piece.def_id.as_str())
                .collect::<Vec<_>>(),
            vec![CHASSIS]
        );
    }

    #[test]
    fn r1852001_equipped_onto_a_unit_the_host_gains_3_1_and_rush_and_stays_no_piece() {
        let mut s = scenario(json!({
            "p1": { "hand": [VANILLA, CHASSIS, ANCHOR], "mana": 10, "library": filler(4) },
            "p2": { "hand": [ANCHOR], "library": filler(4) },
        }));
        s.play(VANILLA, json!({ "zone": 1 }));
        crate::give_equip(&mut s, CHASSIS);
        s.play(CHASSIS, json!({ "zone": 1, "equip": true }));

        let host = s.unit(PlayerId::P1, 1).expect("the fused host");
        s.expect_stats(host.id.as_str(), json!({ "attack": 7, "health": 5 }));
        let host_kinds = kinds(&s, host.id.as_str());
        assert!(host_kinds.contains(&"Rush".to_string()), "{host_kinds:?}");
        // A piece equipped onto a non-piece leaves it no piece (R1852001).
        assert!(!host_kinds.contains(&"Starship Piece".to_string()), "{host_kinds:?}");
    }

    #[test]
    fn radiant_is_a_6_2_with_starship_piece_and_rush() {
        let mut s = scenario(json!({
            "p1": { "hand": [{ "def": CHASSIS, "radiant": true }, ANCHOR], "mana": 10, "library": filler(4) },
            "p2": { "hand": [ANCHOR], "library": filler(4) },
        }));
        s.play(CHASSIS, json!({ "zone": 1 }));
        s.expect_stats(CHASSIS, json!({ "attack": 6, "health": 2 }));
        let live = kinds(&s, CHASSIS);
        assert!(live.contains(&"Rush".to_string()) && live.contains(&"Starship Piece".to_string()), "{live:?}");
    }
}
