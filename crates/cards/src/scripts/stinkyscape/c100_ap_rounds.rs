//! SPEC §8.10 Stinkyscape 100 AP Rounds (§6.1, R77, R102, R1086, R1852000, R1852001, R767000).
//! Keywords only, an empty script. It prints no Equip (R4285001): an Equip pick, a lent Equip (S #16) or a granted one fuses
//! it into a host, which keeps its zone and takes the stats,
//! keywords and text; Starship Piece only into a piece. Played alone, its death fuses a copy into a Starship.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-100";

pub fn script() -> CardScripts {
    let base = Script::default();
    // Same script: the Radiant stats are catalog data.
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const ROUNDS: &str = "stinkyscape-100";
    const ARMORED: &str = "stand-in (4) 7/7 Armor 7 R14/14 Armor 7, Reborn";
    const ANCHOR: &str = "core-010"; // Rapid Replenish: Spell (§2.5).

    fn live_kinds(s: &Scenario, card: &str) -> Vec<String> {
        s.stats(card)
            .keywords
            .iter()
            .map(|keyword| keyword.kind().as_str().to_string())
            .collect()
    }

    #[test]
    fn pierce_ignores_armor() {
        let mut s = scenario(json!({
            "p1": { "hand": [ROUNDS, ANCHOR], "mana": 10, "library": filler(4) },
            "p2": { "hand": [ANCHOR], "field": [ARMORED], "library": filler(4) },
        }));
        s.play(ROUNDS, json!({ "zone": 1 }));
        s.end_turn();
        s.end_turn();
        // R346: the 3-attack hit ignores the 7 Armor, so the 7/7 takes 3.
        s.attack(ROUNDS, ARMORED);

        assert_eq!(s.card(ARMORED).damage, 3);
    }

    #[test]
    fn r1852001_equipped_onto_a_unit_the_host_gains_3_1_and_pierce_and_stays_no_piece() {
        let mut s = scenario(json!({
            "p1": { "hand": [VANILLA, ROUNDS, ANCHOR], "mana": 10, "library": filler(4) },
            "p2": { "hand": [ANCHOR], "library": filler(4) },
        }));
        s.play(VANILLA, json!({ "zone": 1 }));
        crate::give_equip(&mut s, ROUNDS);
        s.play(ROUNDS, json!({ "zone": 1, "equip": true }));

        let host = s.unit(PlayerId::P1, 1).expect("the fused host");
        s.expect_stats(host.id.as_str(), json!({ "attack": 7, "health": 5 }));
        let host_kinds = live_kinds(&s, host.id.as_str());
        assert!(host_kinds.contains(&"Pierce".to_string()), "{host_kinds:?}");
        assert!(!host_kinds.contains(&"Starship Piece".to_string()), "{host_kinds:?}");
    }

    #[test]
    fn radiant_is_a_6_2_with_pierce() {
        let mut s = scenario(json!({
            "p1": { "hand": [{ "def": ROUNDS, "radiant": true }, ANCHOR], "mana": 10, "library": filler(4) },
            "p2": { "hand": [ANCHOR], "library": filler(4) },
        }));
        s.play(ROUNDS, json!({ "zone": 1 }));
        s.expect_stats(ROUNDS, json!({ "attack": 6, "health": 2 }));
        assert!(live_kinds(&s, ROUNDS).contains(&"Pierce".to_string()));
    }

    #[test]
    fn r1852000_played_alone_its_death_fuses_a_copy_into_a_dormant_starship() {
        let mut s = scenario(json!({
            "p1": { "hand": [HIT_JOB, ANCHOR], "mana": 10, "field": [ROUNDS], "library": filler(4) },
            "p2": { "hand": [ANCHOR], "library": filler(4) },
        }));
        let me = s.card(ROUNDS).clone();
        s.play(HIT_JOB, json!({ "targets": pick::instance(&me) }));

        s.expect_in_zone(ROUNDS, "graveyard");
        let ship = dormant_starship_of(s.state(), PlayerId::P1).cloned().expect("a piece that died fuses a copy into a Dormant Starship");
        assert_eq!(
            starship_pieces_of(&ship).iter().map(|piece| piece.def_id.as_str()).collect::<Vec<_>>(),
            vec![ROUNDS]
        );
    }
}
