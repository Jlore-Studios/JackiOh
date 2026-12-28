//! #49 Snom Bunny Mind Control (SPEC §8.2; R3139002, R1563000, R2657002, R7203003,
//! R9994008).
//! The radiant face steals the same card, then sets its flag (§8 Conventions): `steal`'s `radiant`, on a
//! card the steal took only (R282); one with no room is destroyed where it stands (R4205000), made nothing.
//! "Card" is any enemy permanent (R3139002): a DECLARED play-time target (R81), validated by R90, only a
//! Stack pile's top on offer (R13), a face-down Trap by its id alone (R177). No enemy permanent fizzles and
//! the spell still counts as played. `script_v0_3_7b` (R767000) keeps the older
//! steal of any enemy permanent and `script_v0_5_11o` that of an enemy Unit only, both with no Float, for replays.
//! `script_before_9280` keeps "Float reduces cost" (§6.2, R1563000), the engine's `float_reduces_cost`, a
//! hand trigger (R464), never in the deck (R2657002).
//! Placement is §6.3 Steal and R15; no room destroys the card, past Indestructible (R4205000). Control is
//! field-only (R12): only `controller` moves; the rest stays (R78 is about leaving). `set_radiant` is the
//! flag alone (R74): no Cry re-fires (R22); it resolves by instance id, so the zone move cannot make it miss.

use jackioh_engine::prelude::*;

pub const ID: &str = "core-049";

fn enemy_unit() -> Vec<TargetDecl> {
    vec![TargetDecl::target(1, 1, json!({ "side": "enemy", "of": ["unit"] }))]
}

/// "An enemy card" (R3139002): both enemy rows are on offer (§6.3).
fn enemy_permanent() -> Vec<TargetDecl> {
    vec![TargetDecl::target(1, 1, json!({ "side": "enemy", "of": ["unit", "backrow"] }))]
}

/// R9994008: a Unit it takes has its stats set to the face's `stats`.
pub fn script() -> CardScripts {
    let steals = |radiant: bool| Script {
        targets: enemy_permanent(),
        cry: Some(hook(move |ctx| {
            vec![steal(json_as(json!({
                "target": { "of": "chosen" },
                "radiant": radiant,
                "stats": param(&*ctx, "stats"),
            })))]
        })),
        ..Script::default()
    };
    CardScripts { base: steals(false), radiant: steals(true) }
}

/// R767000: until issue #9994 it left the Unit's stats alone.
pub fn script_before_9994() -> CardScripts {
    scripts_with(enemy_permanent, false)
}

pub fn script_before_9280() -> CardScripts {
    scripts_with(enemy_permanent, true)
}

/// R767000: kept for replays through v0.3.7b: a steal of any enemy permanent, no Float.
pub fn script_v0_3_7b() -> CardScripts {
    scripts_with(enemy_permanent, false)
}

/// R767000: kept for replays through v0.5.11r: a steal of an enemy Unit, no Float.
pub fn script_v0_5_11o() -> CardScripts {
    scripts_with(enemy_unit, false)
}

/// `float`: whether "Float reduces cost" is printed, a hand trigger on both faces.
fn scripts_with(targets: fn() -> Vec<TargetDecl>, float: bool) -> CardScripts {
    let hand_triggers = || if float { vec![float_reduces_cost("snom-bunny-float-hand")] } else { vec![] };
    CardScripts {
        base: Script {
            targets: targets(),
            cry: Some(hook(|_ctx| vec![steal(json_as(json!({ "target": { "of": "chosen" } })))])),
            hand_triggers: hand_triggers(),
            ..Script::default()
        },
        radiant: Script {
            targets: targets(),
            cry: Some(hook(|_ctx| {
                vec![steal(json_as(json!({ "target": { "of": "chosen" }, "radiant": true })))]
            })),
            hand_triggers: hand_triggers(),
            ..Script::default()
        },
    }
}

// #49 Snom Bunny Mind Control (R15, R3139002).
#[cfg(test)]
mod tests {
    use super::{script_before_9280, script_before_9994, script_v0_3_7b, script_v0_5_11o};
    use crate::testing::*;

    const MIND_CONTROL: &str = "core-049";
    const SEVEN_SEVEN: &str = "core-025";
    const DUELIST: &str = "core-045";
    const VANILLA: &str = "core-008";
    const TOKEN_MAKER: &str = "core-015";
    const WEAPONS: &str = "core-014";

