//! C+ #50 Adaptive Growth (SPEC §8.7 row 50, §6.2, §10.4, R58, R70, R195, R386, R4453000, R5113000,
//! R767000, R6510007).
//! Cast on draw (§6.2, R58): the counts are read as it resolves (Units on top of their piles). Buffs are
//! permanent (§10.4 layer 4); −2/−2 lowers max health, so units at 0 die at the state check. Played from a
//! hand it does the same (R70). `conditionMet` (R195) is the same `fewer` the Cry branches on. R6510007:
//! since issue #6510 either branch also gives the opponent `oppMana` more mana next turn, a `nextTurnMana`
//! on the enemy as C+ #19.3 Mid Loser's; `script_before_6510` keeps the card without it (R767000).

use jackioh_engine::effects::buff_all_units;
use jackioh_engine::prelude::*;

pub const ID: &str = "classicplus-050";

fn fewer(state: &GameState, player: PlayerId) -> bool {
    active_units_of(state, player).len() < active_units_of(state, opponent_of(player)).len()
}

/// R6510007: the opponent's mana next turn, after either branch.
fn opp_mana(ctx: &EffectContext<'_>) -> Effect {
    next_turn_mana(json_as(
        json!({ "amount": param(ctx, "oppMana"), "player": "enemy" }),
    ))
}

fn growth(gift: bool) -> CardScripts {
    let condition_met: ConditionHook =
        condition_hook(|c| c.zone == ConditionZone::Hand && fewer(c.state, c.controller));
    let face = move |radiant: bool| Script {
        static_flags: Some(StaticFlags {
            cast_on_draw: Some(true),
            ..StaticFlags::default()
        }),
        cry: Some(hook(move |ctx| {
            let behind = fewer(&*ctx.state, ctx.controller);
            let (amount, side) = match (behind, radiant) {
                (true, false) => (-param(&*ctx, "debuff"), "both"),
                (true, true) => (-param(&*ctx, "debuff"), "enemy"),
                (false, false) => (param(&*ctx, "buff"), "both"),
                (false, true) => (param(&*ctx, "buff"), "self"),
            };
            let mut effects = vec![buff_all_units(json_as(
                json!({ "side": side, "attack": amount, "health": amount }),
            ))];
            effects.extend(gift.then(|| opp_mana(&*ctx)));
            effects
        })),
        condition_met: Some(condition_met.clone()),
        ..Script::default()
    };
    CardScripts {
        base: face(false),
        radiant: face(true),
    }
}

pub fn script() -> CardScripts {
    growth(true)
}

/// R767000: before issue #6510 it gave the opponent no mana; `KEPT_SCRIPTS` replays those games.
pub fn script_before_6510() -> CardScripts {
    growth(false)
}

