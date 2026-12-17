//! C #60 Pile On (SPEC §8.6 row 60; §6.2 Replacement, §6.3 Recruit, §2.3; R1, R11, R33, R80, R275, R766, R6510000, R7203031, R767000).
//! `recruitAll`: the deck top down, each permanent into its row while it has an open zone, Traps face-down (R33), no Cry (R1); Spells and unit-token cards stay (R11).
//! R7203031: since issue #7203 each Trade lowers its cost by 1 (Radiant 2) for the rest of the game, and the base face's return to the deck is gone; `script_before_7203` keeps that return, which replaced its own move to its graveyard, a full deck turning it away (R80), and Radiant dropping it (R275, R767000).

use jackioh_engine::effects::recruit_all;
use jackioh_engine::prelude::*;

pub const ID: &str = "classic-060";

const TRADE_DROP: i32 = 1;
const RADIANT_TRADE_DROP: i32 = 2;

fn pile_on(drop: Option<i32>) -> Script {
    Script {
        cry: Some(hook(|_ctx| vec![recruit_all(Default::default())])),
        cost_drop_when_traded: drop,
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: pile_on(Some(TRADE_DROP)),
        radiant: pile_on(Some(RADIANT_TRADE_DROP)),
    }
}

/// R767000, R7203031: before issue #7203 the base face went to the bottom of its deck instead of its
/// graveyard, and no Trade lowered its cost.
pub fn script_before_7203() -> CardScripts {
    let base = Script {
        replacements: vec![ReplacementDef {
            id: "pile-on".to_string(),
            on: ReplacementMoment::ToGraveyard,
            where_: Some(ReplacementWhere::SelfCard),
            when: None,
            instead: ReplacementInstead {
                to: Some(InsteadTo::BottomOfLibrary),
                ..ReplacementInstead::default()
            },
            then: None,
            by: None,
        }],
        ..pile_on(None)
    };
    CardScripts {
        base,
        radiant: pile_on(None),
    }
}

// Speciesist's Cry would destroy an enemy Unit, which a Recruit never fires (R1); a Rush Token card
// stands for a unit-token card a deck may hold (R11).
#[cfg(test)]
mod tests {
    use crate::testing::*;

    const PILE_ON: &str = "classic-060";
    const VANILLA: &str = "core-008";
    const GARY: &str = "core-004";
    const SPECIESIST: &str = "core-002";
    const BREAD: &str = "core-018";
    const ZAO_GAO: &str = "core-080";

    fn unit_row(s: &Scenario) -> Value {
        Value::Array((1..=5).map(|lane| s.unit(PlayerId::P1, lane).map(|card| json!(card.def_id)).unwrap_or(Value::Null)).collect())
    }

    fn back_row(s: &Scenario) -> Value {
        Value::Array((1..=5).map(|lane| s.backrow(PlayerId::P1, lane).map(|card| json!(card.def_id)).unwrap_or(Value::Null)).collect())
    }

    const MIXED_DECK: [&str; 8] = [STOCKPILE, VANILLA, MANA_WELL, LUNAR, SHEEPISH, GARY, BREAD, SPECIESIST];

    mod c_60_pile_on {
        use super::*;

        #[test]
        fn declares_no_tuned_numbers() {
            crate::register_all();
            assert!(crate::card_def(PILE_ON).params.is_none());
        }

        mod base {
            use super::*;

            #[test]
            fn s2_3_at_the_mana_cap_of_4_it_cannot_be_played_refused_and_legalactions_offers_no_play_of_it() {
                let mut s = scenario(json!({ "p1": { "hand": [PILE_ON, FILLER], "library": [VANILLA] }, "p2": { "hand": [FILLER] } }));
                let pile_on = s.card(PILE_ON).id.clone();
                assert!(
                    !legal_actions(s.state(), PlayerId::P1)
                        .iter()
                        .map(js)
                        .any(|action| action["type"] == "play" && action["instanceId"] == pile_on)
                );
                s.expect_refused(|s| s.play(PILE_ON, json!({})));
                s.expect_in_zone(&pile_on, "hand");
            }