    const COST: i32 = 5;

    fn offered(state: &GameState, card: &CardInstance) -> Vec<Vec<String>> {
        plays_in(state, P1, &card.id)
            .into_iter()
            .filter_map(|action| match action {
                ActionBody::Play { targets, .. } => Some(pick::instance_ids(&targets.unwrap_or_default())),
                _ => None,
            })
            .collect()
    }

    /// The radiant face in hand, so the radiant text is the one that resolves (§5.2).
    fn radiant_mind_control() -> Value {
        json!(card_spec(MIND_CONTROL, true))
    }

    mod n49_snom_bunny_mind_control {
        use super::*;

        #[test]
        fn r9994008_the_stolen_unit_is_2_2_or_8_8_from_the_radiant_face_and_undamaged() {
            for (radiant, stats) in [(false, 2), (true, 8)] {
                let mut g = scenario(json!({
                    "p1": { "hand": [card_spec(MIND_CONTROL, radiant)], "mana": COST },
                    "p2": { "field": [{ "def": SEVEN_SEVEN, "lane": 2, "damage": 3 }] },
                }));
                let prey = g.unit(PlayerId::P2, 2).expect("setup: p2's 7/7").clone();
                g.play(MIND_CONTROL, json!({ "targets": [{ "pick": "instance", "instanceId": prey.id }] }));
                assert_eq!(g.card(&prey).controller, PlayerId::P1);
                assert_eq!(g.card(&prey).radiant, radiant);
                g.expect_stats(&prey, json!({ "attack": stats, "maxHealth": stats, "health": stats }));
            }
        }

        #[test]
        fn r15_base_the_stolen_unit_lands_in_the_same_lane_when_that_zone_is_free() {
            let mut g = scenario(json!({
                "p1": { "hand": [MIND_CONTROL], "mana": COST },
                "p2": { "field": [{ "def": SEVEN_SEVEN, "lane": 3 }] },
            }));
            let prey = g.unit(PlayerId::P2, 3).expect("setup: p2 should hold the 7/7 in lane 3").clone();

            g.play(MIND_CONTROL, json!({ "targets": [{ "pick": "instance", "instanceId": prey.id }] }));

            assert_eq!(g.unit(PlayerId::P1, 3).map(|u| u.id.clone()), Some(prey.id.clone()));
            assert!(g.unit(PlayerId::P2, 3).is_none());
            assert_eq!(g.card(&prey).controller, PlayerId::P1);
            assert_eq!(g.card(&prey).owner, PlayerId::P2);
            g.expect_events(json!(["cardPlayed", "controlChanged", "enteredGraveyard"]));
            g.expect_mana(PlayerId::P1, 0);
        }

        /// R3139002: "an enemy card" is any enemy permanent, on both faces, none of the caster's own.
        #[test]
        fn r3139002_every_enemy_permanent_is_on_offer_a_unit_a_field_spell_and_a_face_down_trap() {
            for radiant in [false, true] {
                let mut g = scenario(json!({
                    "p1": {
                        "hand": [card_spec(MIND_CONTROL, radiant)],
                        "field": [{ "def": SEVEN_SEVEN, "lane": 1 }],
                        "mana": COST,
                    },
                    "p2": {
                        "field": [{ "def": VANILLA, "lane": 2 }],
                        "backrow": [{ "def": WEAPONS, "lane": 1, "faceUp": true }, { "def": SHEEPISH, "lane": 3, "faceUp": false }],
                    },
                }));
                let card = g.card(MIND_CONTROL).clone();
                let mut want: Vec<String> = [VANILLA, WEAPONS, SHEEPISH].iter().map(|def| g.card(*def).id.clone()).collect();
                let mut offers: Vec<String> = offered(g.state(), &card).into_iter().flatten().collect();
                want.sort();
                offers.sort();
                assert_eq!(offers, want, "radiant {radiant}");

                let trap = g.card(SHEEPISH).clone();
                g.play(MIND_CONTROL, json!({ "targets": [{ "pick": "instance", "instanceId": trap.id }] }));
                assert_eq!(g.card(&trap).controller, PlayerId::P1, "radiant {radiant}");
                assert_eq!(g.card(&trap).owner, PlayerId::P2, "radiant {radiant}");
            }
        }

