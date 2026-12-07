//! #29 GIGA Glowy Jelly Bean (SPEC §8.2, R1563000, R5700012).
//! The Radiant cell restates the scope, so it replaces the base clause (§8 Conventions). Not
//! `setRadiantRandom`: "every card" would burn rng draws and shift the cursor (§9.3); the hook reads
//! `ctx.state` and returns one `setRadiant` per card, a no-op on a Radiant one (§6.3). Permanents are
//! units and backrow, a pile's top only (R13, §3.2), by control (R12); one converts in place, no Cry
//! (§5.2, R22). Its cost needs temporary mana or Floats over MAX_MANA (§2.3). "Float reduces cost"
//! (§6.2) is the engine's `float_reduces_cost`, a hand trigger (R464, R2657002), kept until a graveyard
//! or exile (R766); the kept scripts serve older replays (R767000).

use jackioh_engine::prelude::*;

pub const ID: &str = "core-029";

/// The card itself is in `resolving` as it runs (§10.5), so it does not flag itself.
fn cards_in(ctx: &EffectContext<'_>, zones: &[OffFieldZone]) -> Vec<String> {
    zones
        .iter()
        .flat_map(|&zone| zone_cards(ctx.state, ctx.controller, zone))
        .map(|card| card.id)
        .collect()
}

/// Units (each pile's top, R13), then backrow, in lane order.
fn permanents_of(ctx: &EffectContext<'_>) -> Vec<String> {
    let backrow: Vec<String> = slots_of(ctx.controller, Row::Backrow)
        .iter()
        .filter_map(|slot| card_at(ctx.state, slot).map(|card| card.id.clone()))
        .collect();
    let mut ids: Vec<String> = active_units_of(ctx.state, ctx.controller)
        .iter()
        .map(|card| card.id.clone())
        .collect();
    ids.extend(backrow);
    ids
}

fn make_radiant(cards: &[String]) -> Vec<Effect> {
    cards
        .iter()
        .map(|id| set_radiant(json_as(json!({ "instanceId": id }))))
        .collect()
}

/// Where "Float reduces cost" works: nowhere and hand-and-deck for the kept scripts, the hand (R2657002).
#[derive(Clone, Copy)]
enum Float {
    None,
    HandAndDeck,
    Hand,
}

fn giga(float: Float, radiant_zones: &'static [OffFieldZone]) -> CardScripts {
    let hand_triggers = match float {
        Float::None => vec![],
        Float::HandAndDeck | Float::Hand => vec![float_reduces_cost("giga-float-hand")],
    };
    let deck_triggers = match float {
        Float::HandAndDeck => vec![float_reduces_cost("giga-float-deck")],
        Float::None | Float::Hand => vec![],
    };
    let base = Script {
        cry: Some(hook(|ctx| make_radiant(&cards_in(ctx, &[OffFieldZone::Hand])))),
        hand_triggers: hand_triggers.clone(),
        deck_triggers: deck_triggers.clone(),
        ..Script::default()
    };

    let radiant = Script {
        cry: Some(hook(move |ctx| {
            let mut cards = cards_in(ctx, radiant_zones);
            cards.extend(permanents_of(ctx));
            make_radiant(&cards)
        })),
        hand_triggers,
        deck_triggers,
        ..Script::default()
    };

    CardScripts { base, radiant }
}

pub fn script() -> CardScripts {
    giga(
        Float::Hand,
        &[OffFieldZone::Hand, OffFieldZone::Library, OffFieldZone::Graveyard, OffFieldZone::Exile],
    )
}

/// R767000: the face before R1563000, with no Float discount.
pub fn script_v0_4_0f() -> CardScripts {
    giga(Float::None, &[OffFieldZone::Hand])
}

/// R767000: the deck trigger too, before R2657002; `KEPT_SCRIPTS` folds those replays under it.
pub fn script_v0_5_9f() -> CardScripts {
    giga(Float::HandAndDeck, &[OffFieldZone::Hand])
}

