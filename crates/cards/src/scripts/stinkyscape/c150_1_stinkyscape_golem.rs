//! SPEC §7, §8.10 Stinkyscape 150.1 Stinkyscape Golem (R11, R275, R783000, R1852000).
//! No script: the keywords and stats are catalog data, read by §10.4 layer 1 off the radiant face. Rush
//! §4.1 (unit targets only), Flying and Ranged (R783000). It is no Starship Piece, so its death fuses
//! nothing (R1852000).

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-150-1";

pub fn script() -> CardScripts {
    let base = Script::default();
    // Radiant differs in data only (16/16 since #5700), read by layer 1 off `def.radiant`.
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use jackioh_engine::prelude::dormant_starship_of;
    use jackioh_engine::testkit::*;

    use crate::{js, scenario};

    const P1: PlayerId = PlayerId::P1;
    const P2: PlayerId = PlayerId::P2;

    /// Core #19 Midrange Menace, a 9/9 Taunt.
    const MENACE: &str = "core-019";
    const VANILLA: &str = "core-008";
    /// Core #10 Rapid Replenish, a (0) Spell that keeps p1's turn alive.
    const ANCHOR: &str = "core-010";

    fn golem_of(s: &Scenario, player: PlayerId) -> CardInstance {
        s.unit(player, 1)
            .unwrap_or_else(|| panic!("expected {player:?}'s Stinkyscape Golem in lane 1"))
    }

    fn keywords_of(s: &Scenario, card: &CardInstance) -> Vec<String> {
        let mut out: Vec<String> = s
            .stats(card)
            .keywords
            .iter()
            .map(|keyword| js(keyword)["kind"].as_str().unwrap_or_default().to_string())
            .collect();
        out.sort();
        out
    }

    #[test]
    fn rush_it_attacks_a_unit_the_turn_it_lands_and_ranged_takes_no_strike_back() {
        let mut s = scenario(json!({
            "p1": { "field": [ID], "hand": [ANCHOR] },
            "p2": { "field": ["stand-in (1) 4/4"] },
        }));
        let golem = golem_of(&s, P1);
        let turn = s.state().turn;
        s.card_mut(&golem).summoned_turn = Some(turn);
        s.expect_refused(|s| s.attack(&golem, "hero"));
        let foe = s.unit(P2, 1).expect("p2's stand-in");
        s.attack(&golem, &foe);
        s.expect_in_zone(&foe, "graveyard");
        s.expect_stats(&golem, json!({ "health": 8 }));
    }

    #[test]
    fn flying_a_unit_without_flying_or_ranged_cannot_attack_it_in_attack_position() {
        let mut s = scenario(json!({
            "p1": { "field": [VANILLA], "hand": [ANCHOR] },
            "p2": { "field": [ID] },
        }));
        let vanilla = s.unit(P1, 1).expect("p1's Vanilla");
        let golem = golem_of(&s, P2);
        s.expect_refused(|s| s.attack(&vanilla, &golem));
    }

    #[test]
    fn r1852000_its_death_fuses_nothing_into_its_owner_s_dormant_starship() {
        let mut s = scenario(json!({
            "p1": { "field": [{ "def": MENACE, "radiant": true }], "hand": [ANCHOR] },
            "p2": { "field": [{ "def": ID, "position": "DEF" }] },
        }));
        let menace = s.unit(P1, 1).expect("p1's Menace");
        let golem = golem_of(&s, P2);
        s.attack(&menace, &golem);
        s.expect_in_zone(&golem, "gone");
        let fused: Vec<serde_json::Value> = s
            .events()
            .iter()
            .filter(|event| event.event_type().as_str() == "starshipFused")
            .map(js)
            .collect();
        assert!(fused.is_empty(), "nothing is fused: {fused:?}");
        assert!(dormant_starship_of(s.state(), P2).is_none(), "and no Starship is summoned for it");
    }

    /// #3142: it lost Starship Piece, on both faces.
    #[test]
    fn it_is_no_starship_piece_on_either_face() {
        for radiant in [false, true] {
            let s = scenario(json!({
                "p1": { "field": [{ "def": ID, "radiant": radiant }], "hand": [ANCHOR] },
            }));
            let golem = golem_of(&s, P1);
            assert!(!unit_has(s.state(), &golem, KeywordKind::StarshipPiece), "radiant {radiant}");
        }
    }

    #[test]
    fn base_an_8_8_with_flying_ranged_and_rush() {
        let mut s = scenario(json!({
            "p1": { "field": [ID], "hand": [ANCHOR] },
        }));
        let golem = golem_of(&s, P1);
        s.expect_stats(&golem, json!({ "attack": 8, "health": 8, "maxHealth": 8 }));
        assert_eq!(keywords_of(&s, &golem), vec!["Flying", "Ranged", "Rush"]);
    }

    #[test]
    fn radiant_a_16_16_with_the_same_keywords() {
        let mut s = scenario(json!({
            "p1": { "field": [{ "def": ID, "radiant": true }], "hand": [ANCHOR] },
        }));
        let golem = golem_of(&s, P1);
        s.expect_stats(&golem, json!({ "attack": 16, "health": 16, "maxHealth": 16 }));
        assert_eq!(keywords_of(&s, &golem), vec!["Flying", "Ranged", "Rush"]);
    }
}