        #[test]
        fn r3139002_a_stolen_field_spell_is_the_casters_and_its_aura_follows_it() {
            let mut g = scenario(json!({
                "p1": { "hand": [MIND_CONTROL], "field": [{ "def": VANILLA, "lane": 1 }], "mana": COST },
                "p2": { "backrow": [{ "def": WEAPONS, "lane": 1 }], "field": [{ "def": SEVEN_SEVEN, "lane": 2 }] },
            }));
            let weapons = g.backrow(PlayerId::P2, 1).expect("setup: p2's Weapons").clone();
            let vanilla_before = g.stats(VANILLA).attack;
            let prey_before = g.stats(SEVEN_SEVEN).attack;
            assert!(prey_before > 7, "the enemy's Weapons arm the enemy's 7/7: {prey_before}");

            g.play(MIND_CONTROL, json!({ "targets": [{ "pick": "instance", "instanceId": weapons.id }] }));

            assert_eq!(g.card(&weapons).controller, PlayerId::P1);
            assert!(g.stats(VANILLA).attack > vanilla_before, "the stolen aura arms p1's Units now");
            assert_eq!(g.stats(SEVEN_SEVEN).attack, 7);
        }

        #[test]
        fn r767000_a_game_on_v0_3_7_folds_under_the_kept_script_a_face_down_enemy_trap_is_on_offer() {
            crate::register_all();
            let shipped = crate::shipped_catalog("v0.3.0c").expect("v0.3.0c is carried");
            jackioh_engine::with_shipped(Some(shipped), || {
                let mut g = scenario(json!({
                    "p1": { "hand": [MIND_CONTROL] },
                    "p2": { "backrow": [{ "def": SHEEPISH, "lane": 2 }] },
                }));
                let trap = g.backrow(PlayerId::P2, 2).expect("setup: p2's Sheepish").clone();
                let card = g.card(MIND_CONTROL).clone();
                assert_eq!(offered(g.state(), &card), vec![vec![trap.id.clone()]]);

                g.play(MIND_CONTROL, json!({ "targets": [{ "pick": "instance", "instanceId": trap.id }] }));

                assert_eq!(g.card(&trap).controller, PlayerId::P1);
            });
        }

        #[test]
        fn s8_an_enemy_board_with_no_permanent_offers_nothing_and_the_spell_fizzles() {
            let mut g = scenario(json!({
                "p1": { "hand": [MIND_CONTROL], "mana": COST },
                "p2": { "hand": [FILLER] },
            }));
            let card = g.card(MIND_CONTROL).clone();
            assert_eq!(offered(g.state(), &card), vec![Vec::<String>::new()]);

            g.play(MIND_CONTROL, json!({}));

            g.expect_in_zone(MIND_CONTROL, "graveyard");
            assert!(!g.events().iter().any(|event| event.event_type().as_str() == "controlChanged"));
        }

        #[test]
        fn r22_r74_radiant_the_stolen_card_becomes_radiant_keeping_its_damage() {
            crate::under_kept(MIND_CONTROL, script_before_9994(), || {
                let mut g = scenario(json!({
                    "p1": { "hand": [radiant_mind_control()], "mana": COST },
                    "p2": { "field": [{ "def": DUELIST, "lane": 2, "damage": 2 }] },
                }));
                let prey = g.unit(PlayerId::P2, 2).expect("setup: p2 should hold Deft Duelist").clone();
                g.expect_stats(&prey, json!({ "attack": 4, "maxHealth": 3, "health": 1 }));

                g.play(MIND_CONTROL, json!({ "targets": [{ "pick": "instance", "instanceId": prey.id }] }));

                assert_eq!(g.unit(PlayerId::P1, 2).map(|u| u.id.clone()), Some(prey.id.clone()));
                assert!(g.card(&prey).radiant);
                g.expect_stats(&prey, json!({ "attack": 8, "maxHealth": 6, "health": 4 }));
                assert_eq!(g.card(&prey).damage, 2);
                g.expect_events(json!(["controlChanged", "radiantSet"]));
            });
        }

