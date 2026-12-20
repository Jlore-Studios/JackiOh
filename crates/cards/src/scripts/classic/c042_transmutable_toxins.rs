//! C #42 Transmutable Toxins (SPEC §8.6 row 42, §6.2 Activate, §6.3 Plague Counter, §10.4 layer 5; R60,
//! R69, R384, R471, R386).
//! The Aura is §10.4's layer 5, recomputed on every read: each field unit with Plague Tokens gets an
//! entry of `param(ctx, "stats")` per token, up for its controller's Units, down for the enemy's.
//! Lowering max health kills an enemy at the state check at 0 (§4.5); an Indestructible or Immutable
//! unit takes no other card's aura, so it is never lowered (R5113000).
//! A unit dormant under a Stack pile is not on the field (R13). The hook is a pure read of instance
//! data, never asking the layers for a stat, so it cannot recurse.
//! The Activate (B3.2, R384) places one token on each of `param(ctx, "tokens")` different random units
//! on the field, either side (`placePlagueRandom`, R60: fewer units, fewer placements). Each is a
//! placement, so a C #27 Pestilent Slime's multiplier applies. It is not a play.
//! R8341001: since Stinkyscape++ Balance Changes VI the count is a uniform draw from
//! `param(ctx, "fewestTokens")` to `param(ctx, "tokens")` at each Activate, 1~2 on the base face; the
//! Radiant face places on `tokens` (2) as before and reads no `fewestTokens`, which is `tunedOn` the base.
//! No count is better than another, so Lucky does not touch it (R32).

use jackioh_engine::prelude::*;
use jackioh_engine::effects::place_plague_random;

pub const ID: &str = "classic-042";

fn aura<'a>(a: HookArgs<'a>) -> Vec<AuraEntry<'a>> {
    let per_token = param(&a, "stats");
    let mut entries = Vec::new();
    for player in PLAYER_IDS {
        for unit in active_units_of(a.state, player) {
            let tokens = unit.counters.plague.unwrap_or(0);
            if tokens <= 0 {
                continue;
            }
            let change = (if unit.controller == a.self_.controller { 1 } else { -1 }) * per_token * tokens;
            let unit_id = unit.id.clone();
            entries.push(AuraEntry {
                applies: Box::new(move |candidate: &CardInstance| candidate.id == unit_id),
                mod_: StatMod {
                    attack: Some(change),
                    max_health: Some(change),
                    ..StatMod::default()
                },
            });
        }
    }
    entries
}

/// R8341001: how many Units this Activate reaches, `fewestTokens` to `tokens` with one draw when they
/// differ.
fn tokens_rolled(ctx: &mut EffectContext<'_>) -> i32 {
    let most = param(&*ctx, "tokens");
    let fewest = param(&*ctx, "fewestTokens").min(most);
    if fewest == most { most } else { fewest + ctx.sink.rng.int(most - fewest + 1) }
}

/// `rolls`: R8341001's draw of the count, the base face's alone.
fn face(rolls: bool) -> Script {
    Script {
        aura: Some(aura_hook(aura)),
        activations: vec![ActivationDecl {
            id: "transmutable-toxins".into(),
            label: "Place a Plague Counter on each of several random Units".into(),
            uses: ActivationUses::Count(1),
            cost: None,
            targets: vec![],
            modes: vec![],
            can_activate: None,
            has: None,
            run: hook(move |ctx| {
                let count = if rolls { tokens_rolled(ctx) } else { param(&*ctx, "tokens") };
                vec![place_plague_random(json_as(json!({
                    "count": count,
                    "amount": 1,
                    "scope": { "side": "any", "rows": ["units"] },
                })))]
            }),
        }],
        ..Script::default()
    }
}

fn toxins(rolls: bool) -> CardScripts {
    let base = face(rolls);
    // "Each of {tokens}": the Radiant face draws no count, its `fewestTokens` the base face's alone.
    let radiant = face(false);

    CardScripts { base, radiant }
}

pub fn script() -> CardScripts {
    toxins(true)
}

/// R767000: before Stinkyscape++ Balance Changes VI, `tokens` Units on both faces, no draw.
pub fn script_before_balance_vi() -> CardScripts {
    toxins(false)
}

// R69, R384, R60, R386.
#[cfg(test)]
mod tests {
    use super::{script, script_before_balance_vi, ID};
    use crate::testing::*;

    const TOXINS: &str = "classic-042";
    const SLIME: &str = "classic-027";
    const FAUCI: &str = "core-091";
    const ECLIPSE: &str = "core-035";
    const STATE_OF_GAME: &str = "classic-041";
    const TIMMY: &str = "stand-in (1) 3/3 Rush, First Strike R6/6 Charge, First Strike";
    const STOCKPILE: &str = "core-005"; // Stockpile: a spare card (§2.5)

