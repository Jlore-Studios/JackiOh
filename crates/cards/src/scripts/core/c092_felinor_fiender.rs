//! #92 Felinor Fiender (SPEC §8.4, §3.2, §5, §7, §10.4 layer 2, R13, R39, R362, BUILD M4-T4 row 92).
//! Both faces print Stack alone, so §10.4 layer 1 grants it. The stats are §10.4 LAYER 2
//! (`Script.setStat`): each Felinor is read with `statsWithBuffs` (layers 1-4, before auras), since
//! `unitView` is layer 5 and calls this hook. Layer 2 ADDS the hook's value, floored at 0 (R116), so
//! it returns the sum alone (R39, R362 doubles it); R115 skips it on a Vanilla'd card. R13: cards
//! under a Stack count (§3.2).
//! Fiender is excluded by id: Fuse unions tags (R77), R131 says a fused Fiender never counts itself.

use jackioh_engine::prelude::*;

pub const ID: &str = "core-092";

const FELINOR: Tag = Tag::Felinor;

/// "All your Felinors, including ones under a Stack" (R13, §3.2); nothing here writes (CLAUDE.md rule 5).
fn felinors_of(state: &GameState, self_: &CardInstance) -> Vec<CardInstance> {
    let mut mine: Vec<CardInstance> = active_units_of(state, self_.controller).into_iter().cloned().collect();
    mine.extend(dormant_units_of(state, self_.controller).into_iter().cloned());
    mine.into_iter()
        // MD-B15, R923: a granted Felinor tag counts.
        .filter(|unit| unit.id != self_.id && tags_of(state, unit).contains(&FELINOR))
        .collect()
}

/// §10.4 layer 2: the sum of the Felinors' layer-4 stats alone, which layer 2 adds to the printed face.
fn set_stat_times(multiple: i32) -> SetStatHook {
    read_hook(move |args| {
        let mut attack = 0;
        let mut max_health = 0;
        for felinor in felinors_of(args.state, args.self_) {
            let stats = stats_with_buffs(args.state, &felinor);
            attack += stats.attack;
            max_health += stats.max_health;
        }

        // R39's "never below printed" is the floor at 0.
        SetStat {
            attack: Some(attack.max(0) * multiple),
            max_health: Some(max_health.max(0) * multiple),
        }
    })
}

const BASE_MULTIPLE: i32 = 1;
const RADIANT_MULTIPLE: i32 = 2;

pub fn script() -> CardScripts {
    CardScripts {
        base: Script {
            set_stat: Some(set_stat_times(BASE_MULTIPLE)),
            ..Script::default()
        },
        radiant: Script {
            set_stat: Some(set_stat_times(RADIANT_MULTIPLE)),
            ..Script::default()
        },
    }
}

// #92 (SPEC §8 row 92, §3.2, §10.4 layer 2; R13, R39, R92, R362; BUILD M4-T4 row 92).
// R39's floor is per sum; a NEGATIVE total is unreachable, as only a layer-5 aura subtracts and
// layer 2 reads layer 4. A second Fiender is tagged `Human` and contributes nothing.
#[cfg(test)]
mod tests {
    use super::*;
    use jackioh_engine::testkit::*;

    use crate::scenario;

    const P1: PlayerId = PlayerId::P1;

    const FIENDER: &str = "core-092";
    /// #43 Big Felinor: its Cry never fires from a `field` setup (R1).
    const BIG_FELINOR: &str = "core-043";
    const FELINOR_TOKEN: &str = "core-t-felinor";
    const SPIKEY_PILLOW: &str = "core-065-1";
    const TRUE_STRIKE: &str = "core-044";

    fn keyword_kinds(s: &Scenario, card: &str) -> Vec<String> {
        s.stats(card).keywords.iter().map(|keyword| keyword.kind().to_string()).collect()
    }

    fn pile_in_lane_1(s: &Scenario) -> Vec<CardInstance> {
        s.state().players[P1].units.first().cloned().flatten().unwrap_or_default()
    }

    // base

    mod n92_felinor_fiender_base {
        use super::*;

        #[test]
        fn r39_with_no_felinors_it_is_exactly_its_printed_5_7_the_never_below_printed_floor() {
            let mut s = scenario(json!({
                "seed": "core-092-alone",
                "p1": { "field": [FIENDER], "hand": ["core-005"] },
                "p2": { "hand": ["core-005"] },
            }));

            s.expect_stats(FIENDER, json!({ "attack": 5, "maxHealth": 7, "health": 7 }));
            assert_eq!(crate::card_def(FIENDER).base.attack, Some(5));
        }

