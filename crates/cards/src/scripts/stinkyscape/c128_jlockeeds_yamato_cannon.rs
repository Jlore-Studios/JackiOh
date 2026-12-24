//! Stinkyscape #128 Jlockeed's Yamato Cannon (SPEC §8.10 row 128; §6.1, R63, R783000, R1852000, R1878001,
//! R3935000, R5700007, R1175000, R767000). Rush, Ranged, Cleave and the Radiant Pierce are printed keywords
//! the engine plays: no strike back from a defender without Ranged, and the attack splashes the Units beside
//! its target, which never strike back. The Embiggened Starship Piece is lent by its text to the card stamped
//! embiggened, as S #127's, and its Attack added at layer 2, none once a Set stats replaced its stat line, as
//! the Walls'.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-128";

const EMBIGGENED_ATTACK: [i32; 2] = [1, 3];
/// Both faces' through #8853.
const EMBIGGENED_ATTACK_BEFORE_8853: [i32; 2] = [1, 4];

/// R1878001: the keyword and the Attack hold only on a card stamped embiggened.
pub(crate) fn cannon(attack: i32) -> Script {
    let embiggened = |card: &CardInstance| card.embiggened == Some(true);
    Script {
        conditional_keywords: Some(read_hook(move |a| {
            if embiggened(a.self_) { vec![Keyword::StarshipPiece] } else { Vec::new() }
        })),
        set_stat: Some(read_hook(move |a| SetStat {
            attack: (embiggened(a.self_) && a.self_.stats_override.is_none() && attack > 0).then_some(attack),
            max_health: None,
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    let [base, radiant] = EMBIGGENED_ATTACK.map(cannon);
    CardScripts { base, radiant }
}

/// R767000: the Radiant Embiggened Attack before the Radiant pass (#8853).
pub fn script_before_8853() -> CardScripts {
    let [base, radiant] = EMBIGGENED_ATTACK_BEFORE_8853.map(cannon);
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::script_before_8853;
    use crate::testing::*;

    const CANNON: &str = "stinkyscape-128";

    fn played(radiant: bool, embiggened: bool) -> Scenario {
        let mut s = scenario(json!({
            "seed": "yamato",
            "p1": {
                "hand": [card_spec(CANNON, radiant), HIT_JOB, FILLER],
                "library": filler(6),
                "mana": 10,
            },
            "p2": {
                "hand": [FILLER],
                "field": [
                    { "def": VANILLA, "lane": 2 },
                    { "def": VANILLA, "lane": 3 },
                    { "def": VANILLA, "lane": 4 },
                ],
                "library": filler(6),
            },
        }));
        s.play(CANNON, json!({ "zone": 3, "embiggen": embiggened }));
        s
    }

    fn is_piece(s: &Scenario, id: &str) -> bool {
        has_keyword(&s.stats(id).keywords, KeywordKind::StarshipPiece)
    }

    #[test]
    fn r783000_r63_its_attack_cleaves_the_units_beside_its_target_and_takes_no_strike_back() {
        for radiant in [false, true] {
            let mut s = scenario(json!({
                "seed": "yamato-attack",
                "p1": { "hand": [FILLER], "field": [{ "def": CANNON, "lane": 3, "radiant": radiant }], "library": filler(6) },
                "p2": {
                    "hand": [FILLER],
                    "field": [
                        { "def": VANILLA, "lane": 2, "damage": 2 },
                        // 2 health left: the base face's 2 takes it.
                        { "def": VANILLA, "lane": 3, "damage": 2 },
                        { "def": VANILLA, "lane": 4, "damage": 2 },
                    ],
                    "library": filler(6),
                },
            }));
            let cannon = s.unit(P1, 3).expect("the Cannon").id;
            let [left, middle, right] = [2, 3, 4].map(|lane| s.unit(P2, lane).expect("a Vanilla").id);
            s.attack(cannon.as_str(), middle.as_str());
            // The target takes the hit, its neighbors the splash; the 4 back never lands.
            s.expect_in_zone(middle.as_str(), "graveyard");
            s.expect_in_zone(left.as_str(), "graveyard");
            s.expect_in_zone(right.as_str(), "graveyard");
            s.expect_in_zone(cannon.as_str(), "field");
            s.expect_stats(cannon.as_str(), json!({ "health": if radiant { 2 } else { 1 } }));
        }
    }

    #[test]
    fn r5700007_rush_attacks_a_unit_the_turn_it_lands_never_the_hero_on_both_faces() {
        for (radiant, embiggened) in [(false, false), (false, true), (true, false), (true, true)] {
            let mut s = played(radiant, embiggened);
            let cannon = s.unit(P1, 3).expect("the Cannon").id;
            let has_rush = has_keyword(&s.stats(cannon.as_str()).keywords, KeywordKind::Rush);
            assert!(has_rush, "radiant {radiant} embiggened {embiggened}");
            s.expect_refused(|s| s.attack(cannon.as_str(), "hero"));
            let target = s.unit(P2, 3).expect("a Vanilla").id;
            s.attack(cannon.as_str(), target.as_str());
            assert!(
                s.last_events()
                    .iter()
                    .any(|event| event.event_type() == GameEventType::AttackDeclared),
                "radiant {radiant} embiggened {embiggened}"
            );
        }
    }

    #[test]
    fn r5700007_r8853000_it_is_2_1_radiant_4_2_with_pierce_and_embiggened_3_1_radiant_7_2() {
        for (radiant, embiggened, attack, health) in
            [(false, false, 2, 1), (false, true, 3, 1), (true, false, 4, 2), (true, true, 7, 2)]
        {
            let mut s = played(radiant, embiggened);
            let cannon = s.unit(P1, 3).expect("the Cannon").id;
            s.expect_stats(cannon.as_str(), json!({ "attack": attack, "health": health }));
            let pierce = has_keyword(&s.stats(cannon.as_str()).keywords, KeywordKind::Pierce);
            assert_eq!(pierce, radiant, "radiant {radiant} embiggened {embiggened}");
        }
    }

    #[test]
    fn r5700007_r3935000_a_set_stands_at_the_stats_it_sets() {
        let mut s = played(true, true);
        let cannon = s.unit(P1, 3).expect("the Cannon").id;
        crate::run_as(
            &mut s,
            jackioh_engine::effects::set_stats_all(json_as(json!({ "side": "any", "attack": 5, "health": 5 }))),
            P1,
        );
        s.expect_stats(cannon.as_str(), json!({ "attack": 5, "health": 5 }));
    }

    #[test]
    fn r5700007_r767000_the_kept_script_adds_no_attack() {
        crate::under_kept(CANNON, crate::history::yamato_cannon_before_5700(), || {
            for (radiant, attack) in [(false, 2), (true, 4)] {
                let mut s = played(radiant, true);
                let cannon = s.unit(P1, 3).expect("the Cannon").id;
                s.expect_stats(cannon.as_str(), json!({ "attack": attack }));
                assert!(is_piece(&s, &cannon), "radiant {radiant}");
            }
        });
    }

    #[test]
    fn r767000_the_script_before_8853_embiggens_a_radiant_one_to_8_attack() {
        crate::under_kept(CANNON, script_before_8853(), || {
            for (radiant, attack) in [(false, 3), (true, 8)] {
                let mut s = played(radiant, true);
                let cannon = s.unit(P1, 3).expect("the Cannon").id;
                s.expect_stats(cannon.as_str(), json!({ "attack": attack }));
            }
        });
    }

    #[test]
    fn r1878001_r1852000_played_at_3_it_is_a_starship_piece_and_its_death_fuses_it_into_the_dormant_starship() {
        for radiant in [false, true] {
            let mut s = played(radiant, true);
            let cannon = s.unit(P1, 3).expect("the Cannon").id;
            assert!(is_piece(&s, &cannon), "radiant {radiant}");
            s.play(HIT_JOB, json!({ "targets": [{ "pick": "instance", "instanceId": cannon }] }));
            let ship = dormant_starship_of(s.state(), P1).expect("a Dormant Starship").clone();
            let pieces: Vec<String> = starship_pieces_of(&ship).into_iter().map(|piece| piece.def_id).collect();
            assert_eq!(pieces, vec![CANNON.to_string()], "radiant {radiant}");
        }
    }

    #[test]
    fn r1878001_played_at_2_it_is_no_piece() {
        for radiant in [false, true] {
            let mut s = played(radiant, false);
            let cannon = s.unit(P1, 3).expect("the Cannon").id;
            assert!(!is_piece(&s, &cannon), "radiant {radiant}");
            s.play(HIT_JOB, json!({ "targets": [{ "pick": "instance", "instanceId": cannon }] }));
            assert!(dormant_starship_of(s.state(), P1).is_none(), "radiant {radiant}");
        }
    }
}
