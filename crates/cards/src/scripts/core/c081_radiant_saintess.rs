//! #81 Radiant Saintess (SPEC §8.4 row 81; R22, R78, R177, R275, R276).
//! Death makes other friendly units Radiant (R74, §5.2; R23, §9.1, §10.4); the Radiant face's Reborn
//! (§6.1, §8) is catalog data.

use indexmap::IndexSet;
use jackioh_engine::effects::set_radiant;
use jackioh_engine::prelude::*;

pub const ID: &str = "core-081";

/// One `setRadiant` per unit by instance id: nobody chose them, so no `TargetSpec` (R81). `includeSelf`
/// is R22's ruling for the Cry; the ids are de-duplicated.
fn radiate_your_units(ctx: &EffectContext<'_>, include_self: bool) -> Vec<Effect> {
    let mut ids: Vec<String> = Vec::new();
    if include_self
        && let Some(self_) = &ctx.self_
    {
        ids.push(self_.id.clone());
    }
    ids.extend(active_units_of(ctx.state, ctx.controller).iter().map(|unit| unit.id.clone()));
    // R4154205: a Death another card triggers while she stands leaves her out of "your other Units"; one
    // she dies into finds her gone (R78).
    if !include_self && let Some(self_) = &ctx.self_ {
        ids.retain(|id| *id != self_.id);
    }
    ids.into_iter()
        .collect::<IndexSet<String>>()
        .into_iter()
        .map(|instance_id| set_radiant(json_as(json!({ "instanceId": instance_id }))))
        .collect()
}

/// R78: by Death she is in the graveyard, so "your OTHER units" is everyone left standing; the `false`
/// is that.
fn death(ctx: &mut EffectContext<'_>) -> Vec<Effect> {
    radiate_your_units(ctx, false)
}

/// R767000: through v0.6.6h a Death another card ran while she stood made her Radiant too (R4154205).
fn death_v0_6_6h(ctx: &mut EffectContext<'_>) -> Vec<Effect> {
    active_units_of(ctx.state, ctx.controller)
        .iter()
        .map(|unit| set_radiant(json_as(json!({ "instanceId": unit.id }))))
        .collect()
}

/// v0.5.2's Radiant face: the hand through `zoneCards`, card by card, no rng (§9.3); an already Radiant
/// card is still named, as `setRadiant` cues it (R177), hiding the hand's faces from the opponent.
fn radiate_your_hand(ctx: &EffectContext<'_>) -> Vec<Effect> {
    zone_cards(ctx.state, ctx.controller, OffFieldZone::Hand)
        .iter()
        .map(|card| set_radiant(json_as(json!({ "instanceId": card.id }))))
        .collect()
}

fn radiant_death_v0_5_2(ctx: &mut EffectContext<'_>) -> Vec<Effect> {
    let mut effects = death_v0_6_6h(ctx);
    effects.extend(radiate_your_hand(ctx));
    effects
}

pub fn script() -> CardScripts {
    let base = Script {
        death: Some(hook(death)),
        ..Script::default()
    };
    CardScripts {
        radiant: base.clone(),
        base,
    }
}

/// R767000: v0.5.3 to v0.6.6h (`death_v0_6_6h`).
pub fn script_v0_6_6h() -> CardScripts {
    let base = Script {
        death: Some(hook(death_v0_6_6h)),
        ..Script::default()
    };
    CardScripts {
        radiant: base.clone(),
        base,
    }
}

/// R767000: through v0.5.2 the Radiant Death radiated the hand too.
pub fn script_v0_5_2() -> CardScripts {
    CardScripts {
        base: Script {
            death: Some(hook(death_v0_6_6h)),
            ..Script::default()
        },
        radiant: Script {
            death: Some(hook(radiant_death_v0_5_2)),
            ..Script::default()
        },
    }
}