            #[test]
            fn r7203031_it_costs_6_refused_at_5_and_offered_and_played_at_6() {
                let mut short = scenario(json!({ "p1": { "hand": [PILE_ON, FILLER], "library": [VANILLA], "mana": 5 }, "p2": { "hand": [FILLER] } }));
                short.expect_refused(|s| s.play(PILE_ON, json!({})));
                let mut s = scenario(json!({ "p1": { "hand": [PILE_ON, FILLER], "library": [VANILLA], "mana": 6 }, "p2": { "hand": [FILLER] } }));
                let pile_on = s.card(PILE_ON).id.clone();
                assert!(
                    legal_actions(s.state(), PlayerId::P1)
                        .iter()
                        .map(js)
                        .any(|action| action["type"] == "play" && action["instanceId"] == pile_on)
                );
                s.play(PILE_ON, json!({}));
                s.expect_mana(PlayerId::P1, 0);
            }

            #[test]
            fn recruits_every_permanent_of_the_deck_top_to_bottom_each_into_its_row_spells_stay_in_order() {
                let mut s = scenario(json!({ "p1": { "hand": [PILE_ON, FILLER], "library": MIXED_DECK, "mana": 6 }, "p2": { "hand": [FILLER] } }));
                s.play(PILE_ON, json!({}));
                assert_eq!(unit_row(&s), json!([VANILLA, GARY, SPECIESIST, null, null]));
                assert_eq!(back_row(&s), json!([MANA_WELL, SHEEPISH, BREAD, null, null]));
                assert_eq!(def_ids(&s.pile(PlayerId::P1, "library")), vec![STOCKPILE, LUNAR]);
                s.expect_in_zone(PILE_ON, "graveyard");
            }

            #[test]
            fn r1_no_recruited_cards_cry_fires_speciesist_destroys_nothing_gary_flips_no_coins() {
                let mut s = scenario(json!({
                    "p1": { "hand": [PILE_ON, FILLER], "library": [SPECIESIST, GARY], "mana": 6 },
                    "p2": { "hand": [FILLER], "field": [VANILLA] },
                }));
                s.play(PILE_ON, json!({}));
                s.expect_in_zone(VANILLA, "field");
                s.expect_stats(GARY, json!({ "attack": 1, "health": 1 }));
                assert!(!s.events().iter().map(js).any(|event| event["type"] == "destroyed" || event["type"] == "buffed"));
            }

            #[test]
            fn r33_a_recruited_trap_or_field_trap_is_set_face_down_and_never_named_in_the_opponents_view_a_field_spell_is_face_up() {
                let mut s = scenario(json!({ "p1": { "hand": [PILE_ON, FILLER], "library": [SHEEPISH, MANA_WELL, BREAD], "mana": 6 }, "p2": { "hand": [FILLER] } }));
                s.play(PILE_ON, json!({}));
                let (trap, field, field_trap) = (s.backrow(PlayerId::P1, 1), s.backrow(PlayerId::P1, 2), s.backrow(PlayerId::P1, 3));
                assert_eq!(
                    [
                        trap.as_ref().map(|card| card.def_id.as_str()),
                        field.as_ref().map(|card| card.def_id.as_str()),
                        field_trap.as_ref().map(|card| card.def_id.as_str()),
                    ],
                    [Some(SHEEPISH), Some(MANA_WELL), Some(BREAD)],
                );
                assert_ne!(trap.as_ref().and_then(|card| card.face_up), Some(true));
                assert_ne!(field_trap.as_ref().and_then(|card| card.face_up), Some(true));
                assert_eq!(field.as_ref().and_then(|card| card.face_up), Some(true));
                let theirs = s.view(PlayerId::P2);
                assert_eq!(js(&theirs.opponent.backrow[0])["faceDown"], true);
                assert_eq!(js(&theirs.opponent.backrow[2])["faceDown"], true);
                assert!(!js(&theirs).to_string().contains(SHEEPISH));
                assert!(!js(&theirs).to_string().contains(BREAD));
                assert!(js(&theirs).to_string().contains(MANA_WELL));
            }

