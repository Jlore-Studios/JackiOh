//! SPEC §8.10 Stinkyscape 98 Hull Booster (§6.1, R63, R77, R102, R1086, R1852000, R1852001, R767000).
//! Keywords only, an empty script. It prints no Equip (R4285001): an Equip pick, a lent Equip (S #16) or a granted one fuses
//! it into a host, which keeps its zone and takes the stats,
//! keywords and text; Starship Piece only into a piece. Played alone, its death fuses a copy into a Starship.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-098";

pub fn script() -> CardScripts {
    let base = Script::default();
    // Same script: the Radiant stats and Armor are catalog data.
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const BOOSTER: &str = "stinkyscape-098";
    const WEAK: &str = "core-007";
    const ANCHOR: &str = "core-010"; // Rapid Replenish: Spell (§2.5).

    fn live_kinds(s: &Scenario, card: &str) -> Vec<String> {
        s.stats(card)
            .keywords
            .iter()
            .map(|keyword| keyword.kind().as_str().to_string())
            .collect()
    }

    #[test]
    fn armor_makes_each_hit_on_it_2_less() {
        let mut s = scenario(json!({
            "active": "p2",
            "p1": { "hand": [ANCHOR], "field": [BOOSTER], "library": filler(4) },
            "p2": { "hand": [ANCHOR], "field": [WEAK], "library": filler(4) },
        }));
        s.attack(WEAK, BOOSTER);
        s.expect_in_zone(BOOSTER, "field");
        assert_eq!(s.card(BOOSTER).damage, 0);
    }

    #[test]
    fn r1852001_equipped_onto_a_unit_the_host_gains_1_1_and_armor_2_and_stays_no_piece() {
        let mut s = scenario(json!({
            "p1": { "hand": [VANILLA, BOOSTER, ANCHOR], "mana": 10, "library": filler(4) },
            "p2": { "hand": [ANCHOR], "library": filler(4) },
        }));
        s.play(VANILLA, json!({ "zone": 1 }));
        crate::give_equip(&mut s, BOOSTER);
        s.play(BOOSTER, json!({ "zone": 1, "equip": true }));

        let host = s.unit(PlayerId::P1, 1).expect("the fused host");
        s.expect_stats(host.id.as_str(), json!({ "attack": 5, "health": 5 }));
        assert_eq!(s.stats(host.id.as_str()).armor, 2);
        let host_kinds = live_kinds(&s, host.id.as_str());
        assert!(host_kinds.contains(&"Armor".to_string()), "{host_kinds:?}");
        assert!(!host_kinds.contains(&"Starship Piece".to_string()), "{host_kinds:?}");
    }

    #[test]
    fn radiant_is_a_2_2_with_armor_4() {
        let mut s = scenario(json!({
            "p1": { "hand": [{ "def": BOOSTER, "radiant": true }, ANCHOR], "mana": 10, "library": filler(4) },
            "p2": { "hand": [ANCHOR], "library": filler(4) },
        }));
        s.play(BOOSTER, json!({ "zone": 1 }));
        s.expect_stats(BOOSTER, json!({ "attack": 2, "health": 2 }));
        assert_eq!(s.stats(BOOSTER).armor, 4);
        assert!(live_kinds(&s, BOOSTER).contains(&"Armor".to_string()));
    }

    #[test]
    fn r1852000_played_alone_its_death_fuses_a_copy_into_a_dormant_starship() {
        let mut s = scenario(json!({
            "p1": { "hand": [HIT_JOB, ANCHOR], "mana": 10, "field": [BOOSTER], "library": filler(4) },
            "p2": { "hand": [ANCHOR], "library": filler(4) },
        }));
        let me = s.card(BOOSTER).clone();
        s.play(HIT_JOB, json!({ "targets": pick::instance(&me) }));

        s.expect_in_zone(BOOSTER, "graveyard");
        let ship = dormant_starship_of(s.state(), PlayerId::P1).cloned().expect("a piece that died fuses a copy into a Dormant Starship");
        assert_eq!(
            starship_pieces_of(&ship).iter().map(|piece| piece.def_id.as_str()).collect::<Vec<_>>(),
            vec![BOOSTER]
        );
    }
}
