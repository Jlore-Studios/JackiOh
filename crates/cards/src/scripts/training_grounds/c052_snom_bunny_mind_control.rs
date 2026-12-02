//! SPEC §8.11 Training Grounds #52 Legacy: Snom Bunny Mind Control (R1420, R2194000, R2195003, R2511000, R2511001, R767000).
//! The Legacy card of Core #49 (§8.2, §8 Conventions): a copy of its code at the foundation's commit, not a
//! re-export, so a Core patch does not move it (R2195003). Both faces steal an enemy Unit with Overload. The
//! target is DECLARED at play time in `targets` (R81, R90): the enemy's Units only, and only the top card of a
//! Stack pile (R13). Placement is §6.3 Steal and R15; control is field-only (R12), so the steal moves
//! `controller` only (R78 is about leaving). The loss is `next_turn_mana` on the caster (R1848004), paid
//! whatever the steal does (R3996101): both effects run in one list, so a steal with no free zone (R15), which
//! destroys the Unit (R4205000), still costs the mana. With no enemy Unit the Spell fizzles whole and nothing
//! is lost.
//! Kept for replays (R767000): `script_v0_6_5b` and `script_v0_6_4c` set the stolen Unit to 2/2 (4/4) and
//! steal any enemy permanent on the Radiant face (R3139002); `script_v0_5_11o` is the earlier Unit-only steal,
//! whose Radiant clause is `set_radiant` by instance id (R74, §5.2), so the steal moving the card cannot make
//! it miss; damage and buffs stay, no Cry re-fires (R22).

use jackioh_engine::prelude::*;

pub const ID: &str = "traininggrounds-052";

/// Through v0.6.5b: the stolen Unit's set Attack and Health (§6.3 Set stats, R2198000).
const SET_TO_V0_6_5B: i32 = 2;
/// Through v0.6.4c.
const SET_TO_V0_6_4C: i32 = 4;

/// The enemy's Units only.
fn enemy_unit() -> Vec<TargetDecl> {
    vec![TargetDecl::target(1, 1, json!({ "side": "enemy", "of": ["unit"] }))]
}

/// R3139002: §6.3's permanent of the enemy's; a face-down Trap is offered by its id alone.
fn enemy_permanent() -> Vec<TargetDecl> {
    vec![TargetDecl::target(1, 1, json!({ "side": "enemy", "of": ["unit", "backrow"] }))]
}

fn steal_chosen() -> Effect {
    steal(json_as(json!({ "target": { "of": "chosen" } })))
}