            #[test]
            fn stops_filling_a_row_once_it_is_full_the_permanents_that_no_longer_fit_stay_in_the_deck_in_order() {
                let mut s = scenario(json!({
                    "p1": {
                        "hand": [PILE_ON, FILLER],
                        "field": [VANILLA, VANILLA, VANILLA, VANILLA],
                        "library": [GARY, LUNAR, SPECIESIST, VANILLA, MANA_WELL],
                        "mana": 6,
                    },
                    "p2": { "hand": [FILLER] },
                }));
                s.play(PILE_ON, json!({}));
                assert_eq!(unit_row(&s), json!([VANILLA, VANILLA, VANILLA, VANILLA, GARY]));
                assert_eq!(back_row(&s), json!([MANA_WELL, null, null, null, null]));
                assert_eq!(def_ids(&s.pile(PlayerId::P1, "library")), vec![LUNAR, SPECIESIST, VANILLA]);
            }

            #[test]
            fn r11_a_unit_token_card_in_the_deck_is_no_card_a_recruit_takes_it_stays() {
                let mut s = scenario(json!({ "p1": { "hand": [PILE_ON, FILLER], "library": [RUSH_TOKEN, VANILLA], "mana": 6 }, "p2": { "hand": [FILLER] } }));
                s.play(PILE_ON, json!({}));
                assert_eq!(unit_row(&s), json!([VANILLA, null, null, null, null]));
                assert_eq!(def_ids(&s.pile(PlayerId::P1, "library")), vec![RUSH_TOKEN]);
            }

            #[test]
            fn r7203031_with_an_empty_deck_it_recruits_nothing_and_goes_to_the_graveyard() {
                let mut s = scenario(json!({ "p1": { "hand": [PILE_ON, FILLER], "mana": 6 }, "p2": { "hand": [FILLER] } }));
                s.play(PILE_ON, json!({}));
                assert!(!s.events().iter().map(js).any(|event| event["type"] == "summoned"));
                assert!(s.pile(PlayerId::P1, "library").is_empty());
                s.expect_in_zone(PILE_ON, "graveyard");
            }

            #[test]
            fn no_event_carries_a_deck_position_the_summons_name_only_the_zone_each_lands_in() {
                for radiant in [false, true] {
                    let mut s = scenario(json!({
                        "p1": { "hand": [card_spec(PILE_ON, radiant), FILLER], "library": MIXED_DECK, "mana": 6 },
                        "p2": { "hand": [FILLER] },
                    }));
                    s.play(PILE_ON, json!({}));
                    assert_eq!(s.last_events().iter().map(js).filter(|event| event["type"] == "summoned").count(), 6);
                    assert_eq!(
                        s.last_events().iter().map(js).filter(|event| event.get("position").is_some()).collect::<Vec<Value>>(),
                        Vec::<Value>::new(),
                        "radiant {radiant}",
                    );
                }
            }

            #[test]
            fn counts_as_a_played_spell_and_the_recruited_cards_are_summoned_summoning_sick() {
                let mut s = scenario(json!({ "p1": { "hand": [PILE_ON, FILLER], "library": [VANILLA], "mana": 6 }, "p2": { "hand": [FILLER] } }));
                s.play(PILE_ON, json!({}));
                s.expect_events(json!(["cardPlayed", "summoned", "cardResolved"]));
                s.expect_refused(|s| s.attack(VANILLA, "hero"));
            }
        }

        mod kept_before_7203 {
            use super::*;
            use crate::scripts::classic::c060_pile_on::script_before_7203;