        #[test]
        fn r39_printed_plus_one_big_felinor_s_3_10_is_8_17() {
            let mut s = scenario(json!({
                "seed": "core-092-one-felinor",
                "p1": { "field": [FIENDER, BIG_FELINOR], "hand": ["core-005"] },
                "p2": { "hand": ["core-005"] },
            }));

            s.expect_stats(FIENDER, json!({ "attack": 8, "maxHealth": 17, "health": 17 }));
            s.expect_stats(BIG_FELINOR, json!({ "attack": 3, "maxHealth": 10 }));
        }

        #[test]
        fn r39_the_sum_is_over_all_your_felinors_3_10_plus_1_1_makes_it_9_18() {
            let mut s = scenario(json!({
                "seed": "core-092-two-felinors",
                "p1": { "field": [FIENDER, BIG_FELINOR, FELINOR_TOKEN], "hand": ["core-005"] },
                "p2": { "hand": ["core-005"] },
            }));

            s.expect_stats(FIENDER, json!({ "attack": 9, "maxHealth": 18 }));
        }

        #[test]
        fn r923_a_granted_felinor_counts() {
            let mut s = scenario(json!({
                "seed": "core-092-granted",
                "p1": { "field": [FIENDER, "core-008"], "hand": ["core-005"] },
                "p2": { "hand": ["core-005"] },
            }));
            s.expect_stats(FIENDER, json!({ "attack": 5, "maxHealth": 7, "health": 7 }));
            let vanilla = s.unit(P1, 2).expect("the Vanilla");
            find_instance_mut(s.state_mut(), &vanilla.id).expect("the unit").granted_tags =
                Some(vec![Tag::Felinor]);
            s.expect_stats(FIENDER, json!({ "attack": 9, "maxHealth": 11, "health": 11 }));
        }

        #[test]
        fn your_felinors_the_enemy_s_felinors_are_not_counted() {
            let mut s = scenario(json!({
                "seed": "core-092-enemy-felinors",
                "p1": { "field": [FIENDER], "hand": ["core-005"] },
                "p2": { "field": [BIG_FELINOR, FELINOR_TOKEN], "hand": ["core-005"] },
            }));

            s.expect_stats(FIENDER, json!({ "attack": 5, "maxHealth": 7 }));
        }

        #[test]
        fn s8_tags_it_human_so_a_second_fiender_adds_nothing_to_either_of_them() {
            let mut s = scenario(json!({
                "seed": "core-092-two-fienders",
                "p1": { "field": [FIENDER, FIENDER], "hand": ["core-005"] },
                "p2": { "hand": ["core-005"] },
            }));
            let first = s.unit(P1, 1);
            let second = s.unit(P1, 2);

            assert!(crate::card_def(FIENDER).tags.contains(&Tag::Human));
            assert!(!crate::card_def(FIENDER).tags.contains(&Tag::Felinor));
            assert!(first.is_some());
            assert!(second.is_some());
            if let Some(first) = &first {
                s.expect_stats(first, json!({ "attack": 5, "maxHealth": 7 }));
            }
            if let Some(second) = &second {
                s.expect_stats(second, json!({ "attack": 5, "maxHealth": 7 }));
            }
        }

        #[test]
        fn s10_4_layer_4_is_max_health_so_a_damaged_felinor_contributes_its_full_10() {
            let mut s = scenario(json!({
                "seed": "core-092-damaged-felinor",
                "p1": { "field": [FIENDER, { "def": BIG_FELINOR, "damage": 7 }], "hand": ["core-005"] },
                "p2": { "hand": ["core-005"] },
            }));

            s.expect_stats(BIG_FELINOR, json!({ "health": 3, "maxHealth": 10 }));
            s.expect_stats(FIENDER, json!({ "attack": 8, "maxHealth": 17, "health": 17 }));
        }

        #[test]
        fn s10_4_layer_2_reads_each_felinor_s_layer_4_stats_before_auras() {
            crate::register_all();
            // Layer 2 must still add the 3 (5 + 3 − 2 = 6), where summing `unitView` would read 4.
            let mut s = scenario(json!({
                "seed": "core-092-aura-layers",
                "p1": { "field": [FIENDER, BIG_FELINOR, SPIKEY_PILLOW], "hand": ["core-005"] },
                "p2": { "hand": ["core-005"] },
            }));

            s.expect_stats(BIG_FELINOR, json!({ "attack": 1, "maxHealth": 10 }));
            s.expect_stats(FIENDER, json!({ "attack": 6, "maxHealth": 17 }));
        }