pub fn script_before_5700() -> CardScripts {
    giga(Float::Hand, &[OffFieldZone::Hand])
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::*;

    use crate::scenario;

    const P1: PlayerId = PlayerId::P1;
    const P2: PlayerId = PlayerId::P2;

    const SHREDDER: &str = "stand-in (3) 6/8 R12/16";

    fn permanents_of(state: &GameState) -> Vec<CardInstance> {
        let side = &state.players.p1;
        let mut cards: Vec<CardInstance> = side.units.iter().flatten().filter_map(|pile| pile.first().cloned()).collect();
        cards.extend(side.backrow.iter().flatten().cloned());
        cards
    }

    fn giga(mana: i32, radiant: bool) -> Scenario {
        scenario(json!({
            "p1": {
                "hand": [{ "def": "core-029", "radiant": radiant }, "core-005", "core-016", "core-010"],
                "field": [{ "def": SHREDDER, "damage": 2 }, "core-025"],
                "backrow": ["core-006"],
                "library": ["core-043"],
                "graveyard": ["core-016"],
                "exile": ["core-010"],
                "mana": mana,
            },
            "p2": { "hand": ["core-005"], "field": ["core-025"], "library": ["core-010"], "graveyard": ["core-016"] },
        }))
    }

    fn other_hand_ids(state: &GameState) -> Vec<String> {
        state
            .players
            .p1
            .hand
            .iter()
            .filter(|card| card.def_id != "core-029")
            .map(|card| card.id.clone())
            .collect()
    }

    mod n29_giga_glowy_jelly_bean_base {
        use super::*;

        #[test]
        fn costs_6_so_a_mana_refresh_alone_can_never_cast_it_max_mana_is_4() {
            crate::register_all();
            assert_eq!(MAX_MANA, 4);
            let mut s = giga(4, false);

            s.expect_refused_with(|s| s.play("core-029", json!({})), "6");
            assert!(!s.state().players.p1.hand.iter().any(|card| card.radiant));
            assert_eq!(s.state().players.p1.turn_log.cards_played, 0);
        }

        #[test]
        fn is_castable_at_6_once_mana_gains_take_current_above_max_s2_3() {
            crate::register_all();
            let mut s = giga(6, false);

            s.play("core-029", json!({}));

            s.expect_in_zone("core-029", "graveyard").expect_mana(P1, 0);
            assert_eq!(s.state().players.p1.turn_log.cards_played, 1);
        }

        #[test]
        fn flags_every_card_in_your_hand_and_nothing_in_any_other_zone() {
            crate::register_all();
            let mut s = giga(6, false);
            let hand_ids = other_hand_ids(s.state());
            let permanent_ids: Vec<String> = permanents_of(s.state()).into_iter().map(|card| card.id).collect();

            s.play("core-029", json!({}));

            let mut held: Vec<String> = s.state().players.p1.hand.iter().map(|card| card.id.clone()).collect();
            held.sort();
            let mut wanted = hand_ids.clone();
            wanted.sort();
            assert_eq!(held, wanted);
            for id in &hand_ids {
                assert!(s.card(id).radiant);
            }
            for id in &permanent_ids {
                assert!(!s.card(id).radiant);
            }
            let side = &s.state().players.p1;
            for card in side.library.iter().chain(&side.graveyard).chain(&side.exile) {
                assert!(!card.radiant);
            }
            for card in &s.state().players.p2.hand {
                assert!(!card.radiant);
            }
        }

        #[test]
        fn s10_5_never_flags_itself_the_card_is_in_the_resolving_zone_while_its_script_runs() {
            crate::register_all();
            let mut s = giga(6, false);
            let self_id = s
                .state()
                .players
                .p1
                .hand
                .iter()
                .find(|card| card.def_id == "core-029")
                .map(|card| card.id.clone())
                .unwrap_or_default();

            s.play("core-029", json!({}));

            assert!(!s.card(&self_id).radiant);
        }
    }

    mod n29_giga_glowy_jelly_bean_radiant {
        use super::*;

        fn yours(state: &GameState) -> Vec<String> {
            let side = &state.players.p1;
            let piles = side.library.iter().chain(&side.graveyard).chain(&side.exile);
            let mut ids = other_hand_ids(state);
            ids.extend(piles.map(|card| card.id.clone()));
            ids.extend(permanents_of(state).into_iter().map(|card| card.id));
            ids
        }

        #[test]
        fn r5700012_flags_your_hand_deck_graveyard_exile_and_all_your_permanents() {
            crate::register_all();
            let mut s = giga(6, true);
            let ids = yours(s.state());
            assert_eq!(ids.len(), 9); // 3 in hand, 1 each in deck, graveyard and exile, 3 permanents

            s.play("core-029", json!({}));

            for id in &ids {
                assert!(s.card(id).radiant, "{id}");
            }
            // R12: nothing of p2's converts.
            let p2 = &s.state().players.p2;
            for card in p2.hand.iter().chain(&p2.library).chain(&p2.graveyard) {
                assert!(!card.radiant);
            }
            assert_eq!(s.unit(P2, 1).map(|card| card.radiant), Some(false));
        }

        #[test]
        fn r5700012_r767000_before_5700_it_flagged_your_hand_and_permanents_alone() {
            crate::under_kept("core-029", super::super::script_before_5700(), || {
                let mut s = giga(6, true);
                let hand_ids = other_hand_ids(s.state());
                let permanent_ids: Vec<String> = permanents_of(s.state()).into_iter().map(|card| card.id).collect();
                s.play("core-029", json!({}));
                for id in hand_ids.iter().chain(permanent_ids.iter()) {
                    assert!(s.card(id).radiant);
                }
                let side = &s.state().players.p1;
                let piles = side.library.iter().chain(&side.graveyard).chain(&side.exile);
                for card in piles.filter(|card| card.def_id != "core-029") {
                    assert!(!card.radiant, "{}", card.def_id);
                }
            });
        }

        #[test]
        fn r22_a_permanent_swaps_its_base_stats_in_place_keeping_the_damage_it_has_taken() {
            crate::register_all();
            let mut s = giga(6, true);
            let unit_id = s.unit(P1, 1).map(|card| card.id.clone()).unwrap_or_default();
            s.expect_stats(&unit_id, json!({ "attack": 6, "maxHealth": 8, "health": 6 }));

            s.play("core-029", json!({}));

            // The 2 damage stays, and no Cry re-fires: a flag is not an entry to the field.
            s.expect_stats(&unit_id, json!({ "attack": 12, "maxHealth": 16, "health": 14 }));
            assert_eq!(
                s.last_events()
                    .iter()
                    .filter(|event| matches!(event, GameEvent::Summoned { .. }))
                    .count(),
                0
            );
        }

        #[test]
        fn r13_leaves_a_card_under_a_stack_pile_alone_it_is_not_on_the_field() {
            crate::register_all();
            let mut s = giga(6, true);
            assert!(s.state().players.p1.units[0].is_some());
            let Some(dormant_id) = s.state().players.p1.units[0]
                .as_ref()
                .map(|pile| pile.first().map(|card| card.id.clone()).unwrap_or_default())
            else {
                return;
            };
            let top = new_instance(
                s.state_mut(),
                "core-025",
                P1,
                Zone::Field {
                    player: P1,
                    row: Row::Units,
                    lane: 1,
                },
            );
            if let Some(pile) = s.state_mut().players.p1.units[0].as_mut() {
                pile.insert(0, top.clone());
            }

            s.play("core-029", json!({}));

            assert!(s.card(&top.id).radiant);
            assert!(!s.card(&dormant_id).radiant);
        }
    }

    mod n29_giga_glowy_jelly_bean_float {
        use super::*;

        fn price_of(s: &Scenario, id: &str) -> i32 {
            jackioh_engine::mana::effective_cost(s.state(), s.card(id), jackioh_engine::mana::CostOptions::default())
        }

        /// p1 holds one GIGA and has one in the deck, with `mana` left to Float.
        fn floating(mana: i32, radiant: bool) -> (Scenario, String, String) {
            let s = scenario(json!({
                "p1": {
                    "hand": [{ "def": "core-029", "radiant": radiant }, "core-005"],
                    "library": [{ "def": "core-029", "radiant": radiant }, "core-005", "core-005"],
                    "mana": mana,
                },
                "p2": { "hand": ["core-005"], "library": ["core-005", "core-005"] },
            }));
            let hand = s.hand(P1).into_iter().find(|card| card.def_id == "core-029").map(|card| card.id).unwrap_or_default();
            let deck = s.pile(P1, "library").into_iter().find(|card| card.def_id == "core-029").map(|card| card.id).unwrap_or_default();
            (s, hand, deck)
        }

        #[test]
        fn r1563000_r2657002_a_float_lowers_its_cost_in_hand_never_in_the_deck() {
            for radiant in [false, true] {
                let (mut s, hand, deck) = floating(3, radiant);
                s.end_turn();
                assert_eq!(s.card(hand.as_str()).cost_mod, -3, "radiant {radiant}");
                assert_eq!(s.card(deck.as_str()).cost_mod, 0, "radiant {radiant}");
                assert_eq!(price_of(&s, &hand), 3, "radiant {radiant}");
            }
        }

        #[test]
        fn r1563000_no_float_and_the_opponents_float_lower_nothing() {
            let (mut s, hand, _) = floating(0, false);
            s.end_turn();
            assert_eq!(s.card(hand.as_str()).cost_mod, 0);
            // p2's Float, not p1's.
            s.state_mut().players.p2.mana.current = 4;
            s.end_turn();
            assert_eq!(s.card(hand.as_str()).cost_mod, 0);
        }

        /// R767000, R2657002: on either face.
        #[test]
        fn r767000_r2657002_under_v0_5_9f_a_float_lowers_its_cost_in_the_deck_too() {
            crate::under_kept("core-029", super::super::script_v0_5_9f(), || {
                for radiant in [false, true] {
                    let (mut s, hand, deck) = floating(3, radiant);
                    s.end_turn();
                    assert_eq!(s.card(hand.as_str()).cost_mod, -3, "radiant {radiant}");
                    assert_eq!(s.card(deck.as_str()).cost_mod, -3, "radiant {radiant}");
                }
            });
        }

        /// R767000, R1563000: on its Radiant face the permanents convert too.
        #[test]
        fn r767000_r1563000_under_v0_4_0f_a_float_lowers_nothing_and_it_still_makes_cards_radiant() {
            crate::under_kept("core-029", super::super::script_v0_4_0f(), || {
                for radiant in [false, true] {
                    let (mut s, hand, _) = floating(3, radiant);
                    s.end_turn();
                    assert_eq!(s.card(hand.as_str()).cost_mod, 0, "radiant {radiant}");

                    let mut s = giga(6, radiant);
                    let hand_ids = other_hand_ids(s.state());
                    let permanents: Vec<String> =
                        permanents_of(s.state()).into_iter().map(|card| card.id).collect();
                    s.play("core-029", json!({}));
                    assert!(hand_ids.iter().all(|id| s.card(id).radiant), "radiant {radiant}");
                    assert!(permanents.iter().all(|id| s.card(id).radiant == radiant), "radiant {radiant}");
                }
            });
        }
    }
}