            #[test]
            fn r7203031_kept_its_return_is_a_replacement_after_it_resolves_it_goes_to_the_bottom_of_your_deck_never_the_graveyard() {
                crate::under_kept(PILE_ON, script_before_7203(), || {
                    let mut s = scenario(json!({ "p1": { "hand": [PILE_ON, FILLER], "library": [LUNAR, STOCKPILE], "mana": 6 }, "p2": { "hand": [FILLER] } }));
                    let pile_on = s.card(PILE_ON).id.clone();
                    s.play(&pile_on, json!({}));
                    s.expect_in_zone(&pile_on, "library");
                    assert_eq!(def_ids(&s.pile(PlayerId::P1, "library")), vec![LUNAR, STOCKPILE, PILE_ON]);
                    assert!(s.pile(PlayerId::P1, "graveyard").is_empty());
                    assert!(!s.events().iter().map(js).any(|event| event["type"] == "enteredGraveyard"));
                });
            }

            #[test]
            fn r7203031_kept_discarded_it_goes_to_the_bottom_of_your_deck_instead() {
                crate::under_kept(PILE_ON, script_before_7203(), || {
                    let mut s = scenario(json!({ "p1": { "hand": [ZAO_GAO, PILE_ON, LUNAR], "library": [STOCKPILE] }, "p2": { "hand": [FILLER] } }));
                    let pile_on = s.card(PILE_ON).id.clone();
                    s.play(ZAO_GAO, json!({}));
                    s.expect_in_zone(&pile_on, "library");
                    s.expect_in_zone(LUNAR, "graveyard");
                    assert_eq!(def_ids(&s.pile(PlayerId::P1, "library")), vec![STOCKPILE, PILE_ON]);
                });
            }

            #[test]
            fn r7203031_kept_burned_at_the_hand_cap_it_goes_to_the_bottom_of_your_deck_instead() {
                crate::under_kept(PILE_ON, script_before_7203(), || {
                    crate::register_all();
                    let nine: Vec<&str> = (0..9).map(|_| FILLER).collect();
                    let mut hand = vec![STOCKPILE];
                    hand.extend(nine);
                    let mut s = scenario(json!({ "p1": { "hand": hand, "library": [LUNAR, PILE_ON, GARY] }, "p2": { "hand": [FILLER] } }));
                    s.play(STOCKPILE, json!({}));
                    assert!(s.events().iter().map(js).any(|event| event["type"] == "burned"));
                    assert_eq!(def_ids(&s.pile(PlayerId::P1, "library")), vec![GARY, PILE_ON]);
                    assert_eq!(
                        def_ids(&s.pile(PlayerId::P1, "graveyard")),
                        vec![STOCKPILE],
                    );
                });
            }

            #[test]
            fn r7203031_kept_r80_a_full_deck_turns_it_away_so_it_reaches_the_graveyard_after_all() {
                crate::under_kept(PILE_ON, script_before_7203(), || {
                    crate::register_all();
                    let full: Vec<&str> = (0..LIBRARY_CAP).map(|_| FILLER).collect();
                    let mut s = scenario(json!({ "p1": { "hand": [PILE_ON, FILLER], "library": full, "mana": 6 }, "p2": { "hand": [FILLER] } }));
                    let pile_on = s.card(PILE_ON).id.clone();
                    s.play(&pile_on, json!({}));
                    s.expect_in_zone(&pile_on, "graveyard");
                    assert_eq!(s.pile(PlayerId::P1, "library").len(), LIBRARY_CAP as usize);
                });
            }
        }

        mod r7203031_trade {
            use super::*;

            fn traded_cost(s: &Scenario) -> i32 {
                let card = s.pile(PlayerId::P1, "library").into_iter().find(|card| card.def_id == PILE_ON).expect("traded into the deck");
                jackioh_engine::mana::effective_cost(s.state(), &card, Default::default())
            }

            fn trade_once(radiant: bool, cost_mod: i32) -> Scenario {
                let mut s = scenario(json!({
                    "p1": { "hand": [{ "def": PILE_ON, "radiant": radiant, "costMod": cost_mod }], "library": [FILLER, FILLER] },
                    "p2": { "hand": [FILLER] },
                }));
                s.trade(PILE_ON);
                s
            }