        #[test]
        fn the_set_stat_layer_is_recomputed_continuously_a_felinor_leaving_drops_the_bonus_at_once() {
            let mut s = scenario(json!({
                "seed": "core-092-recompute",
                "p1": { "field": [FIENDER, FELINOR_TOKEN], "hand": [TRUE_STRIKE, "core-005"] },
                "p2": { "hand": ["core-005"] },
            }));
            let token = s.unit(P1, 2);
            assert_eq!(token.as_ref().map(|card| card.def_id.as_str()), Some(FELINOR_TOKEN));
            s.expect_stats(FIENDER, json!({ "attack": 6, "maxHealth": 8 }));

            // A unit token that dies ceases to exist (R11).
            let token_id = token.as_ref().map(|card| card.id.clone()).unwrap_or_default();
            s.play(TRUE_STRIKE, json!({ "targets": [{ "pick": "instance", "instanceId": token_id }] }));

            if let Some(token) = &token {
                s.expect_in_zone(token, "gone");
            }
            s.expect_stats(FIENDER, json!({ "attack": 5, "maxHealth": 7 }));
        }

        #[test]
        fn the_bonus_follows_a_felinor_arriving_mid_turn_too() {
            let mut s = scenario(json!({
                "seed": "core-092-arrival",
                "p1": { "field": [FIENDER], "hand": [FELINOR_TOKEN, "core-005"] },
                "p2": { "hand": ["core-005"] },
            }));
            s.expect_stats(FIENDER, json!({ "attack": 5, "maxHealth": 7 }));

            s.play(FELINOR_TOKEN, json!({}));

            s.expect_stats(FIENDER, json!({ "attack": 6, "maxHealth": 8 }));
        }
    }

    // §3.2 Stack — the dormancy rule this card exists for (R13, R92)

    mod n92_felinor_fiender_s3_2_stack {
        use super::*;

        #[test]
        fn s3_2_stack_it_plays_onto_an_occupied_unit_zone_and_becomes_the_top_of_the_pile() {
            let mut s = scenario(json!({
                "seed": "core-092-stack-play",
                "p1": { "field": [BIG_FELINOR], "hand": [FIENDER, "core-005"] },
                "p2": { "hand": ["core-005"] },
            }));

            s.play(FIENDER, json!({ "zone": 1 }));

            let pile: Vec<String> = pile_in_lane_1(&s).iter().map(|card| card.def_id.clone()).collect();
            assert_eq!(pile, vec![FIENDER.to_string(), BIG_FELINOR.to_string()]);
            assert_eq!(s.unit(P1, 1).map(|card| card.def_id), Some(FIENDER.to_string()));
        }

        #[test]
        fn r13_a_felinor_dormant_under_the_stack_still_counts_the_one_dormancy_exception() {
            let mut s = scenario(json!({
                "seed": "core-092-stack-count",
                "p1": { "field": [BIG_FELINOR], "hand": [FIENDER, "core-005"] },
                "p2": { "hand": ["core-005"] },
            }));

            s.play(FIENDER, json!({ "zone": 1 }));

            s.expect_stats(FIENDER, json!({ "attack": 8, "maxHealth": 17 }));
        }

        /// R1081000: a Felinor that stood in a backrow zone lies dormant there under a Flying Stack card,
        /// and counts as one dormant in a unit zone does.
        #[test]
        fn r1081000_a_felinor_dormant_beneath_a_backrow_pile_still_counts() {
            let mut s = scenario(json!({
                "seed": "core-092-backrow-pile",
                "p1": { "field": [BIG_FELINOR], "hand": [FIENDER, "core-005"] },
                "p2": { "hand": ["core-005"] },
            }));
            let felinor = s.card(BIG_FELINOR).id.clone();
            crate::stand_in_backrow(&mut s, &felinor, 2);
            let fiender = s.card(FIENDER).id.clone();
            crate::give_flying(&mut s, &fiender);

            s.play(FIENDER, json!({ "row": "backrow", "zone": 2 }));

            assert_eq!(s.backrow(P1, 2).map(|card| card.id), Some(fiender));
            s.expect_stats(FIENDER, json!({ "attack": 8, "maxHealth": 17 }));
        }