// #2179, R177. Her Cry is cut (§8); R64 and R83 are the engine's. #11 Tempo Timmy (empty script) shows a
// stat change as the face swapping in; #44 True Strike kills a 4/4 Saintess. Damage equal to health
// dies in the setup's own state check, firing her Death; setup records no events, so those assert state.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::def_ids;
    use jackioh_engine::testkit::*;

    use crate::scenario;

    const P1: PlayerId = PlayerId::P1;
    const P2: PlayerId = PlayerId::P2;

    const TIMMY: &str = "core-011";
    const SAINTESS: &str = "core-081";
    const TRUE_STRIKE: &str = "core-044";
    const STOCKPILE: &str = "core-005";
    const SPECIESIST: &str = "core-002";
    const FIENDER: &str = "core-092";

    fn expect_stats_or(s: &mut Scenario, card: Option<CardInstance>, fallback: &str, stats: Value) {
        match card {
            Some(card) => {
                s.expect_stats(&card, stats);
            }
            None => {
                s.expect_stats(fallback, stats);
            }
        }
    }

    fn strike_saintess(s: &mut Scenario) -> &mut Scenario {
        let saintess_id = match s.unit(P1, 1) {
            Some(saintess) if saintess.def_id == SAINTESS => saintess.id.clone(),
            _ => panic!("the Saintess should stand in p1's lane 1"),
        };
        s.play(TRUE_STRIKE, json!({ "targets": [{ "pick": "instance", "instanceId": saintess_id }] }))
    }

    /// R13: the Saintess in lane 1 and, in lane 2, a §3.2 Stack pile (Felinor Fiender over a dormant
    /// Tempo Timmy). Her Death reaches the pile's top only: a dormant card is not on the field (R13).
    fn expect_stack_spared(radiant_face: bool) {
        let mut s = scenario(json!({
            "seed": "saintess-stack",
            "p1": {
                "field": [{ "def": SAINTESS, "radiant": radiant_face }, TIMMY, { "def": FIENDER, "stack": true }],
                "hand": [TRUE_STRIKE, STOCKPILE]
            },
            "p2": { "hand": [STOCKPILE] }
        }));
        let buried = s.card(TIMMY).clone();
        let fiender = s.card(FIENDER).clone();
        assert_eq!(
            s.unit(P1, 2).map(|unit| unit.id.clone()),
            Some(fiender.id.clone()),
            "the Fiender is on top of lane 2"
        );

        strike_saintess(&mut s);

        assert!(s.card(&fiender).radiant, "the Fiender on top of the pile");
        assert_eq!(s.unit(P1, 2).map(|unit| unit.id.clone()), Some(fiender.id.clone()));
        s.expect_in_zone(&buried, "field");
        assert!(!s.card(&buried).radiant, "the Timmy dormant under it");
        assert_eq!(
            s.events()
                .iter()
                .filter(|event| matches!(event, GameEvent::RadiantSet { instance_id, .. } if *instance_id == buried.id))
                .count(),
            0
        );
    }

    mod n81_radiant_saintess_base {
        use super::*;

        #[test]
        fn s8_the_cry_is_gone_playing_her_radiates_nothing_herself_included() {
            let mut s = scenario(json!({
                "seed": "saintess",
                "p1": { "hand": [SAINTESS], "field": [TIMMY] },
                "p2": { "field": [TIMMY] }
            }));
            s.play(SAINTESS, json!({ "zone": 2 }));

            assert!(!s.card(SAINTESS).radiant);
            s.expect_stats(SAINTESS, json!({ "attack": 2, "health": 2, "maxHealth": 2 }));
            assert_eq!(s.unit(P1, 1).map(|unit| unit.radiant), Some(false));
            s.expect_events(json!(["cardPlayed", "summoned"]));
        }

        #[test]
        fn patch_v0_1_1_the_base_face_prints_no_keywords_reborn_included() {
            let mut s = scenario(json!({ "seed": "saintess", "p1": { "hand": [SAINTESS] } }));
            s.play(SAINTESS, json!({ "zone": 1 }));

            assert!(!s.card(SAINTESS).radiant);
            assert_eq!(keywords_of(s.state(), s.card(SAINTESS)), Vec::<Keyword>::new());
        }

        #[test]
        fn s8_your_units_is_yours_the_opponent_s_units_are_untouched() {
            let mut s = scenario(json!({
                "seed": "saintess",
                "p1": { "hand": [SAINTESS] },
                "p2": { "field": [TIMMY] }
            }));
            s.play(SAINTESS, json!({ "zone": 1 }));

            let enemy = s.unit(P2, 1);
            assert_eq!(enemy.as_ref().map(|unit| unit.radiant), Some(false));
            expect_stats_or(&mut s, enemy, SAINTESS, json!({ "attack": 3, "health": 3, "maxHealth": 3 }));
        }

        #[test]
        fn s8_units_a_backrow_card_of_yours_is_not_a_unit_and_stays_as_it_is() {
            crate::register_all();
            // #73 is a Field Spell: in the backrow, never radiated.
            let mut s = scenario(json!({
                "seed": "saintess",
                "p1": { "hand": [SAINTESS], "backrow": [{ "def": "core-073", "lane": 1 }] }
            }));
            s.play(SAINTESS, json!({ "zone": 1 }));

            assert_eq!(s.backrow(P1, 1).map(|card| card.radiant), Some(false));
        }

        #[test]
        fn death_radiates_the_units_still_standing_and_with_no_reborn_she_stays_in_the_graveyard() {
            crate::register_all();
            // 2/2 with 2 damage dies in setup's state check, running her Death hook (§4.5 step 3).
            let mut s = scenario(json!({
                "seed": "saintess",
                "p1": { "field": [{ "def": SAINTESS, "damage": 2 }, TIMMY] }
            }));

            assert_eq!(s.unit(P1, 2).map(|unit| unit.radiant), Some(true));
            let timmy = s.unit(P1, 2);
            expect_stats_or(&mut s, timmy, TIMMY, json!({ "attack": 6, "health": 6, "maxHealth": 6 }));
            s.expect_in_zone(SAINTESS, "graveyard");
            assert!(s.unit(P1, 1).is_none());
        }

        #[test]
        fn r78_death_does_not_include_herself_she_reaches_the_graveyard_non_radiant() {
            crate::register_all();
            // R78: she leaves the field before the Death hook runs.
            let s = scenario(json!({
                "seed": "saintess",
                "p1": { "field": [{ "def": SAINTESS, "damage": 2 }, TIMMY] }
            }));

            assert!(!s.card(SAINTESS).radiant);
            assert_eq!(
                def_ids(&s.pile(P1, "graveyard")),
                vec![SAINTESS.to_string()]
            );
        }

        #[test]
        fn patch_v0_1_1_played_base_she_dies_once_the_first_true_strike_puts_her_in_the_graveyard_for_good() {
            let mut s = scenario(json!({
                "seed": "saintess",
                "p1": { "hand": [SAINTESS, TRUE_STRIKE, TIMMY, STOCKPILE] }
            }));
            s.play(SAINTESS, json!({ "zone": 1 }));

            let saintess = s.card(SAINTESS).clone();
            s.expect_stats(&saintess, json!({ "attack": 2, "health": 2, "maxHealth": 2 }));
            s.play(TIMMY, json!({ "zone": 2 }));

            s.play(TRUE_STRIKE, json!({ "targets": [{ "pick": "instance", "instanceId": saintess.id }] }));

            s.expect_in_zone(&saintess, "graveyard");
            assert!(s.unit(P1, 1).is_none());
            assert_eq!(s.unit(P1, 2).map(|unit| unit.radiant), Some(true), "her Death radiates the board");
        }

        #[test]
        fn s8_the_base_death_reaches_the_board_only_the_hand_keeps_its_faces() {
            let mut s = scenario(json!({
                "seed": "saintess-base-hand",
                "p1": { "field": [SAINTESS, TIMMY], "hand": [TRUE_STRIKE, TIMMY, STOCKPILE] },
                "p2": { "hand": [STOCKPILE] }
            }));
            strike_saintess(&mut s);

            assert_eq!(s.unit(P1, 2).map(|unit| unit.radiant), Some(true), "the other unit");
            assert_eq!(s.hand(P1).iter().map(|card| card.radiant).collect::<Vec<_>>(), vec![false, false]);
        }

        #[test]
        fn r13_a_card_dormant_under_a_stack_is_not_one_of_your_units_death_turns_up_the_top_of_the_pile_only() {
            crate::register_all();
            expect_stack_spared(false);
        }
    }

    mod n81_radiant_saintess_radiant {
        use super::*;

        #[test]
        fn the_radiant_face_is_a_4_4_with_reborn_and_it_radiates_nothing_on_arrival_either() {
            let mut s = scenario(json!({
                "seed": "saintess",
                "p1": { "hand": [{ "def": SAINTESS, "radiant": true }, TIMMY], "field": [TIMMY] }
            }));
            s.play(SAINTESS, json!({ "zone": 2 }));

            s.expect_stats(SAINTESS, json!({ "attack": 4, "health": 4, "maxHealth": 4 }));
            assert_eq!(keywords_of(s.state(), s.card(SAINTESS)), vec![Keyword::Reborn]);
            assert_eq!(s.unit(P1, 1).map(|unit| unit.radiant), Some(false));
            assert_eq!(s.hand(P1).iter().map(|card| card.radiant).collect::<Vec<_>>(), vec![false]);
        }

        #[test]
        fn death_every_other_unit_becomes_radiant_the_hand_keeps_its_faces_and_reborn_brings_her_back() {
            let mut s = scenario(json!({
                "seed": "saintess-radiant-hand",
                "p1": {
                    "field": [{ "def": SAINTESS, "radiant": true }, TIMMY],
                    "hand": [TRUE_STRIKE, TIMMY, STOCKPILE, SPECIESIST]
                },
                "p2": { "field": [TIMMY], "hand": [STOCKPILE, SPECIESIST] }
            }));
            strike_saintess(&mut s);

            assert_eq!(s.unit(P1, 2).map(|unit| unit.radiant), Some(true));
            let timmy = s.unit(P1, 2);
            expect_stats_or(&mut s, timmy, TIMMY, json!({ "attack": 6, "health": 6, "maxHealth": 6 }));
            assert_eq!(def_ids(&s.hand(P1)), vec![TIMMY, STOCKPILE, SPECIESIST]);
            assert!(s.hand(P1).iter().all(|card| !card.radiant));
            assert_eq!(s.unit(P2, 1).map(|unit| unit.radiant), Some(false));
            assert!(!s.hand(P2).iter().any(|card| card.radiant));
            // Reborn brings her back at 1 health, still Radiant (§4.5 step 4).
            let back = s.unit(P1, 1).expect("the Reborn body");
            assert_eq!(back.def_id, SAINTESS);
            assert!(back.radiant);
            s.expect_stats(&back, json!({ "health": 1 }));
        }

        #[test]
        fn her_second_death_radiates_the_units_that_arrived_since() {
            let mut s = scenario(json!({
                "seed": "saintess-twice",
                "p1": {
                    "field": [{ "def": SAINTESS, "radiant": true }],
                    "hand": [TRUE_STRIKE, TIMMY, TRUE_STRIKE],
                    "mana": 6
                },
                "p2": { "hand": [STOCKPILE] }
            }));
            strike_saintess(&mut s);
            s.expect_in_zone(SAINTESS, "field");
            s.play(TIMMY, json!({ "zone": 2 }));
            assert_eq!(s.unit(P1, 2).map(|unit| unit.radiant), Some(false));
            strike_saintess(&mut s);
            s.expect_in_zone(SAINTESS, "graveyard");
            assert_eq!(s.unit(P1, 2).map(|unit| unit.radiant), Some(true));
        }
    }

    /// R767000: the script kept for v0.5.2 and before (Radiant Death radiated the hand too).
    /// R4154205: S #70 Z'Zoth summons her and runs her Death where she stands: she is left out of "your
    /// other Units" (Z'Zoth turns Radiant, she does not); under the v0.6.6h script (R767000) she does too.
    mod r4154205_a_death_run_while_she_stands {
        use super::*;

        const ZZOTH: &str = "stinkyscape-070"; // Z'Zoth

        fn radiant_after() -> (bool, bool) {
            let mut s = scenario(json!({
                "p1": { "hand": [ZZOTH, STOCKPILE], "graveyard": [SAINTESS] },
                "p2": { "hand": [STOCKPILE] },
            }));
            s.play(ZZOTH, json!({ "zone": 1 }));
            let saintess = s.unit_at(P1, 2);
            assert_eq!(saintess.def_id, SAINTESS, "she is summoned next to it");
            (s.unit_at(P1, 1).radiant, saintess.radiant)
        }

        #[test]
        fn r4154205_she_is_none_of_her_other_units() {
            assert_eq!(radiant_after(), (true, false));
        }

        #[test]
        fn r767000_the_script_kept_for_v0_6_6h_counts_her_too() {
            crate::under_kept(ID, script_v0_6_6h(), || assert_eq!(radiant_after(), (true, true)));
        }
    }

    mod n81_radiant_saintess_v0_5_2 {
        use super::*;

        #[test]
        fn r767000_r275_a_game_on_v0_5_2_radiates_every_other_unit_and_every_card_in_your_hand() {
            crate::under_kept(SAINTESS, script_v0_5_2(), || {
                let mut s = scenario(json!({
                    "seed": "saintess-radiant-hand",
                    "p1": {
                        "field": [{ "def": SAINTESS, "radiant": true }, TIMMY],
                        "hand": [TRUE_STRIKE, TIMMY, STOCKPILE, SPECIESIST]
                    },
                    "p2": { "field": [TIMMY], "hand": [STOCKPILE, SPECIESIST] }
                }));
                strike_saintess(&mut s);
                assert_eq!(s.unit(P1, 2).map(|unit| unit.radiant), Some(true));
                assert_eq!(def_ids(&s.hand(P1)), vec![TIMMY, STOCKPILE, SPECIESIST]);
                assert!(s.hand(P1).iter().all(|card| card.radiant));
                assert!(!s.hand(P2).iter().any(|card| card.radiant));
            });
        }

        #[test]
        fn r767000_r177_the_opponent_s_view_does_not_learn_which_of_her_owner_s_hand_cards_were_base_face() {
            crate::under_kept(SAINTESS, script_v0_5_2(), || {
                // Two games differing only in the face p1's hand Timmy had; afterwards both hands are wholly
                // Radiant, and a cue only for changed cards would leak how many were Radiant before.
                let game = |timmy_radiant: bool| -> Scenario {
                    let mut s = scenario(json!({
                        "seed": "saintess-r177",
                        "p1": {
                            "field": [{ "def": SAINTESS, "radiant": true }],
                            "hand": [TRUE_STRIKE, { "def": TIMMY, "radiant": timmy_radiant }, STOCKPILE],
                            "library": [SPECIESIST]
                        },
                        "p2": { "hand": [STOCKPILE], "library": [SPECIESIST] }
                    }));
                    strike_saintess(&mut s);
                    s
                };
                let was_base = game(false);
                let was_radiant = game(true);

                for s in [&was_base, &was_radiant] {
                    assert!(s.hand(P1).iter().all(|card| card.radiant));
                    let cues = s
                        .view(P2)
                        .events
                        .iter()
                        .filter(|event| event.event_type() == GameEventType::RadiantSet)
                        .count();
                    assert_eq!(cues, 2);
                }
                assert_eq!(was_radiant.view(P2), was_base.view(P2));
            });
        }
    }
}