    fn tokens_on(s: &Scenario, player: PlayerId, lane: i32) -> i32 {
        s.unit(player, lane).and_then(|unit| unit.counters.plague).unwrap_or(0)
    }

    fn with_toxins(radiant_face: bool, mine: Value, theirs: Value) -> Scenario {
        scenario(json!({
            "p1": {
                "hand": [ECLIPSE, STOCKPILE],
                "backrow": [{ "def": TOXINS, "radiant": radiant_face }],
                "field": mine,
                "library": [STOCKPILE],
            },
            "p2": { "hand": [COLLATERAL, STOCKPILE], "field": theirs, "library": [STOCKPILE, STOCKPILE] },
        }))
    }

    mod c_42_transmutable_toxins {
        use super::*;

        #[test]
        fn declares_its_two_numbers_r386_tokens_2_stats_per_token_1_radiant_2_and_one_activate() {
            crate::register_all();
            assert_eq!(
                js(&crate::card_def(ID).params),
                json!([
                    { "key": "tokens", "base": 2, "radiant": 2, "better": "up", "step": 1, "min": 1 },
                    { "key": "fewestTokens", "base": 1, "radiant": 2, "better": "up", "step": 1, "min": 1, "tunedOn": "base" },
                    { "key": "stats", "base": 1, "radiant": 2, "better": "up", "step": 1, "min": 1 },
                ]),
            );
            let scripts = script();
            assert_eq!(scripts.base.activations.iter().map(|ability| js(&ability.uses)).collect::<Vec<Value>>(), vec![json!(1)]);
            assert_eq!(scripts.radiant.aura.is_some(), scripts.base.aura.is_some());
            assert_eq!(
                scripts.radiant.activations.iter().map(|ability| (ability.id.clone(), ability.label.clone(), js(&ability.uses))).collect::<Vec<_>>(),
                scripts.base.activations.iter().map(|ability| (ability.id.clone(), ability.label.clone(), js(&ability.uses))).collect::<Vec<_>>(),
            );
        }

        mod base {
            use super::*;

            #[test]
            fn aura_your_units_have_1_1_for_each_plague_counter_on_them() {
                crate::register_all();
                let mut s = with_toxins(false, json!([{ "def": VANILLA, "counters": { "plague": 2 } }, TIMMY]), json!([]));
                s.expect_stats(VANILLA, json!({ "attack": 6, "health": 6, "maxHealth": 6 }));
                s.expect_stats(TIMMY, json!({ "attack": 3, "health": 3, "maxHealth": 3 }));
            }

            #[test]
            fn aura_enemy_units_have_1_1_for_each_plague_counter_on_them() {
                crate::register_all();
                let mut s = with_toxins(false, json!([]), json!([{ "def": MENACE, "counters": { "plague": 3 } }]));
                s.expect_stats(MENACE, json!({ "attack": 6, "health": 6, "maxHealth": 6 }));
            }

            #[test]
            fn recomputed_on_every_change_a_token_placed_later_applies_at_once() {
                let mut s = scenario(json!({
                    "p1": { "hand": [ECLIPSE, ECLIPSE, STOCKPILE], "backrow": [TOXINS], "field": [FAUCI] },
                    "p2": { "hand": [STOCKPILE], "field": [FAUCI] },
                }));
                let theirs = s.unit(PlayerId::P2, 1).map(|unit| unit.id.clone());
                let mine = s.unit(PlayerId::P1, 1).map(|unit| unit.id.clone());
                let (Some(theirs), Some(mine)) = (theirs, mine) else {
                    panic!("setup");
                };
                let first = s.hand(PlayerId::P1).first().map(|card| card.id.clone()).unwrap_or_else(|| ECLIPSE.to_string());
                s.play(&first, json!({ "targets": [{ "pick": "instance", "instanceId": theirs }] }));
                assert_eq!(tokens_on(&s, PlayerId::P2, 1), 1);
                s.expect_stats(&theirs, json!({ "attack": 0, "maxHealth": 6, "health": 3 }));
                let first = s.hand(PlayerId::P1).first().map(|card| card.id.clone()).unwrap_or_else(|| ECLIPSE.to_string());
                s.play(&first, json!({ "targets": [{ "pick": "instance", "instanceId": mine }] }));
                assert_eq!(tokens_on(&s, PlayerId::P1, 1), 1);
                s.expect_stats(&mine, json!({ "attack": 2, "maxHealth": 8, "health": 5 }));
            }

