//! M #7 Introspection (SPEC §8.8 row 7, R59, R62, R65, R78, R101, R386, R766).
//! A `start_of_turn` hook, run only on its controller's turn (`turn.rs`) and before the turn's draw
//! (R62), in written order; the Units' heal walks C+ #19.4 Support Loser's list, and every hit lands
//! before the state check (R59). The hook's own draw comes before the discount, so that card is cheaper
//! too, but the turn's draw is not (R62). The discount is a `costMod` (R78, R766) and never reaches an
//! X card (R65). One script for both faces, numbers read through `param` (R386).
//! Kept (R767000): `script_v0_6_6h` had no Tribute; `script_v0_5_11o` ran at end of turn.

use jackioh_engine::effects::{
    ForEachCardArgs, damage_all, draw, for_each_card, heal, set_cost_mod,
};
use jackioh_engine::prelude::*;

pub const ID: &str = "meditative-007";

fn introspect() -> Hook {
    hook(|ctx| {
        let heal_amount = param(&*ctx, "heal");
        let draws = param(&*ctx, "draw");
        let discount = param(&*ctx, "discount");
        let damage = param(&*ctx, "damage");
        vec![
            heal(json_as(json!({ "target": { "of": "selfHero" }, "amount": heal_amount }))),
            for_each_card(ForEachCardArgs {
                cards: Arc::new(|each: &mut EffectContext<'_>| {
                    cards_in_scope(each, &json_as(json!({ "side": "self" })))
                        .into_iter()
                        .map(|card| card.id)
                        .collect()
                }),
                each: Arc::new(move |instance_id: &str| {
                    heal(json_as(json!({
                        "target": { "of": "instance", "instanceId": instance_id },
                        "amount": heal_amount,
                    })))
                }),
            }),
            draw(json_as(json!({ "count": draws }))),
            for_each_card(ForEachCardArgs {
                cards: Arc::new(|each: &mut EffectContext<'_>| {
                    zone_cards(&*each.state, each.controller, OffFieldZone::Hand)
                        .iter()
                        .map(|card| card.id.clone())
                        .collect()
                }),
                each: Arc::new(move |instance_id: &str| {
                    set_cost_mod(json_as(json!({
                        "target": { "of": "instance", "instanceId": instance_id },
                        "amount": -discount,
                    })))
                }),
            }),
            damage_all(json_as(json!({ "amount": damage, "side": "enemy", "heroes": true }))),
        ]
    })
}

/// Until #9280, "Tribute 1" (R101, R366: printed, declared nowhere).
const TRIBUTE: i32 = 1;

pub fn script() -> CardScripts {
    let base = Script {
        start_of_turn: Some(introspect()),
        ..Script::default()
    };
    let radiant = base.clone();
    CardScripts { base, radiant }
}

pub fn script_before_9280() -> CardScripts {
    let base = Script {
        static_flags: Some(StaticFlags {
            tribute: Some(TRIBUTE),
            ..StaticFlags::default()
        }),
        start_of_turn: Some(introspect()),
        ..Script::default()
    };

    // The same script; the faces differ only in declared numbers.
    let radiant = base.clone();

    CardScripts { base, radiant }
}

/// R767000: no Tribute through v0.6.6h, kept for its replays.
pub fn script_v0_6_6h() -> CardScripts {
    let base = Script {
        start_of_turn: Some(introspect()),
        ..Script::default()
    };
    let radiant = base.clone();
    CardScripts { base, radiant }
}