// C+ #50 Adaptive Growth (SPEC §8.7 row 50, §5, R69).
#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const GROWTH: &str = "classicplus-050";

    fn unit_id(s: &Scenario, player: PlayerId, lane: i32) -> String {
        s.unit(player, lane).map(|card| card.id).unwrap_or_default()
    }

    fn drawn(radiant: bool, mine: Value, theirs: Value) -> Scenario {
        scenario(json!({
            "active": "p2",
            "turn": 10,
            "p1": { "field": mine, "hand": [FILLER], "library": [{ "def": GROWTH, "radiant": radiant }, FILLER, FILLER] },
            "p2": { "field": theirs, "hand": [FILLER], "library": [FILLER] },
        }))
    }

    fn held(radiant: bool, mine: Value, theirs: Value) -> Scenario {
        scenario(json!({
            "p1": { "field": mine, "hand": [{ "def": GROWTH, "radiant": radiant }, FILLER] },
            "p2": { "field": theirs, "hand": [FILLER] },
        }))
    }

    mod base {
        use super::*;

        #[test]
        fn r58_r70_drawn_it_is_cast_at_once_and_the_draw_goes_on_to_the_next_card() {
            let mut s = drawn(false, json!([VANILLA]), json!([VANILLA]));
            s.end_turn();
            s.expect_in_zone(GROWTH, "graveyard");
            let growth = s.card(GROWTH).id.clone();
            assert!(s.events().iter().any(
                |event| matches!(event, GameEvent::CardPlayed { instance_id, .. } if *instance_id == growth)
            ));
            assert_eq!(
                s.hand(PlayerId::P1)
                    .iter()
                    .filter(|card| card.def_id == FILLER)
                    .count(),
                2
            );
        }

        #[test]
        fn s10_4_fewer_units_than_the_opponent_every_unit_on_both_sides_gets_2_2_max_health_too() {
            let mut s = drawn(false, json!([VANILLA]), json!([VANILLA, VANILLA]));
            s.end_turn();
            let mine = unit_id(&s, PlayerId::P1, 1);
            s.expect_stats(&mine, json!({ "attack": 2, "health": 2, "maxHealth": 2 }));
            let theirs1 = unit_id(&s, PlayerId::P2, 1);
            s.expect_stats(&theirs1, json!({ "attack": 2, "health": 2, "maxHealth": 2 }));
            let theirs2 = unit_id(&s, PlayerId::P2, 2);
            s.expect_stats(&theirs2, json!({ "attack": 2, "health": 2, "maxHealth": 2 }));
        }

        #[test]
        fn s4_5_a_unit_brought_to_0_max_health_dies_at_the_state_check() {
            let mut s = drawn(
                false,
                json!([]),
                json!([{ "def": VANILLA, "statsOverride": { "attack": 2, "health": 2 } }]),
            );
            let token = unit_id(&s, PlayerId::P2, 1);
            s.end_turn();
            s.expect_in_zone(&token, "graveyard");
            assert!(s.events().iter().any(
                |event| matches!(event, GameEvent::Destroyed { instance_id, .. } if *instance_id == token)
            ));
        }

        /// R5113000: an Indestructible Unit is Immutable (R4353000), so the −2/−2 passes it by.
        #[test]
        fn r5113000_an_indestructible_unit_takes_none_of_it_and_stands() {
            let mut s = drawn(
                false,
                json!([]),
                json!([{ "def": ROCK, "statsOverride": { "attack": 10, "health": 2 } }]),
            );
            let rock = unit_id(&s, PlayerId::P2, 1);
            s.end_turn();
            s.expect_in_zone(&rock, "field");
            s.expect_stats(&rock, json!({ "attack": 10, "health": 2 }));
        }

        #[test]
        fn otherwise_every_unit_on_both_sides_gets_2_2_permanently() {
            let mut s = drawn(false, json!([VANILLA, VANILLA]), json!([VANILLA]));
            s.end_turn();
            let mine = unit_id(&s, PlayerId::P1, 1);
            s.expect_stats(&mine, json!({ "attack": 6, "health": 6 }));
            let theirs = unit_id(&s, PlayerId::P2, 1);
            s.expect_stats(&theirs, json!({ "attack": 6, "health": 6 }));
            s.end_turn().end_turn();
            let theirs = unit_id(&s, PlayerId::P2, 1);
            s.expect_stats(&theirs, json!({ "attack": 6, "health": 6 }));
        }

        #[test]
        fn equal_counts_take_the_second_branch_2_2_an_empty_board_included() {
            let mut s = drawn(false, json!([VANILLA]), json!([VANILLA]));
            s.end_turn();
            let mine = unit_id(&s, PlayerId::P1, 1);
            s.expect_stats(&mine, json!({ "attack": 6, "health": 6 }));

            let mut empty = drawn(false, json!([]), json!([]));
            empty.end_turn();
            assert!(
                !empty
                    .last_events()
                    .iter()
                    .any(|event| matches!(event, GameEvent::Buffed { .. }))
            );
            empty.expect_in_zone(GROWTH, "graveyard");
        }

        #[test]
        fn s3_2_the_counts_read_the_tops_of_the_piles_a_stack_pile_is_one_unit() {
            let mut s = drawn(
                false,
                json!([VANILLA, { "def": FIENDER, "stack": true }]),
                json!([VANILLA, VANILLA]),
            );
            let buried = s.state().players.p1.units[0]
                .as_ref()
                .and_then(|pile| pile.iter().find(|card| card.def_id == VANILLA))
                .map(|card| card.id.clone())
                .unwrap_or_else(|| panic!("no pile"));
            s.end_turn();
            let theirs = unit_id(&s, PlayerId::P2, 1);
            s.expect_stats(&theirs, json!({ "attack": 2, "health": 2 }));
            // The dormant card is not on the field for effects (R13): it keeps its 4/4.
            assert_eq!(s.card(&buried).buffs, AttackHealth { attack: 0, health: 0 });
        }

        #[test]
        fn s6_2_played_from_a_hand_it_does_the_same() {
            let mut fewer = held(false, json!([VANILLA]), json!([VANILLA, VANILLA]));
            fewer.play(GROWTH, json!({}));
            let mine = unit_id(&fewer, PlayerId::P1, 1);
            fewer.expect_stats(&mine, json!({ "attack": 2, "health": 2 }));

            let mut more = held(false, json!([VANILLA]), json!([]));
            more.play(GROWTH, json!({}));
            let mine = unit_id(&more, PlayerId::P1, 1);
            more.expect_stats(&mine, json!({ "attack": 6, "health": 6 }));
        }

        #[test]
        fn r386_an_upgrade_moves_both_numbers_3_3_and_3_3() {
            let mut up = held(false, json!([VANILLA]), json!([]));
            step_param(up.card_mut(GROWTH), "buff", 1);
            up.play(GROWTH, json!({}));
            let mine = unit_id(&up, PlayerId::P1, 1);
            up.expect_stats(&mine, json!({ "attack": 7, "health": 7 }));

            let mut down = held(false, json!([VANILLA]), json!([VANILLA, VANILLA]));
            step_param(down.card_mut(GROWTH), "debuff", 1);
            down.play(GROWTH, json!({}));
            let mine = unit_id(&down, PlayerId::P1, 1);
            down.expect_stats(&mine, json!({ "attack": 1, "health": 1 }));
        }

        #[test]
        fn r6510007_either_branch_gives_the_opponent_1_mana_next_turn() {
            let mut fewer = held(false, json!([VANILLA]), json!([VANILLA, VANILLA]));
            fewer.play(GROWTH, json!({}));
            assert_eq!(fewer.state().players.p2.mana.next_turn_mod, 1);
            assert_eq!(fewer.state().players.p1.mana.next_turn_mod, 0);

            let mut drawn = drawn(false, json!([VANILLA]), json!([]));
            drawn.end_turn();
            assert_eq!(drawn.state().players.p2.mana.next_turn_mod, 1, "cast on draw too");
        }

        #[test]
        fn r386_r6510007_opp_mana_reads_through_param() {
            let mut s = held(false, json!([VANILLA]), json!([]));
            set_param(s.card_mut(GROWTH), "oppMana", 2);
            s.play(GROWTH, json!({}));
            assert_eq!(s.state().players.p2.mana.next_turn_mod, 2);
        }

        #[test]
        fn r767000_r6510007_the_script_kept_before_6510_gives_no_mana() {
            crate::under_kept(GROWTH, script_before_6510(), || {
                let mut s = held(false, json!([VANILLA]), json!([]));
                s.play(GROWTH, json!({}));
                assert_eq!(s.state().players.p2.mana.next_turn_mod, 0);
                let mine = unit_id(&s, PlayerId::P1, 1);
                s.expect_stats(&mine, json!({ "attack": 6, "health": 6 }));
            });
        }

        #[test]
        fn r4453000_the_minus_2_minus_2_passes_an_immune_enemy_unit_by() {
            // §6.1: a Spell's "all Units" passes a Unit Immune to Spells by.
            let mut s = held(false, json!([VANILLA]), json!([VANILLA, VANILLA]));
            let warded = unit_id(&s, PlayerId::P2, 1);
            s.card_mut(warded.as_str())
                .granted_keywords
                .push(Keyword::ImmuneToSpells);
            s.play(GROWTH, json!({}));
            s.expect_stats(&warded, json!({ "attack": 4, "health": 4, "maxHealth": 4 }));
            for id in [unit_id(&s, PlayerId::P1, 1), unit_id(&s, PlayerId::P2, 2)] {
                s.expect_stats(&id, json!({ "attack": 2, "health": 2, "maxHealth": 2 }));
            }
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn fewer_units_only_enemy_units_get_3_3() {
            let mut s = drawn(
                true,
                json!([VANILLA]),
                json!([VANILLA, { "def": VANILLA, "damage": 1 }]),
            );
            s.end_turn();
            let mine = unit_id(&s, PlayerId::P1, 1);
            s.expect_stats(&mine, json!({ "attack": 4, "health": 4 }));
            let theirs = unit_id(&s, PlayerId::P2, 1);
            s.expect_stats(&theirs, json!({ "attack": 1, "health": 1 }));
            assert!(s.unit(PlayerId::P2, 2).is_none());
        }

        #[test]
        fn otherwise_only_your_units_get_3_3() {
            let mut s = drawn(true, json!([VANILLA]), json!([VANILLA]));
            s.end_turn();
            let mine = unit_id(&s, PlayerId::P1, 1);
            s.expect_stats(&mine, json!({ "attack": 7, "health": 7 }));
            let theirs = unit_id(&s, PlayerId::P2, 1);
            s.expect_stats(&theirs, json!({ "attack": 4, "health": 4 }));
        }

        #[test]
        fn r6510007_radiant_either_branch_gives_the_opponent_1_mana_next_turn() {
            for theirs in [json!([VANILLA, VANILLA]), json!([])] {
                let mut s = held(true, json!([VANILLA]), theirs);
                s.play(GROWTH, json!({}));
                assert_eq!(s.state().players.p2.mana.next_turn_mod, 1);
            }
        }

        #[test]
        fn r386_the_radiant_debuff_and_buff_read_through_param() {
            let mut fewer = held(
                true,
                json!([VANILLA]),
                json!([{ "def": VANILLA, "statsOverride": { "attack": 9, "health": 9 } }, VANILLA]),
            );
            step_param(fewer.card_mut(GROWTH), "debuff", 1);
            fewer.play(GROWTH, json!({}));
            let theirs = unit_id(&fewer, PlayerId::P2, 1);
            fewer.expect_stats(&theirs, json!({ "attack": 5, "health": 5 }));

            let mut more = held(true, json!([VANILLA]), json!([]));
            step_param(more.card_mut(GROWTH), "buff", -1);
            more.play(GROWTH, json!({}));
            let mine = unit_id(&more, PlayerId::P1, 1);
            more.expect_stats(&mine, json!({ "attack": 6, "health": 6 }));
        }
    }
}