            #[test]
            fn s4_5_the_1_1_lowers_max_health_an_enemy_it_brings_to_0_dies_at_the_state_check() {
                let mut s = scenario(json!({
                    "p1": { "hand": [TOXINS, STOCKPILE] },
                    "p2": {
                        "hand": [STOCKPILE],
                        "field": [{ "def": TIMMY, "counters": { "plague": 3 } }, { "def": VANILLA, "counters": { "plague": 1 } }],
                    },
                }));
                let timmy = s.card(TIMMY).id.clone();
                s.play(TOXINS, json!({ "zone": 1 }));
                s.expect_in_zone(&timmy, "graveyard");
                s.expect_stats(VANILLA, json!({ "attack": 3, "maxHealth": 3 }));
            }

            /// R5113000: an Indestructible enemy is Immutable (R4353000), so the aura never reaches it.
            #[test]
            fn r5113000_an_indestructible_enemy_takes_none_of_it_and_stands() {
                let mut s = scenario(json!({
                    "p1": { "hand": [TOXINS, STOCKPILE] },
                    "p2": { "hand": [STOCKPILE], "field": [{ "def": STATE_OF_GAME, "counters": { "plague": 3 } }] },
                }));
                let state = s.card(STATE_OF_GAME).id.clone();
                let before = s.stats(&state).max_health;
                s.play(TOXINS, json!({ "zone": 1 }));
                s.expect_in_zone(&state, "field");
                assert_eq!(s.stats(&state).max_health, before);
            }

            #[test]
            fn gone_when_it_leaves_the_stats_return() {
                crate::register_all();
                let mut s = with_toxins(false, json!([{ "def": VANILLA, "counters": { "plague": 2 } }]), json!([]));
                s.end_turn();
                let toxins = s.card(TOXINS).id.clone();
                s.play(COLLATERAL, json!({ "targets": [{ "pick": "instance", "instanceId": toxins }] }));
                s.expect_in_zone(TOXINS, "exile");
                s.expect_stats(VANILLA, json!({ "attack": 4, "health": 4, "maxHealth": 4 }));
            }

            #[test]
            fn a_unit_with_no_token_is_untouched() {
                crate::register_all();
                let mut s = with_toxins(false, json!([VANILLA]), json!([MENACE]));
                s.expect_stats(VANILLA, json!({ "attack": 4, "maxHealth": 4 }));
                s.expect_stats(MENACE, json!({ "attack": 9, "maxHealth": 9 }));
            }

            #[test]
            fn r386_an_upgrade_of_stats_per_token_makes_it_2_2_and_2_2() {
                crate::register_all();
                let mut s = with_toxins(
                    false,
                    json!([{ "def": VANILLA, "counters": { "plague": 1 } }]),
                    json!([{ "def": MENACE, "counters": { "plague": 1 } }]),
                );
                step_param(s.card_mut(TOXINS), "stats", 1);
                s.expect_stats(VANILLA, json!({ "attack": 6, "maxHealth": 6 }));
                s.expect_stats(MENACE, json!({ "attack": 7, "maxHealth": 7 }));
            }

            /// The three units' tokens after one Activate at an RNG cursor `offset` further on.
            fn placed_at(offset: u32) -> [i32; 3] {
                let mut s = with_toxins(false, json!([VANILLA, TIMMY]), json!([MENACE]));
                s.state_mut().rng_cursor += offset;
                s.activate(TOXINS, json!({}));
                [tokens_on(&s, PlayerId::P1, 1), tokens_on(&s, PlayerId::P1, 2), tokens_on(&s, PlayerId::P2, 1)]
            }

            #[test]
            fn r8341001_activate_one_token_on_each_of_1_or_2_different_random_units_both_counts_drawn() {
                crate::register_all();
                let mut reached = Vec::new();
                for offset in 0..32 {
                    let tokens = placed_at(offset);
                    assert!(tokens.iter().all(|&count| count <= 1), "{tokens:?}");
                    reached.push(tokens.iter().sum::<i32>());
                }
                assert!(reached.iter().all(|&count| count == 1 || count == 2), "{reached:?}");
                assert!(reached.contains(&1) && reached.contains(&2), "{reached:?}");
            }

            #[test]
            fn r8341001_before_balance_vi_it_was_always_two_different_random_units_either_side() {
                crate::register_all();
                crate::under_kept(ID, script_before_balance_vi(), || {
                    for offset in 0..8 {
                        let tokens = placed_at(offset);
                        assert_eq!(tokens.iter().filter(|&&count| count == 1).count(), 2);
                        assert_eq!(tokens.iter().filter(|&&count| count == 0).count(), 1);
                    }
                });
            }

            #[test]
            fn r384_once_per_turn_a_second_activate_is_refused() {
                crate::register_all();
                let mut s = with_toxins(false, json!([VANILLA, TIMMY]), json!([MENACE]));
                s.activate(TOXINS, json!({}));
                s.expect_refused(|s| {
                    s.activate(TOXINS, json!({}))
                });
            }