        #[test]
        fn r92_the_dormant_card_under_the_stack_has_no_position_and_cannot_be_switched() {
            let mut s = scenario(json!({
                "seed": "core-092-stack-position",
                "p1": { "field": [BIG_FELINOR], "hand": [FIENDER, "core-005"] },
                "p2": { "hand": ["core-005"] },
            }));

            s.play(FIENDER, json!({ "zone": 1 }));
            let dormant = pile_in_lane_1(&s).get(1).cloned();
            assert_eq!(dormant.as_ref().map(|card| card.def_id.as_str()), Some(BIG_FELINOR));

            let dormant_id = dormant.map(|card| card.id).unwrap_or_default();
            s.expect_refused_with(|s| s.switch_position(dormant_id.as_str()), "not on the field");
            s.switch_position(FIENDER);
            assert_eq!(s.stats(FIENDER).position, Position::Def);
        }

        #[test]
        fn r13_the_card_beneath_is_dormant_still_on_the_field_keeping_its_damage_and_not_acting() {
            let mut s = scenario(json!({
                "seed": "core-092-stack-dormant",
                "p1": { "field": [{ "def": BIG_FELINOR, "damage": 4 }], "hand": [FIENDER, "core-005"] },
                "p2": { "hand": ["core-005"] },
            }));
            let felinor = s.unit(P1, 1);

            s.play(FIENDER, json!({ "zone": 1 }));

            // The Fiender's own health is its own: the dormant card's 4 damage stays on the dormant card.
            s.expect_stats(FIENDER, json!({ "attack": 8, "maxHealth": 17, "health": 17 }));
            let dormant = pile_in_lane_1(&s).get(1).cloned();
            assert_eq!(dormant.as_ref().map(|card| card.id.clone()), felinor.map(|card| card.id));
            assert_eq!(dormant.as_ref().map(|card| card.damage), Some(4));
            assert_eq!(s.unit(P1, 1).map(|card| card.def_id), Some(FIENDER.to_string()));
            if let Some(dormant) = &dormant {
                s.expect_in_zone(dormant, "field");
            }
        }
    }

    // radiant

    mod n92_felinor_fiender_radiant {
        use super::*;

        #[test]
        fn s8_radiant_prints_10_14_and_with_no_felinors_is_exactly_that_r39() {
            let mut s = scenario(json!({
                "seed": "core-092-radiant-alone",
                "p1": { "field": [{ "def": FIENDER, "radiant": true }], "hand": ["core-005"] },
                "p2": { "hand": ["core-005"] },
            }));

            s.expect_stats(FIENDER, json!({ "attack": 10, "maxHealth": 14, "health": 14 }));
        }

        #[test]
        fn r362_the_radiant_face_adds_twice_the_sum_10_14_2_3_10_1_1_is_18_36() {
            let mut s = scenario(json!({
                "seed": "core-092-radiant-sum",
                "p1": {
                    "field": [{ "def": FIENDER, "radiant": true }, BIG_FELINOR, FELINOR_TOKEN],
                    "hand": ["core-005"],
                },
                "p2": { "hand": ["core-005"] },
            }));

            s.expect_stats(FIENDER, json!({ "attack": 18, "maxHealth": 36 }));
        }

        #[test]
        fn patch_v0_1_1_the_radiant_keyword_list_is_stack_alone_so_a_played_radiant_fiender_cannot_attack_that_turn() {
            let mut s = scenario(json!({
                "seed": "core-092-radiant-keywords",
                "p1": { "field": [BIG_FELINOR], "hand": [{ "def": FIENDER, "radiant": true }, "core-005"] },
                "p2": { "hand": ["core-005"] },
            }));

            s.play(FIENDER, json!({ "zone": 2 }));
            assert_eq!(keyword_kinds(&s, FIENDER), vec!["Stack".to_string()]);
            s.expect_stats(FIENDER, json!({ "attack": 16, "maxHealth": 34 }));
            s.expect_refused(|s| s.attack(FIENDER, "hero"));
        }

        #[test]
        fn radiant_keeps_the_enemy_felinor_exclusion_too() {
            let mut s = scenario(json!({
                "seed": "core-092-radiant-enemy",
                "p1": { "field": [{ "def": FIENDER, "radiant": true }], "hand": ["core-005"] },
                "p2": { "field": [BIG_FELINOR], "hand": ["core-005"] },
            }));

            s.expect_stats(FIENDER, json!({ "attack": 10, "maxHealth": 14 }));
        }

        #[test]
        fn r13_r362_radiant_counts_dormant_felinors_twice_as_well() {
            let mut s = scenario(json!({
                "seed": "core-092-radiant-stack",
                "p1": { "field": [BIG_FELINOR], "hand": [{ "def": FIENDER, "radiant": true }, "core-005"] },
                "p2": { "hand": ["core-005"] },
            }));

            s.play(FIENDER, json!({ "zone": 1 }));

            s.expect_stats(FIENDER, json!({ "attack": 16, "maxHealth": 34 }));
        }
    }
}