        #[test]
        fn r22_radiant_the_flag_fires_no_cry_nothing_is_summoned_alongside_the_steal() {
            let mut g = scenario(json!({
                "p1": { "hand": [radiant_mind_control()], "mana": COST },
                "p2": { "field": [{ "def": TOKEN_MAKER, "lane": 1 }] },
            }));
            let prey = g.unit(PlayerId::P2, 1).expect("setup: p2 should hold Me and Mr Token").clone();

            g.play(MIND_CONTROL, json!({ "targets": [{ "pick": "instance", "instanceId": prey.id }] }));

            assert!(g.card(&prey).radiant);
            let mine: Vec<String> = [1, 2, 3, 4, 5]
                .into_iter()
                .filter_map(|lane| g.unit(PlayerId::P1, lane).map(|unit| unit.def_id.clone()))
                .collect();
            assert_eq!(mine, vec![prey.def_id.clone()]);
        }

        fn full_row(hand: Value, prey: Value) -> Scenario {
            scenario(json!({
                "p1": { "hand": [hand], "mana": COST, "field": [VANILLA, VANILLA, VANILLA, VANILLA, VANILLA] },
                "p2": { "field": [prey] },
            }))
        }

        /// R4205000: with no room the card is destroyed where it stands, past Indestructible (#66).
        #[test]
        fn r4205000_with_no_room_the_card_is_destroyed() {
            let mut g = full_row(json!(MIND_CONTROL), json!({ "def": ROCK, "lane": 3 }));
            let prey = g.unit(PlayerId::P2, 3).expect("setup: p2 should hold The Rock in lane 3").clone();

            g.play(MIND_CONTROL, json!({ "targets": [{ "pick": "instance", "instanceId": prey.id }] }));

            assert!(g.unit(PlayerId::P2, 3).is_none());
            g.expect_in_zone(&prey, "graveyard");
            assert!(g.pile(PlayerId::P2, "graveyard").iter().any(|card| card.id == prey.id));
            assert!(!g.events().iter().any(|event| event.event_type().as_str() == "controlChanged"));
            assert!(g.events().iter().any(|event| event.event_type().as_str() == "destroyed"));
        }

        /// R282, R4205000: the Radiant face makes Radiant only a card it took.
        #[test]
        fn r4205000_radiant_with_no_room_the_card_is_destroyed_not_made_radiant() {
            let mut g = full_row(radiant_mind_control(), json!({ "def": SEVEN_SEVEN, "lane": 3 }));
            let prey = g.unit(PlayerId::P2, 3).expect("setup: p2 should hold the 7/7 in lane 3").clone();

            g.play(MIND_CONTROL, json!({ "targets": [{ "pick": "instance", "instanceId": prey.id }] }));

            g.expect_in_zone(&prey, "graveyard");
            assert!(g.pile(PlayerId::P2, "graveyard").iter().any(|card| card.id == prey.id));
            assert!(!g.card(&prey).radiant);
            assert!(!g.events().iter().any(|event| event.event_type().as_str() == "radiantSet"));
        }

        #[test]
        fn r81_both_faces_declare_one_enemy_permanent_and_the_radiant_face_adds_the_flag() {
            crate::register_all();
            let def = crate::card_def(super::super::ID);
            assert_eq!(def.id, MIND_CONTROL);
            assert_eq!(serde_json::to_value(def.type_).unwrap(), json!("Spell"));
            assert_eq!(serde_json::to_value(def.cost).unwrap(), json!(COST));
            let scripts = super::super::script();
            for face in [&scripts.base, &scripts.radiant] {
                assert_eq!(
                    serde_json::to_value(&face.targets).unwrap(),
                    json!([{ "kind": "target", "min": 1, "max": 1, "filter": { "side": "enemy", "of": ["unit", "backrow"] } }])
                );
                assert!(face.modes.is_empty());
                assert!(face.hand_triggers.is_empty(), "#9280 took its Float");
            }
        }
    }

    mod float {
        use super::*;

        fn price_of(s: &Scenario, id: &str) -> i32 {
            jackioh_engine::mana::effective_cost(s.state(), s.card(id), jackioh_engine::mana::CostOptions::default())
        }

        fn floating(mana: i32, radiant: bool) -> (Scenario, String, String) {
            let s = scenario(json!({
                "p1": {
                    "hand": [card_spec(MIND_CONTROL, radiant), FILLER],
                    "library": [card_spec(MIND_CONTROL, radiant), FILLER, FILLER],
                    "mana": mana,
                },
                "p2": { "hand": [FILLER], "library": [FILLER, FILLER] },
            }));
            let hand = s.hand(P1).into_iter().find(|card| card.def_id == MIND_CONTROL).map(|card| card.id).unwrap_or_default();
            let deck = s.pile(P1, "library").into_iter().find(|card| card.def_id == MIND_CONTROL).map(|card| card.id).unwrap_or_default();
            (s, hand, deck)
        }

