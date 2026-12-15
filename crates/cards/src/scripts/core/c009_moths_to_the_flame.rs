//! #9 Moths to the Flame (SPEC §8.1).
//! The Radiant face's Armor 1 is printed (§10.4) and its text unchanged (§8), so both faces run one hook.
//! §8.1's forced attacks are R53, all in `combat::force_attacks_on`, reached through the thin wrapper
//! `forced_attacks_on` so R53 stays in one place; `start_turn` fires it for the controller alone, before
//! their draw (§2.2, R68). Each spends its attacker's exertion (R7167000). Armor (§4.4 step 2) and Pierce are
//! the layer's.

use jackioh_engine::effects::forced_attacks_on;
use jackioh_engine::prelude::*;

pub const ID: &str = "core-009";

/// Both faces (R53).
fn moths() -> Script {
    Script {
        start_of_turn: Some(hook(|_ctx| {
            vec![forced_attacks_on(json_as(json!({ "target": { "of": "self" }, "attackers": "enemy" })))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    let base = moths();
    let radiant = moths();
    CardScripts { base, radiant }
}

// `start_turn()` is the controller's own, so it is the whole trigger. #7 and #12 have Cry text only,
// which never fires when placed or forced to attack; the stand-ins keep #2's and #13's old stats. Sick
// units are unreachable (an enemy unit is a turn old at its opponent's start of turn); `force_attack`
// skips §4.2 steps 1-3, so a Defense Position unit is forced all the same.
#[cfg(test)]
mod tests {
    use crate::testing::*;

    const LIBRARY: [&str; 3] = ["core-011", "core-011", "core-011"];
    const SPECIESIST: &str = "stand-in (2) 4/1 R8/2";
    const SHREDDER: &str = "stand-in (3) 6/8 R12/16";

    /// One `attackDeclared` event.
    #[derive(Clone, Debug, PartialEq)]
    struct Declared {
        attacker_id: String,
        target_id: String,
        forced: bool,
    }

    fn attacks(s: &Scenario) -> Vec<Declared> {
        s.last_events()
            .iter()
            .filter_map(|event| match event {
                GameEvent::AttackDeclared {
                    attacker_id,
                    target_id,
                    forced,
                                ..
                } => Some(Declared {
                    attacker_id: attacker_id.clone(),
                    target_id: target_id.clone(),
                    forced: *forced,
                }),
                _ => None,
            })
            .collect()
    }

    mod n9_moths_to_the_flame_s8_1_row_9 {
        use super::*;

        #[test]
        fn r53_every_enemy_unit_attacks_it_in_lane_order_each_its_own_combat_and_it_strikes_back() {
            let mut s = scenario(json!({
                "seed": "core-009-base",
                "p1": { "field": ["core-009"], "library": LIBRARY },
                // Lane order: 1/1, then 3/4, then 4/1 (§4.2, R53).
                "p2": { "field": ["core-007", "core-012", SPECIESIST] }
            }));
            let scarab = s.card("core-007").clone();
            let felinors = s.card("core-012").clone();
            let speciesist = s.card(SPECIESIST).clone();

            s.start_turn();

            let declared = attacks(&s);
            assert_eq!(
                declared.iter().map(|event| event.attacker_id.clone()).collect::<Vec<_>>(),
                vec![scarab.id.clone(), felinors.id.clone(), speciesist.id.clone()]
            );
            assert_eq!(declared.iter().map(|event| event.forced).collect::<Vec<_>>(), vec![true, true, true]);
            let moths = s.card("core-009").id.clone();
            assert_eq!(
                declared.iter().map(|event| event.target_id.clone()).collect::<Vec<_>>(),
                vec![moths.clone(), moths.clone(), moths.clone()]
            );

            // 1 + 3 + 4 landed on a 1/14.
            s.expect_stats("core-009", json!({ "attack": 1, "health": 6, "maxHealth": 14 }));
            // Its 1 strike-back kills the 1-health attackers.
            s.expect_in_zone(&scarab, "graveyard");
            s.expect_stats(&felinors, json!({ "health": 3, "maxHealth": 4 }));
            s.expect_in_zone(&speciesist, "graveyard");
        }

        #[test]
        fn r7167000_r53_the_forced_attacks_spend_exertion_and_ignore_position_and_the_validator() {
            let mut s = scenario(json!({
                "seed": "core-009-exertion",
                "p1": { "field": ["core-009"], "library": LIBRARY },
                // A Defense Position unit cannot legally attack (§4.2 step 1); Moths' Pierce goes through its Armor 1.
                "p2": { "field": [{ "def": "core-012", "position": "DEF" }] }
            }));
            let felinors = s.card("core-012").clone();

            s.start_turn();

            assert_eq!(
                attacks(&s).iter().map(|event| event.attacker_id.clone()).collect::<Vec<_>>(),
                vec![felinors.id.clone()]
            );
            s.expect_stats("core-009", json!({ "health": 11, "maxHealth": 14 }));
            // Pierce ignores the position's Armor 1 (§4.4 step 2, R63).
            s.expect_stats(&felinors, json!({ "health": 3, "maxHealth": 4 }));
            // R7167000: the forced attack spent its exertion, on Moths' controller's turn.
            assert_eq!(
                s.card(&felinors).exertion,
                Exertion {
                    attacked: true,
                    ..Exertion::default()
                }
            );
            assert_eq!(s.card(&felinors).position, Some(Position::Def));
        }

        #[test]
        fn r53_the_run_stops_once_moths_has_left_the_field() {
            let mut s = scenario(json!({
                "seed": "core-009-stops",
                "p1": { "field": ["core-009"], "library": LIBRARY },
                // 8 then 6 kills a 1/14 in two combats, so lane 3 never attacks. The 4/1 is set to 8/1; the Shredder
                // stand-in is a 6/8.
                "p2": { "field": [{ "def": SPECIESIST, "statsOverride": { "attack": 8, "health": 1 } }, SHREDDER, "core-007"] }
            }));
            let moths = s.card("core-009").clone();
            let speciesist = s.card(SPECIESIST).clone();
            let shredder = s.card(SHREDDER).clone();
            let scarab = s.card("core-007").clone();

            s.start_turn();

            assert_eq!(
                attacks(&s).iter().map(|event| event.attacker_id.clone()).collect::<Vec<_>>(),
                vec![speciesist.id.clone(), shredder.id.clone()]
            );
            s.expect_in_zone(&moths, "graveyard");
            // Each forced attack is its own combat and state check: the 8/1 died to its strike-back before the 6/8
            // attacked.
            s.expect_in_zone(&speciesist, "graveyard");
            s.expect_stats(&shredder, json!({ "health": 7, "maxHealth": 8 }));
            s.expect_in_zone(&scarab, "field");
            s.expect_stats(&scarab, json!({ "health": 1, "maxHealth": 1 }));
            assert_eq!(s.card(&scarab).exertion, Exertion::default());
        }

        #[test]
        fn r53_radiant_armor_1_reduces_each_hit_and_the_radiant_body_is_a_2_28() {
            let mut s = scenario(json!({
                "seed": "core-009-radiant",
                "p1": { "field": [{ "def": "core-009", "radiant": true }], "library": LIBRARY },
                "p2": { "field": ["core-012", SPECIESIST] }
            }));
            let felinors = s.card("core-012").clone();
            let speciesist = s.card(SPECIESIST).clone();

            s.start_turn();

            // 3 and 4 attack, each reduced by 1: 2 + 3 = 5, not 7 - 1 (§4.4 step 2).
            s.expect_stats("core-009", json!({ "attack": 2, "health": 23, "maxHealth": 28 }));
            s.expect_stats(&felinors, json!({ "health": 2, "maxHealth": 4 }));
            s.expect_in_zone(&speciesist, "graveyard");
        }
    }
}