/// R767000: the hook ran at end of turn through v0.5.11r, kept for its replays.
pub fn script_v0_5_11o() -> CardScripts {
    let base = Script {
        end_of_turn: Some(introspect()),
        ..Script::default()
    };
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const INTROSPECTION: &str = "meditative-007";
    // A plain 14/14 with no text: Midrange Menace would heal itself to full and hide the heal.
    const GENN: &str = "classic-086";
    const FODDER: &str = "core-015";
    const CHEAP: &str = "core-010";
    const DIVIDEND: &str = "core-024";

    fn mods(s: &Scenario) -> Vec<i32> {
        s.hand(P1).iter().map(|card| card.cost_mod).collect()
    }

    mod meditative_007 {
        use super::*;

        fn setup(radiant: bool) -> Scenario {
            scenario(json!({
                "p1": {
                    "health": 20,
                    "hand": [FILLER, VANILLA],
                    "field": [{ "def": GENN, "damage": 4 }],
                    "backrow": [{ "def": INTROSPECTION, "radiant": radiant, "faceUp": true, "lane": 1 }],
                    "library": [CHEAP, FILLER, FILLER],
                },
                "p2": { "hand": [FILLER], "field": [FODDER], "library": [FILLER, FILLER] },
            }))
        }

        #[test]
        fn heals_draws_discounts_the_hand_then_hits_every_enemy_at_the_start_of_your_turn() {
            crate::register_all();
            let mut s = setup(false);

            s.start_turn();

            s.expect_health(P1, 21);
            s.expect_stats(GENN, json!({ "health": 11 }));
            assert_eq!(s.hand(P1).len(), 4);
            s.expect_in_zone(FODDER, "graveyard");
            s.expect_health(P2, HERO_HEALTH - 1);
        }

        #[test]
        fn r62_it_runs_before_the_turn_s_draw_so_the_discount_does_not_reach_that_draw() {
            crate::register_all();
            let mut s = setup(false);

            s.start_turn();

            // The hand it was in and the card its own draw took cost (1) less; the turn's own draw does not.
            assert_eq!(def_ids_of(&s), vec![FILLER, VANILLA, CHEAP, FILLER]);
            assert_eq!(mods(&s), vec![-1, -1, -1, 0]);
        }

        fn def_ids_of(s: &Scenario) -> Vec<String> {
            s.hand(P1).iter().map(|card| card.def_id.clone()).collect()
        }

        /// No Tribute on either face since issue #9280; the script kept from before it needs Tribute 1 (R101) and
        /// the v0.6.6h one has none (R767000).
        #[test]
        fn issue_9280_neither_face_needs_a_tribute_and_the_kept_script_needs_tribute_1() {
            const BODY: &str = "stand-in (1) 1/1";
            for radiant in [false, true] {
                let hand = json!([card_spec(INTROSPECTION, radiant), FILLER]);
                let play_alone = || {
                    let mut s = scenario(json!({ "p1": { "hand": hand }, "p2": { "hand": [FILLER] } }));
                    s.play(INTROSPECTION, json!({ "zone": 1 }));
                    s.expect_in_zone(INTROSPECTION, "field");
                };
                play_alone();
                crate::under_kept(INTROSPECTION, script_v0_6_6h(), play_alone);
                crate::under_kept(INTROSPECTION, script_before_9280(), || {
                    let mut s = scenario(json!({ "p1": { "hand": hand }, "p2": { "hand": [FILLER] } }));
                    s.expect_refused_with(|s| s.play(INTROSPECTION, json!({ "zone": 1 })), "Tribute");
                    let mut s = scenario(json!({
                        "p1": { "hand": hand, "field": [BODY] },
                        "p2": { "hand": [FILLER] },
                    }));
                    s.play(INTROSPECTION, json!({ "zone": 1, "tributes": [BODY] }));
                    s.expect_in_zone(INTROSPECTION, "field");
                    assert!(s.unit(P1, 1).is_none(), "radiant {radiant}: the unit paid for it");
                });
            }
        }

        #[test]
        fn an_x_card_keeps_its_cost() {
            let mut s = scenario(json!({
                "p1": {
                    "health": 20,
                    "hand": [DIVIDEND, FILLER],
                    "backrow": [{ "def": INTROSPECTION, "faceUp": true, "lane": 1 }],
                    "library": [CHEAP, FILLER],
                },
                "p2": { "hand": [FILLER], "library": [FILLER, FILLER] },
            }));

            let filler = s.card(FILLER).id.clone();
            s.start_turn();
            assert_eq!(s.card(&filler).cost_mod, -1);

            // R65: an X card ignores the discount — played for 2, it costs exactly 2.
            s.state_mut().players.p1.mana.current = 4;
            s.play(DIVIDEND, json!({ "x": 2, "modes": ["mana"] }));
            s.expect_mana(P1, 2);
        }

        #[test]
        fn nothing_at_the_end_of_your_turn_nor_at_the_opponents_start_or_end_of_turn() {
            crate::register_all();
            let mut s = setup(false);

            s.end_turn(); // p1's end of turn: it fires no longer; p2's start of turn follows.
            s.expect_health(P1, 20);
            s.expect_health(P2, HERO_HEALTH);
            assert_eq!(s.hand(P1).len(), 2);
            assert_eq!(mods(&s), vec![0, 0]);
            assert!(
                !s.last_events()
                    .iter()
                    .any(|event| matches!(event, GameEvent::Damage { .. } | GameEvent::Healed { .. }))
            );
            s.end_turn(); // p2's end of turn; then p1's own start of turn, when it fires.

            s.expect_health(P1, 21);
            s.expect_health(P2, HERO_HEALTH - 1);
            assert_eq!(s.hand(P1).len(), 4);
            assert_eq!(mods(&s), vec![-1, -1, -1, 0]);
        }

        #[test]
        fn r386_numbers_read_through_param() {
            crate::register_all();
            let mut s = setup(false);
            step_param(s.card_mut(INTROSPECTION), "heal", 1);
            step_param(s.card_mut(INTROSPECTION), "draw", 1);
            step_param(s.card_mut(INTROSPECTION), "discount", 1);
            step_param(s.card_mut(INTROSPECTION), "damage", 1);

            s.start_turn();

            s.expect_health(P1, 22);
            assert_eq!(s.hand(P1).len(), 5);
            assert_eq!(mods(&s), vec![-2, -2, -2, -2, 0]);
            s.expect_health(P2, HERO_HEALTH - 2);
        }

        #[test]
        fn radiant_heals_2_discounts_2_hits_2_draws_2() {
            crate::register_all();
            let mut s = setup(true);

            s.start_turn();

            s.expect_health(P1, 22);
            s.expect_stats(GENN, json!({ "health": 12 }));
            assert_eq!(s.hand(P1).len(), 5);
            assert_eq!(mods(&s), vec![-2, -2, -2, -2, 0]);
            s.expect_in_zone(FODDER, "graveyard");
            s.expect_health(P2, HERO_HEALTH - 2);
        }

        /// R767000: the end-of-turn script of v0.5.11r and before.
        #[test]
        fn r767000_a_game_on_v0_5_11o_acts_at_the_end_of_your_turn_and_not_the_start() {
            for radiant in [false, true] {
                crate::under_kept(INTROSPECTION, script_v0_5_11o(), || {
                    let mut s = setup(radiant);
                    s.start_turn();
                    s.expect_health(P1, 20);
                    assert_eq!(s.hand(P1).len(), 3, "only the turn's own draw");

                    let mut s = setup(radiant);
                    s.end_turn();
                    s.expect_health(P1, if radiant { 22 } else { 21 });
                    s.expect_health(P2, HERO_HEALTH - if radiant { 2 } else { 1 });
                });
            }
        }
    }
}