        /// R1563000, R2657002, R3139002, R767000: "Float reduces cost" works in the hand, not the deck, before #9280.
        #[test]
        fn r3139002_r1563000_a_float_lowers_its_cost_in_hand_never_in_the_deck() {
            crate::under_kept(MIND_CONTROL, script_before_9280(), || {
                for radiant in [false, true] {
                    let (mut s, hand, deck) = floating(3, radiant);
                    s.end_turn();
                    assert_eq!(s.card(hand.as_str()).cost_mod, -3, "radiant {radiant}");
                    assert_eq!(s.card(deck.as_str()).cost_mod, 0, "radiant {radiant}");
                    assert_eq!(price_of(&s, &hand), COST - 3, "radiant {radiant}");
                    assert_eq!(price_of(&s, &deck), COST, "radiant {radiant}");
                }
            });
        }

        #[test]
        fn r1563000_no_float_and_the_opponents_float_lower_nothing() {
            crate::under_kept(MIND_CONTROL, script_before_9280(), || {
                let (mut s, hand, _) = floating(0, false);
                s.end_turn();
                assert_eq!(s.card(hand.as_str()).cost_mod, 0);
                s.state_mut().players.p2.mana.current = 4;
                s.end_turn();
                assert_eq!(s.card(hand.as_str()).cost_mod, 0);
            });
        }

        #[test]
        fn r3139002_r7203003_at_5_it_cannot_be_played_on_4_mana_until_its_cost_is_lowered() {
            let mut s = scenario(json!({
                "p1": { "hand": [MIND_CONTROL, FILLER], "mana": 4 },
                "p2": { "field": [SEVEN_SEVEN] },
            }));
            let prey = s.card(SEVEN_SEVEN).clone();
            let named = json!({ "targets": [{ "pick": "instance", "instanceId": prey.id }] });
            s.expect_refused(|s| s.play(MIND_CONTROL, named.clone()));
            assert_eq!(s.card(&prey).controller, PlayerId::P2);

            s.card_mut(MIND_CONTROL).cost_mod = -1;
            s.play(MIND_CONTROL, named);
            assert_eq!(s.card(&prey).controller, PlayerId::P1);
        }
    }

    /// R767000: through v0.5.11r it cost (4), no Float, an enemy Unit only.
    #[test]
    fn r767000_the_script_kept_for_v0_5_11o_steals_a_unit_only_with_no_float() {
        assert!(script_v0_5_11o().base.hand_triggers.is_empty());
        assert!(script_v0_5_11o().radiant.hand_triggers.is_empty());
        crate::under_kept(MIND_CONTROL, script_v0_5_11o(), || {
            for radiant in [false, true] {
                let mut g = scenario(json!({
                    "p1": { "hand": [card_spec(MIND_CONTROL, radiant)], "mana": COST },
                    "p2": { "field": [{ "def": DUELIST, "lane": 2 }], "backrow": [{ "def": WEAPONS, "lane": 1 }] },
                }));
                let prey = g.unit(PlayerId::P2, 2).expect("setup: Deft Duelist").clone();
                let card = g.card(MIND_CONTROL).clone();
                assert_eq!(offered(g.state(), &card), vec![vec![prey.id.clone()]], "radiant {radiant}");
                g.play(MIND_CONTROL, json!({ "targets": [{ "pick": "instance", "instanceId": prey.id }] }));
                assert_eq!(g.card(&prey).controller, PlayerId::P1, "radiant {radiant}");
                assert_eq!(g.card(&prey).radiant, radiant, "radiant {radiant}");
            }
        });
    }

    /// R767000: v0.3.7b's steal of any permanent, no Float.
    #[test]
    fn r767000_the_script_kept_for_v0_3_7b_has_the_same_target_and_no_float() {
        let kept = script_v0_3_7b();
        let now = super::script();
        assert_eq!(
            serde_json::to_value(&kept.base.targets).unwrap(),
            serde_json::to_value(&now.base.targets).unwrap()
        );
        assert!(kept.base.hand_triggers.is_empty());
        assert!(kept.radiant.hand_triggers.is_empty());
    }
}
