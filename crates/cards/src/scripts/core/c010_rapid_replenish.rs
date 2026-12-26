//! #10 Rapid Replenish (SPEC §8.1, R767000).
//! An unmet Combo draws nothing, the spell still played (§8, R40, R70). §6.2's Combo counts cards played
//! EARLIER, but §10.5 step 4 counts this spell, and a card step 5's Combo draw casts (R70) counts too, so
//! it reads `played_earlier`, as R195's glow does from the hand.
//! Its tests also cite R386.

use jackioh_engine::effects::draw;
use jackioh_engine::prelude::*;

pub const ID: &str = "core-010";

/// Both faces: `combo` (less being better) and `draw` are declared (R386).
fn rapid_replenish() -> Script {
    Script {
        cry: Some(hook(|ctx| {
            let combo = param(&*ctx, "combo");
            let count = param(&*ctx, "draw");
            // The plays before this one, at play time: not this spell, and not a card its step 5 cast.
            let earlier = played_earlier(ctx.state, ctx.controller, ctx.live_self());
            if earlier >= combo {
                vec![draw(json_as(json!({ "count": count })))]
            } else {
                vec![]
            }
        })),
        // R195: hand only (a Spell never sits on the field), where `played_earlier` is every play.
        condition_met: Some(condition_hook(|ctx: ConditionContext<'_>| {
            ctx.zone == ConditionZone::Hand
                && played_earlier(ctx.state, ctx.controller, ctx.self_) >= param(&ctx, "combo")
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    let base = rapid_replenish();
    let radiant = base.clone();
    CardScripts { base, radiant }
}

// "3 prior plays" and "4" are `turnLog.cardsPlayed` 4 and 5, this spell counted; only the last case's
// Hinder casts on draw. R195's glow is in condition_active.rs (README §5).
#[cfg(test)]
mod tests {
    use crate::testing::*;

    const LIBRARY: [&str; 8] = [
        "core-020", "core-020", "core-020", "core-011", "core-011", "core-011", "core-016", "core-016",
    ];

    /// Several copies share a def id.
    fn in_hand(s: &Scenario, def_id: &str) -> CardInstance {
        match s.hand(PlayerId::P1).into_iter().find(|card| card.def_id == def_id) {
            Some(card) => card,
            None => panic!("p1 holds no {def_id}"),
        }
    }

    mod n10_rapid_replenish_s8_1_row_10 {
        use super::*;

        #[test]
        fn r40_three_prior_plays_draw_nothing_and_the_spell_still_counts_as_played_r70() {
            let mut s = scenario(json!({
                "seed": "core-010-boundary",
                "p1": {
                    "hand": ["core-011", "core-011", "core-011", "core-010", "core-010"],
                    "mana": 10,
                    "library": LIBRARY
                },
                "p2": { "field": ["core-020"] }
            }));

            s.play("core-011", json!({}));
            s.play("core-011", json!({}));
            s.play("core-011", json!({}));
            let library = s.pile(PlayerId::P1, "library").len();
            let first = in_hand(&s, "core-010");

            s.play(&first, json!({}));

            assert_eq!(s.pile(PlayerId::P1, "library").len(), library);
            assert_eq!(s.hand(PlayerId::P1).len(), 1);
            s.expect_in_zone(&first, "graveyard");

            // R40/R70: because that copy counted, the next one finds four cards played earlier.
            s.play("core-010", json!({}));
            assert_eq!(s.hand(PlayerId::P1).len(), 3);
            assert_eq!(s.pile(PlayerId::P1, "library").len(), library - 3);
        }

        #[test]
        fn four_prior_plays_draw_3() {
            let mut s = scenario(json!({
                "seed": "core-010-combo",
                "p1": {
                    "hand": ["core-011", "core-011", "core-011", "core-011", "core-010"],
                    "mana": 10,
                    "library": LIBRARY
                },
                "p2": { "field": ["core-020"] }
            }));

            s.play("core-011", json!({}));
            s.play("core-011", json!({}));
            s.play("core-011", json!({}));
            s.play("core-011", json!({}));
            let library = s.pile(PlayerId::P1, "library").len();
            let spell = in_hand(&s, "core-010");

            s.play(&spell, json!({}));

            assert_eq!(s.hand(PlayerId::P1).len(), 3);
            assert_eq!(s.pile(PlayerId::P1, "library").len(), library - 3);
            s.expect_in_zone(&spell, "graveyard");
            // Three separate draws (§2.4).
            assert_eq!(
                s.last_events()
                    .iter()
                    .filter(|event| event.event_type() == GameEventType::Drawn)
                    .count(),
                3
            );
        }

        #[test]
        fn radiant_draws_6_at_combo_4() {
            let mut s = scenario(json!({
                "seed": "core-010-radiant",
                // TG #50 makes it Radiant in hand, Buffing nothing as #26 does since #6510; it is one of the plays.
                "p1": {
                    "hand": ["traininggrounds-050", "core-011", "core-011", "core-011", "core-010"],
                    "mana": 10,
                    "library": LIBRARY
                },
                "p2": { "field": ["core-020"] }
            }));
            let spell = in_hand(&s, "core-010");

            s.play("traininggrounds-050", json!({ "targets": [{ "pick": "instance", "instanceId": spell.id }] }));
            s.play("core-011", json!({}));
            s.play("core-011", json!({}));
            s.play("core-011", json!({}));
            let library = s.pile(PlayerId::P1, "library").len();

            s.play(&spell, json!({}));

            assert_eq!(s.hand(PlayerId::P1).len(), 6);
            assert_eq!(s.pile(PlayerId::P1, "library").len(), library - 6);
            s.expect_in_zone(&spell, "graveyard");
        }

        #[test]
        fn the_play_is_legal_at_0_mana_with_no_prior_plays_and_draws_nothing() {
            let mut s = scenario(json!({
                "seed": "core-010-always-playable",
                "p1": { "hand": ["core-010", "core-011"], "mana": 0, "library": LIBRARY },
                "p2": { "field": ["core-020"] }
            }));
            let library = s.pile(PlayerId::P1, "library").len();

            s.play("core-010", json!({}));

            assert_eq!(s.pile(PlayerId::P1, "library").len(), library);
            assert_eq!(s.hand(PlayerId::P1).len(), 1);
            s.expect_in_zone("core-010", "graveyard");
        }

        #[test]
        fn r386_an_upgrade_meets_combo_3_and_a_degrade_needs_combo_5() {
            for (upgrade, combo, drawn) in [(true, 3, 3), (false, 5, 0)] {
                let mut s = scenario(json!({
                    "seed": "core-010-tuned",
                    "p1": {
                        "hand": ["core-011", "core-011", "core-011", "core-011", "core-010"],
                        "mana": 10,
                        "library": LIBRARY
                    },
                    "p2": { "field": ["core-020"] }
                }));
                let moved = if upgrade {
                    crate::upgrade_number(&mut s, "core-010", "combo")
                } else {
                    crate::degrade_number(&mut s, "core-010", "combo")
                };
                assert_eq!(moved, combo);
                // Three plays meet an upgraded Combo 3; four do not meet a degraded Combo 5.
                let plays = if upgrade { 3 } else { 4 };
                for _ in 0..plays {
                    s.play("core-011", json!({}));
                }
                let library = s.pile(PlayerId::P1, "library").len();
                s.play("core-010", json!({}));
                assert_eq!(library - s.pile(PlayerId::P1, "library").len(), drawn);
            }
        }

        #[test]
        fn r386_an_upgrade_draws_4_and_a_degrade_2() {
            for (upgrade, count) in [(true, 4), (false, 2)] {
                let mut s = scenario(json!({
                    "seed": "core-010-tuned",
                    "p1": {
                        "hand": ["core-011", "core-011", "core-011", "core-011", "core-010"],
                        "mana": 10,
                        "library": LIBRARY
                    },
                    "p2": { "field": ["core-020"] }
                }));
                let moved = if upgrade {
                    crate::upgrade_number(&mut s, "core-010", "draw")
                } else {
                    crate::degrade_number(&mut s, "core-010", "draw")
                };
                assert_eq!(moved, count);
                for _ in 0..4 {
                    s.play("core-011", json!({}));
                }
                let library = s.pile(PlayerId::P1, "library").len();
                s.play("core-010", json!({}));
                assert_eq!(library - s.pile(PlayerId::P1, "library").len(), count as usize);
            }
        }
    }

    mod s6_2_combo_x_n10_counts_the_cards_played_earlier_at_play_time {
        use super::*;

        #[test]
        fn a_card_cast_during_rapid_replenish_s_own_resolution_fullsend_s_combo_draw_is_not_one_played_earlier_r40_r70()
         {
            crate::register_all();
            let vanilla = "core-008";
            let hinder = "core-021";
            let mut g = scenario(json!({
                "seed": "edge-r8-cbc-rapid",
                "p1": {
                    "hand": ["core-078", vanilla, vanilla, "core-010"],
                    "library": [vanilla, hinder, vanilla, vanilla, vanilla, vanilla, vanilla, vanilla, vanilla, vanilla]
                },
                "p2": { "hand": [vanilla], "library": [vanilla, vanilla] }
            }));
            g.play("core-078", json!({}));
            for zone in [1, 2] {
                let in_hand_vanilla = match g.hand(PlayerId::P1).into_iter().find(|card| card.def_id == vanilla) {
                    Some(card) => card,
                    None => panic!("p1 holds no {vanilla}"),
                };
                g.play(&in_hand_vanilla, json!({ "zone": zone }));
            }
            let before = g.pile(PlayerId::P1, "library").len();
            // Three cards were played before it; its Combo 4 needs four.
            g.play("core-010", json!({}));
            let drawn_by_self = before - g.pile(PlayerId::P1, "library").len();
            // /fullsend's Combo draw casts the Hinder (R70) and draws again: at most 3 leave. The Hinder was cast
            // after Rapid Replenish was played, so its "draw 3" never fires.
            assert!(drawn_by_self <= 3);
        }
    }
}