            #[test]
            fn r7203031_a_trade_lowers_its_cost_by_1_and_it_keeps_the_discount_in_the_deck() {
                assert_eq!(traded_cost(&trade_once(false, 0)), 5);
            }

            #[test]
            fn r7203031_trades_add_up_a_second_trade_lowers_it_again() {
                assert_eq!(traded_cost(&trade_once(false, -1)), 4);
            }

            #[test]
            fn r7203031_radiant_a_trade_lowers_its_cost_by_2() {
                assert_eq!(traded_cost(&trade_once(true, 0)), 4);
            }

            #[test]
            fn r7203031_the_discount_never_takes_it_below_0_nor_banks_past_it() {
                let s = trade_once(true, -5);
                assert_eq!(traded_cost(&s), 0);
                let card = s.pile(PlayerId::P1, "library").into_iter().find(|card| card.def_id == PILE_ON).expect("in the deck");
                assert_eq!(card.cost_mod, -6, "lowered only as far as 0");
            }

            #[test]
            fn r7203031_the_kept_script_s_trade_lowers_nothing() {
                crate::under_kept(PILE_ON, crate::scripts::classic::c060_pile_on::script_before_7203(), || {
                    assert_eq!(traded_cost(&trade_once(false, 0)), 6);
                });
            }
        }

        mod radiant {
            use super::*;

            #[test]
            fn recruits_every_permanent_of_the_deck_the_same_way() {
                let mut s = scenario(json!({
                    "p1": { "hand": [card_spec(PILE_ON, true), FILLER], "library": MIXED_DECK, "mana": 6 },
                    "p2": { "hand": [FILLER] },
                }));
                s.play(PILE_ON, json!({}));
                assert_eq!(unit_row(&s), json!([VANILLA, GARY, SPECIESIST, null, null]));
                assert_eq!(back_row(&s), json!([MANA_WELL, SHEEPISH, BREAD, null, null]));
                assert_eq!(def_ids(&s.pile(PlayerId::P1, "library")), vec![STOCKPILE, LUNAR]);
            }

            #[test]
            fn has_no_return_clause_after_it_resolves_it_goes_to_the_graveyard_as_any_spell_does() {
                let mut s = scenario(json!({ "p1": { "hand": [card_spec(PILE_ON, true), FILLER], "library": [VANILLA], "mana": 6 }, "p2": { "hand": [FILLER] } }));
                let pile_on = s.card(PILE_ON).id.clone();
                s.play(&pile_on, json!({}));
                s.expect_in_zone(&pile_on, "graveyard");
                assert_eq!(def_ids(&s.pile(PlayerId::P1, "library")), Vec::<String>::new());
            }

            #[test]
            fn discarded_it_goes_to_the_graveyard() {
                let mut s = scenario(json!({ "p1": { "hand": [ZAO_GAO, card_spec(PILE_ON, true), LUNAR] }, "p2": { "hand": [FILLER] } }));
                s.play(ZAO_GAO, json!({}));
                s.expect_in_zone(PILE_ON, "graveyard");
            }

            #[test]
            fn r33_a_recruited_trap_is_face_down_and_hidden_from_the_opponent() {
                let mut s = scenario(json!({
                    "p1": { "hand": [card_spec(PILE_ON, true), FILLER], "library": [SHEEPISH], "mana": 6 },
                    "p2": { "hand": [FILLER] },
                }));
                s.play(PILE_ON, json!({}));
                assert!(!js(&s.view(PlayerId::P2)).to_string().contains(SHEEPISH));
            }

            #[test]
            fn s2_3_at_the_mana_cap_of_4_it_cannot_be_played() {
                let mut s = scenario(json!({ "p1": { "hand": [card_spec(PILE_ON, true), FILLER] }, "p2": { "hand": [FILLER] } }));
                s.expect_refused(|s| s.play(PILE_ON, json!({})));
            }
        }
    }
}