            #[test]
            fn r60_with_one_unit_on_the_field_it_gets_one_token_with_none_nothing() {
                crate::register_all();
                let mut one = with_toxins(false, json!([]), json!([MENACE]));
                one.activate(TOXINS, json!({}));
                assert_eq!(tokens_on(&one, PlayerId::P2, 1), 1);
                let mut none = with_toxins(false, json!([]), json!([]));
                none.activate(TOXINS, json!({}));
                assert!(!none.events().iter().map(js).any(|event| event["type"] == "counterChanged"));
            }

            #[test]
            fn e19_a_c_27_pestilent_slime_doubles_its_share() {
                crate::register_all();
                let mut s = with_toxins(false, json!([SLIME]), json!([MENACE]));
                // R8341001: both counts at least, so both units take one placement.
                step_param(s.card_mut(TOXINS), "fewestTokens", 1);
                s.activate(TOXINS, json!({}));
                assert_eq!(tokens_on(&s, PlayerId::P1, 1), 2);
                assert_eq!(tokens_on(&s, PlayerId::P2, 1), 1);
            }

            #[test]
            fn an_activate_is_not_a_play_nothing_that_answers_plays_sees_it() {
                crate::register_all();
                let mut s = with_toxins(false, json!([VANILLA]), json!([MENACE]));
                s.activate(TOXINS, json!({}));
                assert!(!s.events().iter().map(js).any(|event| event["type"] == "cardPlayed"));
            }

            #[test]
            fn r8341001_a_radiant_face_buffed_to_3_places_on_3_units_with_no_draw() {
                // A base face rolling 2~3 would leave a Unit bare at some seeds; the Radiant face draws no count.
                crate::register_all();
                let mut s = with_toxins(true, json!([VANILLA, TIMMY]), json!([MENACE]));
                step_param(s.card_mut(TOXINS), "tokens", 1);
                s.activate(TOXINS, json!({}));
                assert_eq!(
                    [tokens_on(&s, PlayerId::P1, 1), tokens_on(&s, PlayerId::P1, 2), tokens_on(&s, PlayerId::P2, 1)],
                    [1, 1, 1]
                );
            }

            #[test]
            fn r386_upgrades_of_both_counts_to_3_place_on_3_different_units() {
                crate::register_all();
                let mut s = with_toxins(false, json!([VANILLA, TIMMY]), json!([MENACE]));
                step_param(s.card_mut(TOXINS), "tokens", 1);
                step_param(s.card_mut(TOXINS), "fewestTokens", 2);
                s.activate(TOXINS, json!({}));
                assert_eq!(
                    [tokens_on(&s, PlayerId::P1, 1), tokens_on(&s, PlayerId::P1, 2), tokens_on(&s, PlayerId::P2, 1)],
                    [1, 1, 1],
                );
            }
        }

        mod radiant {
            use super::*;

            #[test]
            fn c2_2_for_each_token_on_your_units_and_2_2_on_the_enemys() {
                crate::register_all();
                let mut s = with_toxins(
                    true,
                    json!([{ "def": VANILLA, "counters": { "plague": 2 } }]),
                    json!([{ "def": MENACE, "counters": { "plague": 2 } }]),
                );
                s.expect_stats(VANILLA, json!({ "attack": 8, "health": 8, "maxHealth": 8 }));
                s.expect_stats(MENACE, json!({ "attack": 5, "health": 5, "maxHealth": 5 }));
            }

            #[test]
            fn an_enemy_it_brings_to_0_max_health_dies() {
                let mut s = scenario(json!({
                    "p1": { "hand": [card_spec(TOXINS, true), STOCKPILE] },
                    "p2": { "hand": [STOCKPILE], "field": [{ "def": VANILLA, "counters": { "plague": 2 } }] },
                }));
                let vanilla = s.card(VANILLA).id.clone();
                s.play(TOXINS, json!({ "zone": 1 }));
                s.expect_in_zone(&vanilla, "graveyard");
            }

            #[test]
            fn r384_activate_the_same_two_random_units_one_token_each() {
                crate::register_all();
                let mut s = with_toxins(true, json!([VANILLA]), json!([MENACE]));
                s.activate(TOXINS, json!({}));
                assert_eq!([tokens_on(&s, PlayerId::P1, 1), tokens_on(&s, PlayerId::P2, 1)], [1, 1]);
                s.expect_stats(VANILLA, json!({ "attack": 6, "maxHealth": 6 }));
                s.expect_stats(MENACE, json!({ "attack": 7, "maxHealth": 7 }));
            }
        }
    }
}
