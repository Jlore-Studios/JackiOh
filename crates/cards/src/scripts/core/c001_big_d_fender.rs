//! SPEC §8.1 #1 Big D-fender.
//! An aura keyed on `position == DEF` (§10.4 layer 5); the Radiant face changes only its number (§8). 0
//! attack, so R7 stops it attacking. Armor sums across sources: the aura's on top of Defense Position's (§4.1).

use jackioh_engine::prelude::*;

pub const ID: &str = "core-001";

/// Read off the instance on every read, never stored; n is the declared `armor` (R386).
fn defense_armor_aura() -> AuraHook {
    aura_hook(|args: HookArgs<'_>| {
        let n = param(&args, "armor");
        let controller = args.self_.controller;
        let state = args.state;
        vec![AuraEntry {
            applies: Box::new(move |unit: &CardInstance| {
                unit.controller == controller
                    // R1081000: a Unit standing in the backrow is one of "your units".
                    && in_units_row_or_standing(state, unit)
                    && unit.position.unwrap_or(Position::Atk) == Position::Def
            }),
            mod_: StatMod {
                keywords: Some(vec![Keyword::Armor { n }]),
                ..StatMod::default()
            },
        }]
    })
}

pub fn script() -> CardScripts {
    let base = Script {
        aura: Some(defense_armor_aura()),
        ..Script::default()
    };
    // The same aura: the Radiant face declares its own `armor`.
    let radiant = base.clone();
    CardScripts { base, radiant }
}

// Armor shows only in damage (§4.4 step 2): #25 (Armor 7) attacks #19 (Taunt, §4.2 step 3).
#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::*;

    use crate::scenario;

    mod n1_big_d_fender {
        use super::*;

        #[test]
        fn a_defense_position_ally_takes_3_less_1_from_the_position_s4_1_and_2_from_the_aura() {
            scenario(json!({
                "active": "p2",
                "p1": { "field": ["core-001", { "def": "core-019", "position": "DEF" }] },
                "p2": { "field": ["core-025"] }
            }))
            .attack("core-025", "core-019")
            .expect_stats("core-019", json!({ "health": 5, "maxHealth": 9 }));
        }

        #[test]
        fn an_attack_position_ally_is_unaffected() {
            scenario(json!({
                "active": "p2",
                "p1": { "field": ["core-001", "core-019"] },
                "p2": { "field": ["core-025"] }
            }))
            .attack("core-025", "core-019")
            .expect_stats("core-019", json!({ "health": 2, "maxHealth": 9 }));
        }

        #[test]
        fn radiant_gives_4_armor_instead_so_a_defense_position_ally_takes_5_less() {
            scenario(json!({
                "active": "p2",
                "p1": {
                    "field": [{ "def": "core-001", "radiant": true }, { "def": "core-019", "position": "DEF" }]
                },
                "p2": { "field": ["core-025"] }
            }))
            .attack("core-025", "core-019")
            .expect_stats("core-019", json!({ "health": 7, "maxHealth": 9 }));
        }

        #[test]
        fn r7_never_attacks_a_0_attack_unit_cannot_declare_an_attack_on_a_unit_or_the_hero() {
            let mut s = scenario(json!({
                "p1": { "field": ["core-001", "core-019"] },
                "p2": { "field": ["core-025"] }
            }));
            s.expect_refused(|s| s.attack("core-001", "hero"));
            s.expect_refused(|s| s.attack("core-001", "core-025"));
            s.expect_stats("core-025", json!({ "health": 7 }));
        }

        #[test]
        fn the_aura_is_your_units_an_enemy_unit_in_defense_position_gets_nothing() {
            scenario(json!({
                "p1": { "field": ["core-001", "core-019"] },
                "p2": { "field": [{ "def": "core-025", "position": "DEF" }] }
            }))
            .attack("core-019", "core-025")
            // 9 attack − (7 printed Armor + 1 Defense Position) = 1; an aura reaching across would make 0.
            .expect_stats("core-025", json!({ "health": 6, "maxHealth": 7 }));
        }

        #[test]
        fn r386_an_upgrade_moves_the_armor_to_3_and_a_degrade_to_1_and_the_aura_gives_that() {
            for (upgrade, armor, health) in [(true, 3, 6), (false, 1, 4)] {
                let mut s = scenario(json!({
                    "active": "p2",
                    "p1": { "field": ["core-001", { "def": "core-019", "position": "DEF" }] },
                    "p2": { "field": ["core-025"] }
                }));
                let moved = if upgrade {
                    crate::upgrade_number(&mut s, "core-001", "armor")
                } else {
                    crate::degrade_number(&mut s, "core-001", "armor")
                };
                assert_eq!(moved, armor);
                // 7 attack − (1 Defense Position + `armor`).
                s.attack("core-025", "core-019").expect_stats("core-019", json!({ "health": health }));
            }
        }
    }

    #[test]
    fn r1081000_a_defense_position_unit_standing_in_the_backrow_takes_the_armor() {
        let mut s = scenario(json!({
            "active": "p2",
            "p1": { "field": ["core-001", "core-019"] },
            "p2": { "field": ["core-025"] }
        }));
        let menace = s.card("core-019").id.clone();
        crate::stand_in_backrow(&mut s, &menace, 1);
        s.card_mut(menace.as_str()).position = Some(Position::Def);
        s.attack("core-025", menace.as_str())
            .expect_stats(menace.as_str(), json!({ "health": 5, "maxHealth": 9 }));
    }
}