/// R1848004, R3996101.
fn steal_and_lose() -> Script {
    Script {
        targets: enemy_unit(),
        cry: Some(hook(|ctx| {
            vec![
                steal_chosen(),
                next_turn_mana(json_as(json!({ "amount": -param(&*ctx, "loss") }))),
            ]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: steal_and_lose(),
        radiant: steal_and_lose(),
    }
}

/// The base face sets the stolen Unit to `set_to`/`set_to`; the Radiant face steals any enemy permanent.
fn mind_control(set_to: i32) -> CardScripts {
    CardScripts {
        base: Script {
            targets: enemy_unit(),
            cry: Some(hook(move |_ctx| {
                vec![
                    steal_chosen(),
                    set_stats(json_as(json!({ "target": { "of": "chosen" }, "attack": set_to, "health": set_to }))),
                ]
            })),
            ..Script::default()
        },
        radiant: Script {
            targets: enemy_permanent(),
            cry: Some(hook(|_ctx| vec![steal_chosen()])),
            ..Script::default()
        },
    }
}

/// R767000: after v0.6.4c through v0.6.5b (sets 2/2); `KEPT_SCRIPTS` folds those replays under it.
pub fn script_v0_6_5b() -> CardScripts {
    mind_control(SET_TO_V0_6_5B)
}

/// R767000: v0.5.12 to v0.6.4c (sets 4/4); `KEPT_SCRIPTS` folds those replays under it.
pub fn script_v0_6_4c() -> CardScripts {
    mind_control(SET_TO_V0_6_4C)
}

/// R767000: v0.5.11r and before (Unit-only steal; Radiant made it Radiant); `KEPT_SCRIPTS` folds those replays under it.
pub fn script_v0_5_11o() -> CardScripts {
    CardScripts {
        base: Script {
            targets: enemy_unit(),
            cry: Some(hook(|_ctx| vec![steal_chosen()])),
            ..Script::default()
        },
        radiant: Script {
            targets: enemy_unit(),
            cry: Some(hook(|_ctx| {
                vec![steal_chosen(), set_radiant(json_as(json!({ "target": { "of": "chosen" } })))]
            })),
            ..Script::default()
        },
    }
}


// TG #52 (§8.11, R15, R12, R22, R74, §6.3, R1848004, R3996101).
#[cfg(test)]
mod tests {
    use super::{script_v0_5_11o, script_v0_6_4c, script_v0_6_5b};
    use jackioh_engine::testkit::*;

    use crate::{filler, scenario};

    const MIND_CONTROL: &str = "traininggrounds-052";
    const SEVEN_SEVEN: &str = "core-025";
    const POINTMASTER: &str = "core-020";
    const DUELIST: &str = "core-045";
    const TIMMY: &str = "core-011";
    const VANILLA: &str = "core-008";
    const TOKEN_MAKER: &str = "core-015";
    const SHEEPISH: &str = "core-041";
    const WEAPONS: &str = "core-014";

    const P1: PlayerId = PlayerId::P1;

    /// The target lists of every `play` `legal_actions` offers p1 for this card (R81).
    fn offered(state: &GameState, card: &CardInstance) -> Vec<Vec<String>> {
        plays_in(state, P1, &card.id)
            .into_iter()
            .filter_map(|action| match action {
                ActionBody::Play { targets, .. } => Some(pick::instance_ids(&targets.unwrap_or_default())),
                _ => None,
            })
            .collect()
    }

    fn mind_control(radiant: bool) -> Value {
        json!({ "def": MIND_CONTROL, "radiant": radiant })
    }

    fn radiant_mind_control() -> Value {
        mind_control(true)
    }

    /// What p1's next refresh is changed by (§6.3 Mana, R1848004).
    fn next_refresh(g: &Scenario) -> i32 {
        g.state().players[P1].mana.next_turn_mod
    }

    fn loss(radiant: bool) -> i32 {
        if radiant { 1 } else { 2 }
    }

    mod n49_snom_bunny_mind_control {
        use super::*;

        #[test]
        fn r15_base_the_stolen_unit_lands_in_the_same_lane_when_that_zone_is_free() {
            let mut g = scenario(json!({
                "p1": { "hand": [MIND_CONTROL] },
                "p2": { "field": [{ "def": SEVEN_SEVEN, "lane": 3 }] },
            }));
            let prey = g.unit(PlayerId::P2, 3).expect("setup: p2 should hold the 7/7 in lane 3").clone();

            g.play(MIND_CONTROL, json!({ "targets": [{ "pick": "instance", "instanceId": prey.id }] }));

            assert_eq!(g.unit(PlayerId::P1, 3).map(|u| u.id.clone()), Some(prey.id.clone()));
            assert!(g.unit(PlayerId::P2, 3).is_none());
            // R12: control is a field-only notion; ownership never moves.
            assert_eq!(g.card(&prey).controller, PlayerId::P1);
            assert_eq!(g.card(&prey).owner, PlayerId::P2);
            g.expect_events(json!(["cardPlayed", "controlChanged", "enteredGraveyard"]));
            // Costs (3) out of the harness's 4.
            g.expect_mana(PlayerId::P1, 1);
        }

        /// The stolen Unit keeps its stats, damage included, on both faces.
        #[test]
        fn the_stolen_unit_keeps_its_stats_on_both_faces() {
            for radiant in [false, true] {
                let mut g = scenario(json!({
                    "p1": { "hand": [mind_control(radiant)] },
                    "p2": { "field": [{ "def": DUELIST, "lane": 2, "damage": 2 }] },
                }));
                let prey = g.unit(PlayerId::P2, 2).expect("setup: p2 should hold Deft Duelist").clone();
                g.expect_stats(&prey, json!({ "attack": 4, "maxHealth": 3, "health": 1 }));

                g.play(MIND_CONTROL, json!({ "targets": [{ "pick": "instance", "instanceId": prey.id }] }));

                assert_eq!(g.unit(PlayerId::P1, 2).map(|u| u.id.clone()), Some(prey.id.clone()));
                g.expect_stats(&prey, json!({ "attack": 4, "maxHealth": 3, "health": 1 }));
                assert!(!g.card(&prey).radiant, "radiant {radiant}");
                assert!(!g.events().iter().any(|event| event.event_type().as_str() == "radiantSet"));
            }
        }

        /// R1848004: Overload is the caster's next refresh, a badge until then; the refresh after is whole.
        #[test]
        fn r3996101_next_turn_its_caster_has_2_mana_less_and_1_on_the_radiant_face() {
            for radiant in [false, true] {
                let mut g = scenario(json!({
                    "p1": { "hand": [mind_control(radiant), "core-005"], "library": filler(4) },
                    "p2": { "hand": ["core-005"], "field": [{ "def": VANILLA, "lane": 1 }], "library": filler(4) },
                }));
                let prey = g.unit(PlayerId::P2, 1).expect("setup: p2's Vanilla").clone();
                g.play(MIND_CONTROL, json!({ "targets": [{ "pick": "instance", "instanceId": prey.id }] }));
                assert_eq!(next_refresh(&g), -loss(radiant), "radiant {radiant}");
                g.end_turn().end_turn();
                assert_eq!(g.state().active, P1);
                let mana = g.state().players[P1].mana;
                assert_eq!(mana.current, mana.max - loss(radiant), "radiant {radiant}");
                assert_eq!(next_refresh(&g), 0);
                g.end_turn().end_turn();
                let mana = g.state().players[P1].mana;
                assert_eq!(mana.current, mana.max, "one turn only");
            }
        }

        #[test]
        fn r15_base_the_first_free_zone_of_the_row_when_the_same_lane_is_taken() {
            let mut g = scenario(json!({
                "p1": { "hand": [MIND_CONTROL], "field": [{ "def": VANILLA, "lane": 3 }] },
                "p2": { "field": [{ "def": SEVEN_SEVEN, "lane": 3 }] },
            }));
            let prey = g.unit(PlayerId::P2, 3).expect("setup: p2 should hold the 7/7 in lane 3").clone();

            g.play(MIND_CONTROL, json!({ "targets": [{ "pick": "instance", "instanceId": prey.id }] }));

            // Lane 3 occupied: `first_free_zone` takes lane 1.
            assert_eq!(g.unit(PlayerId::P1, 1).map(|u| u.id.clone()), Some(prey.id.clone()));
            assert_eq!(g.unit(PlayerId::P1, 3).map(|u| u.def_id.clone()), Some(VANILLA.to_string()));
            assert!(g.unit(PlayerId::P2, 3).is_none());
        }

        /// R3996101, R4205000: a full row destroys the card, and the mana is lost all the same.
        #[test]
        fn r15_r3996101_r4205000_a_full_row_destroys_the_card_and_the_mana_is_still_lost() {
            let mut g = scenario(json!({
                "p1": {
                    "hand": [MIND_CONTROL],
                    "field": [
                        { "def": SEVEN_SEVEN, "lane": 1 },
                        { "def": POINTMASTER, "lane": 2 },
                        { "def": DUELIST, "lane": 3 },
                        { "def": TIMMY, "lane": 4 },
                        { "def": VANILLA, "lane": 5 },
                    ],
                },
                "p2": { "field": [{ "def": TOKEN_MAKER, "lane": 3 }] },
            }));
            let prey = g.unit(PlayerId::P2, 3).expect("setup: p2 should hold the target").clone();

            g.play(MIND_CONTROL, json!({ "targets": [{ "pick": "instance", "instanceId": prey.id }] }));

            assert_eq!(g.unit(PlayerId::P2, 3), None);
            g.expect_in_zone(&prey, "graveyard");
            assert!(g.events().iter().any(
                |event| matches!(event, GameEvent::Destroyed { instance_id, .. } if *instance_id == prey.id)
            ));
            g.expect_in_zone(MIND_CONTROL, "graveyard");
            assert!(!g.events().iter().any(|event| event.event_type().as_str() == "controlChanged"));
            assert_eq!(next_refresh(&g), -2);
        }

        /// Both faces offer an enemy Unit only.
        #[test]
        fn units_only_neither_face_offers_an_enemy_field_spell_or_trap() {
            for radiant in [false, true] {
                let mut g = scenario(json!({
                    "p1": { "hand": [mind_control(radiant)] },
                    "p2": {
                        "field": [{ "def": VANILLA, "lane": 2 }],
                        "backrow": [{ "def": WEAPONS, "lane": 1 }, { "def": SHEEPISH, "lane": 3 }],
                    },
                }));
                let vanilla = g.unit(PlayerId::P2, 2).expect("setup: p2's Vanilla").clone();
                let weapons = g.backrow(PlayerId::P2, 1).expect("setup: p2's Weapons").clone();
                let card = g.card(MIND_CONTROL).clone();

                assert_eq!(offered(g.state(), &card), vec![vec![vanilla.id.clone()]], "radiant {radiant}");
                // Named anyway, the Field Spell is refused (R90).
                let named = json!({ "targets": [{ "pick": "instance", "instanceId": weapons.id }] });
                g.expect_refused_with(|g| g.play(MIND_CONTROL, named.clone()), "not a legal target");
                assert_eq!(g.card(&weapons).controller, PlayerId::P2);
            }
        }

        #[test]
        fn r2195003_the_snapshot_keeps_no_v0_3_7b_script_a_face_down_enemy_trap_is_never_on_offer() {
            let g = scenario(json!({
                "p1": { "hand": [MIND_CONTROL] },
                "p2": { "field": [VANILLA], "backrow": [{ "def": SHEEPISH, "lane": 2 }] },
            }));
            let vanilla = g.card(VANILLA).clone();
            let card = g.card(MIND_CONTROL).clone();
            assert_eq!(offered(g.state(), &card), vec![vec![vanilla.id.clone()]]);
        }

        /// §8's Conventions, R3996101: no enemy Unit, no offer; the Spell fizzles whole, counts as played, no mana lost.
        #[test]
        fn s8_r3996101_an_enemy_board_with_no_unit_offers_nothing_and_the_spell_fizzles_whole_losing_no_mana() {
            for radiant in [false, true] {
                let mut g = scenario(json!({
                    "p1": { "hand": [mind_control(radiant)] },
                    "p2": { "backrow": [{ "def": WEAPONS, "lane": 1 }, { "def": SHEEPISH, "lane": 2 }] },
                }));
                let weapons = g.backrow(PlayerId::P2, 1).expect("setup: p2's Weapons").clone();

                g.play(MIND_CONTROL, json!({}));

                g.expect_in_zone(MIND_CONTROL, "graveyard");
                assert_eq!(g.card(&weapons).controller, PlayerId::P2);
                assert!(!g.events().iter().any(|event| event.event_type().as_str() == "controlChanged"));
                assert_eq!(next_refresh(&g), 0, "radiant {radiant}");
            }
        }

        #[test]
        fn s6_3_radiant_a_card_that_is_already_radiant_is_stolen_and_left_alone() {
            let mut g = scenario(json!({
                "p1": { "hand": [radiant_mind_control()] },
                "p2": { "field": [{ "def": DUELIST, "lane": 4, "radiant": true }] },
            }));
            let prey = g.unit(PlayerId::P2, 4).expect("setup: p2 should hold a radiant Deft Duelist").clone();

            g.play(MIND_CONTROL, json!({ "targets": [{ "pick": "instance", "instanceId": prey.id }] }));

            assert_eq!(g.unit(PlayerId::P1, 4).map(|u| u.id.clone()), Some(prey.id.clone()));
            assert!(g.card(&prey).radiant);
            // §6.3: Make Radiant on a Radiant card emits nothing.
            assert_eq!(
                g.events().iter().filter(|event| event.event_type().as_str() == "radiantSet").count(),
                0
            );
        }

        #[test]
        fn r81_both_faces_declare_one_enemy_unit() {
            crate::register_all();
            let def = crate::card_def(super::super::ID);
            assert_eq!(def.id, MIND_CONTROL);
            assert_eq!(serde_json::to_value(def.type_).unwrap(), json!("Spell"));
            assert_eq!(serde_json::to_value(def.cost).unwrap(), json!(3));
            let scripts = super::super::script();
            for face in [&scripts.base, &scripts.radiant] {
                assert_eq!(
                    serde_json::to_value(&face.targets).unwrap(),
                    json!([{ "kind": "target", "min": 1, "max": 1, "filter": { "side": "enemy", "of": ["unit"] } }])
                );
                assert!(face.modes.is_empty());
            }
        }
    }

    /// R767000, R3139002: after v0.6.4c through v0.6.5b the base face set 2/2 and the Radiant face stole any enemy permanent, a face-down Trap by id alone (R177); no mana.
    #[test]
    fn r767000_r3139002_the_script_kept_for_v0_6_5b_sets_a_unit_to_2_2_and_its_radiant_face_steals_any_enemy_permanent() {
        crate::under_kept(super::ID, script_v0_6_5b(), || {
            let mut g = scenario(json!({
                "p1": { "hand": [MIND_CONTROL] },
                "p2": { "field": [{ "def": SEVEN_SEVEN, "lane": 3 }] },
            }));
            let prey = g.unit(PlayerId::P2, 3).expect("setup: the 7/7").clone();
            g.play(MIND_CONTROL, json!({ "targets": [{ "pick": "instance", "instanceId": prey.id }] }));
            assert_eq!(g.card(&prey).controller, PlayerId::P1);
            g.expect_stats(&prey, json!({ "attack": 2, "maxHealth": 2, "health": 2 }));
            assert_eq!(next_refresh(&g), 0);

            let board = || {
                json!({
                    "p1": { "hand": [radiant_mind_control()] },
                    "p2": {
                        "field": [{ "def": DUELIST, "lane": 2, "damage": 2 }],
                        "backrow": [{ "def": WEAPONS, "lane": 1, "faceUp": true }, { "def": SHEEPISH, "lane": 3, "faceUp": false }],
                    },
                })
            };
            let g = scenario(board());
            let card = g.card(MIND_CONTROL).clone();
            let mut want: Vec<String> = [DUELIST, WEAPONS, SHEEPISH].iter().map(|def| g.card(*def).id.clone()).collect();
            let mut offers: Vec<String> = offered(g.state(), &card).into_iter().flatten().collect();
            want.sort();
            offers.sort();
            assert_eq!(offers, want);
            for def in [DUELIST, WEAPONS, SHEEPISH] {
                let mut g = scenario(board());
                let prey = g.card(def).clone();
                g.play(MIND_CONTROL, json!({ "targets": [{ "pick": "instance", "instanceId": prey.id }] }));
                assert_eq!(g.card(&prey).controller, PlayerId::P1, "{def}");
                assert_eq!(g.card(&prey).owner, PlayerId::P2, "{def}");
                assert!(!g.card(&prey).radiant, "{def}");
                assert_eq!(next_refresh(&g), 0, "{def}");
            }
            let duelist = {
                let mut g = scenario(board());
                let prey = g.card(DUELIST).clone();
                g.play(MIND_CONTROL, json!({ "targets": [{ "pick": "instance", "instanceId": prey.id }] }));
                g.stats(&prey)
            };
            assert_eq!((duelist.attack, duelist.max_health), (4, 3));
        });
    }

    /// R767000: v0.5.12 through v0.6.4c set 4/4.
    #[test]
    fn r767000_the_script_kept_for_v0_6_4c_sets_the_stolen_unit_to_4_4() {
        crate::under_kept(super::ID, script_v0_6_4c(), || {
            let mut g = scenario(json!({
                "p1": { "hand": [MIND_CONTROL] },
                "p2": { "field": [{ "def": SEVEN_SEVEN, "lane": 3 }] },
            }));
            let prey = g.unit(PlayerId::P2, 3).expect("setup: the 7/7").clone();
            g.play(MIND_CONTROL, json!({ "targets": [{ "pick": "instance", "instanceId": prey.id }] }));
            assert_eq!(g.card(&prey).controller, PlayerId::P1);
            g.expect_stats(&prey, json!({ "attack": 4, "maxHealth": 4, "health": 4 }));
        });
    }

    /// R767000: through v0.5.11r a Unit-only steal on both faces, the Radiant face making it Radiant.
    #[test]
    fn r767000_the_script_kept_for_v0_5_11o_steals_a_unit_and_the_radiant_face_makes_it_radiant() {
        crate::under_kept(super::ID, script_v0_5_11o(), || {
            let mut g = scenario(json!({
                "p1": { "hand": [MIND_CONTROL] },
                "p2": { "field": [{ "def": SEVEN_SEVEN, "lane": 3 }], "backrow": [{ "def": WEAPONS, "lane": 1 }] },
            }));
            let prey = g.unit(PlayerId::P2, 3).expect("setup: the 7/7").clone();
            let card = g.card(MIND_CONTROL).clone();
            assert_eq!(offered(g.state(), &card), vec![vec![prey.id.clone()]]);
            g.play(MIND_CONTROL, json!({ "targets": [{ "pick": "instance", "instanceId": prey.id }] }));
            assert_eq!(g.card(&prey).controller, PlayerId::P1);
            assert!(!g.card(&prey).radiant);
            g.expect_stats(&prey, json!({ "attack": 7, "maxHealth": 7 }));

            let mut g = scenario(json!({
                "p1": { "hand": [radiant_mind_control()] },
                "p2": { "field": [{ "def": DUELIST, "lane": 2, "damage": 2 }], "backrow": [{ "def": WEAPONS, "lane": 1 }] },
            }));
            let prey = g.unit(PlayerId::P2, 2).expect("setup: Deft Duelist").clone();
            let card = g.card(MIND_CONTROL).clone();
            assert_eq!(offered(g.state(), &card), vec![vec![prey.id.clone()]]);
            g.play(MIND_CONTROL, json!({ "targets": [{ "pick": "instance", "instanceId": prey.id }] }));
            assert!(g.card(&prey).radiant);
            g.expect_stats(&prey, json!({ "attack": 8, "maxHealth": 6, "health": 4 }));
        });
    }

    /// R2195003: frozen against Core #49's later patches: mana next turn, and the Radiant face no longer makes it Radiant.
    #[test]
    fn r2195003_the_legacy_card_is_its_own_copy_and_no_longer_plays_as_core_049() {
        crate::register_all();
        let game = |id: &str, radiant: bool| {
            let mut g = scenario(json!({
                "p1": { "hand": [{ "def": id, "radiant": radiant }], "mana": 6 },
                "p2": { "field": [{ "def": SEVEN_SEVEN, "lane": 3 }] },
            }));
            let prey = g.unit(PlayerId::P2, 3).expect("setup: the 7/7").clone();
            g.play(id, json!({ "targets": [{ "pick": "instance", "instanceId": prey.id }] }));
            (g.card(&prey).radiant, next_refresh(&g))
        };
        assert_eq!(game(MIND_CONTROL, false), (false, -2));
        assert_eq!(game("core-049", false), (false, 0));
        assert_eq!(game(MIND_CONTROL, true), (false, -1));
        assert_eq!(game("core-049", true), (true, 0));
    }
}
