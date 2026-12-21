//! C #58 Common Resources (SPEC §8.6 row 58; §6.3 Steal, §3.2, §2.4, §2.2, §6.2, §10.1; R12, R58, R62, R97, R113, R153, R317, R386, R457, R549).
//! Each draw is `drawFromOpponent`, the other library's bottom card. The drawer's draw limit stops it before any card moves (R457); then the owner changes as it leaves (R12; a `stolen` event hidden per zone, R97) and §2.4's draw finishes it as the drawer's own: cast on draw (R58), hand-cap burn (R317), per-turn count (§10.1).
//! An empty enemy deck gives nothing, and no fatigue. "Draw N" is N effects (R386); a cast on draw that asks pauses the list (R113). The hooks run on their controller's turn only (R153), the start one before the turn's own draw (R62).

//! Since issue #8566 each card it draws costs `discount` (1) less once in hand (R8566001); `script_before_balance_vg_ii`
//! keeps the plain draws (R767000).

use jackioh_engine::prelude::*;
use jackioh_engine::effects::draw_from_opponent;

pub const ID: &str = "classic-058";

/// "Draw {cards} from the bottom of your opponent's deck": that many separate draws (§2.4).
fn draw_bottoms(ctx: &mut EffectContext<'_>) -> Vec<Effect> {
    let discount = param(ctx, "discount");
    (0..param(ctx, "cards"))
        .map(|_| draw_from_opponent(json_as(json!({ "end": "bottom", "discount": discount }))))
        .collect()
}

/// R767000: through issue #8566, the plain draws.
fn draw_bottoms_before_balance_vg_ii(ctx: &mut EffectContext<'_>) -> Vec<Effect> {
    (0..param(ctx, "cards")).map(|_| draw_from_opponent(json_as(json!({ "end": "bottom" })))).collect()
}

fn resources(draws: fn(&mut EffectContext<'_>) -> Vec<Effect>) -> CardScripts {
    let base = Script {
        start_of_turn: Some(hook(draws)),
        ..Script::default()
    };

    let radiant = Script {
        start_of_turn: Some(hook(draws)),
        end_of_turn: Some(hook(draws)),
        ..Script::default()
    };

    CardScripts { base, radiant }
}

pub fn script() -> CardScripts {
    resources(draw_bottoms)
}

/// R767000: through issue #8566 the drawn card kept its price.
pub fn script_before_balance_vg_ii() -> CardScripts {
    resources(draw_bottoms_before_balance_vg_ii)
}

// The opponent's view never names the card (R97). The draw limit is C #49's; the start trigger is the turn's first draw, so a limit of 1 stops the turn's own.
#[cfg(test)]
mod tests {
    use crate::testing::*;

    const RESOURCES: &str = "classic-058";
    const MACHINE: &str = "classic-049";
    const SUPER_VIRUS: &str = "core-090-1";
    const FILLER: &str = "core-010";
    const INCOME_TAX: &str = "classic-009";

    fn drawn_by(events: &[GameEvent], player: PlayerId) -> Vec<Value> {
        let player = js(&player);
        events.iter().map(js).filter(|event| event["type"] == "drawn" && event["player"] == player).collect()
    }

    fn or(opts: &Value, key: &str, fallback: Value) -> Value {
        if opts[key].is_null() { fallback } else { opts[key].clone() }
    }

    fn waiting(opts: Value) -> Scenario {
        scenario(json!({
            "p1": {
                "hand": or(&opts, "p1Hand", json!([FILLER])),
                "backrow": [{ "def": RESOURCES, "radiant": opts["radiant"] == true, "faceUp": true }],
                "library": or(&opts, "p1Library", json!([STOCKPILE, STOCKPILE])),
            },
            "p2": {
                "hand": [FILLER],
                "library": or(&opts, "p2Library", json!([VANILLA, MENACE])),
                "field": or(&opts, "p2Field", json!([])),
            },
            "active": "p2",
        }))
    }

    mod c_58_common_resources {
        use super::*;

        mod base {
            use super::*;

            #[test]
            fn r12_at_the_start_of_your_turn_you_draw_the_bottom_card_of_the_opponents_deck_and_it_becomes_yours() {
                crate::register_all();
                let mut s = waiting(json!({}));
                let bottom = s.card(MENACE).id.clone();
                s.end_turn();
                s.expect_in_zone(&bottom, "hand");
                assert_eq!(js(&s.card(&bottom).owner), "p1");
                assert!(s.hand(PlayerId::P1).iter().any(|card| card.id == bottom));
                assert_eq!(
                    def_ids(&s.pile(PlayerId::P2, "library")),
                    vec![VANILLA],
                );
                assert_eq!(
                    drawn_by(s.last_events(), PlayerId::P1).iter().map(|event| event["defId"].clone()).collect::<Vec<Value>>(),
                    vec![json!(MENACE), json!(STOCKPILE)],
                );
            }

            #[test]
            fn r8566001_the_card_it_draws_costs_1_less_on_either_face() {
                crate::register_all();
                for radiant in [false, true] {
                    let mut s = waiting(json!({ "radiant": radiant }));
                    let bottom = s.card(MENACE).id.clone();
                    s.end_turn();
                    s.expect_in_zone(&bottom, "hand");
                    assert_eq!(s.card(&bottom).cost_mod, -1, "radiant {radiant}");
                }
            }

            #[test]
            fn r767000_kept_before_balance_vg_ii_the_card_keeps_its_price() {
                crate::register_all();
                crate::under_kept(RESOURCES, super::super::super::script_before_balance_vg_ii(), || {
                    let mut s = waiting(json!({}));
                    let bottom = s.card(MENACE).id.clone();
                    s.end_turn();
                    assert_eq!(s.card(&bottom).cost_mod, 0);
                });
            }

            #[test]
            fn s2_2_r62_it_is_a_start_of_turn_trigger_of_yours_only_the_opponents_turn_draws_nothing_from_it() {
                let mut s = scenario(json!({
                    "p1": { "hand": [FILLER], "backrow": [{ "def": RESOURCES, "faceUp": true }], "library": [STOCKPILE] },
                    "p2": { "hand": [FILLER], "library": [VANILLA, MENACE] },
                }));
                s.end_turn();
                assert_eq!(js(&s.state().active), "p2");
                assert_eq!(drawn_by(s.last_events(), PlayerId::P1).len(), 0);
                assert_eq!(s.pile(PlayerId::P2, "library").len(), 1);
            }

            #[test]
            fn it_is_your_draw_it_counts_toward_your_draws_this_turn() {
                crate::register_all();
                let mut s = waiting(json!({}));
                s.end_turn();
                assert_eq!(draws_this_turn(s.state(), PlayerId::P1), 2);
            }

            #[test]
            fn r317_under_your_hand_cap_at_a_full_hand_it_burns_into_your_graveyard_yours() {
                crate::register_all();
                let full_hand: Vec<&str> = (0..10).map(|_| FILLER).collect();
                let mut s = waiting(json!({ "p1Hand": full_hand }));
                let bottom = s.card(MENACE).id.clone();
                s.end_turn();
                s.expect_in_zone(&bottom, "graveyard");
                assert_eq!(js(&s.card(&bottom).owner), "p1");
                assert!(s.pile(PlayerId::P1, "graveyard").iter().any(|card| card.id == bottom));
                assert!(s.last_events().iter().map(js).any(|event| event["type"] == "burned"));
            }

            #[test]
            fn r58_your_cast_on_draw_a_cast_on_draw_card_at_the_bottom_of_their_deck_is_cast_for_you() {
                crate::register_all();
                let mut s = waiting(json!({ "p2Library": [VANILLA, SUPER_VIRUS] }));
                s.end_turn();
                let cast = s
                    .last_events()
                    .iter()
                    .map(js)
                    .find(|event| event["type"] == "cardPlayed" && event["defId"] == SUPER_VIRUS)
                    .expect("the cast's cardPlayed event");
                assert_eq!(cast["player"], "p1");
                assert_eq!(cast["costPaid"], 0);
                assert!(
                    s.last_events()
                        .iter()
                        .map(js)
                        .any(|event| event["type"] == "damage" && event["targetId"] == "hero-p1" && event["amount"] == 1)
                );
            }

            #[test]
            fn r58_r549_s9_3_a_cast_on_draw_is_yours_either_way_no_prompt_its_repeat_draws_from_your_own_deck_and_the_turn_finishes_after_a_json_round_trip() {
                crate::register_all();
                let mut s = waiting(json!({ "p1Hand": [FILLER, VANILLA], "p2Library": [VANILLA, MENACE, HINDER] }));
                s.end_turn();
                // R682: the cast's discard is random: no prompt, the turn just finishes.
                assert_no_prompt(&s);
                let round: GameState = serde_json::from_str(&serde_json::to_string(s.state()).expect("the state serializes"))
                    .expect("the state parses back");
                assert_eq!(&round, s.state());
                // R70: the cast resolved as p1's play without asking.
                let played = s
                    .events()
                    .iter()
                    .map(js)
                    .find(|event| event["type"] == "cardPlayed" && event["defId"] == HINDER)
                    .expect("Hinder's cardPlayed event");
                assert_eq!(played["player"], "p1");
                let p1 = &s.state().players.p1;
                let survivor: Option<String> = p1
                    .hand
                    .iter()
                    .find(|card| card.def_id == FILLER || card.def_id == VANILLA)
                    .map(|card| card.def_id.clone());
                let victim = if survivor.as_deref() == Some(FILLER) { VANILLA } else { FILLER };
                assert_eq!(
                    p1.graveyard.iter().map(|card| json!([card.def_id, js(&card.owner)])).collect::<Vec<Value>>(),
                    vec![json!([victim, "p1"]), json!([HINDER, "p1"])],
                );
                // §2.4's repeat and the turn's own draw are p1's own, from p1's deck: only one card left p2's.
                assert_eq!(
                    s.state().players.p2.library.iter().map(|card| card.def_id.clone()).collect::<Vec<String>>(),
                    vec![VANILLA, MENACE],
                );
                assert_eq!(
                    p1.hand.iter().map(|card| json!(card.def_id)).collect::<Vec<Value>>(),
                    vec![json!(survivor), json!(STOCKPILE), json!(STOCKPILE)],
                );
                assert_no_prompt(&s);
            }

            #[test]
            fn s10_1_it_is_your_draw_in_your_per_turn_count_with_the_turns_own_draw_it_sets_off_c_9_income_tax() {
                let mut s = scenario(json!({
                    "p1": { "hand": [FILLER, VANILLA], "backrow": [{ "def": RESOURCES, "faceUp": true }], "library": [STOCKPILE] },
                    "p2": { "hand": [FILLER], "backrow": [{ "def": INCOME_TAX, "faceUp": false }], "library": [VANILLA, MENACE] },
                    "active": "p2",
                }));
                let taken = s.card(MENACE).id.clone();
                s.end_turn();
                assert!(s.events().iter().map(js).any(|event| event["type"] == "trapFired"));
                let pending = js(&s.state().pending);
                assert_eq!(pending["playerId"], "p1");
                assert_eq!(pending["kind"], "hand");
                s.answer(json!([{ "pick": "instance", "instanceId": taken }]));
                assert_eq!(s.hand(PlayerId::P1).iter().map(|card| card.id.clone()).collect::<Vec<String>>(), vec![taken.clone()]);
                let mut theirs = def_ids(&s.hand(PlayerId::P2));
                theirs.sort();
                let mut expected = vec![FILLER, FILLER, STOCKPILE, VANILLA];
                expected.sort();
                assert_eq!(theirs, expected);
            }

            #[test]
            fn s2_4_your_draw_limit_under_the_opponents_radiant_anti_greed_machine_it_is_your_one_draw_and_your_turns_own_draw_is_stopped() {
                crate::register_all();
                let mut s = waiting(json!({ "p2Field": [card_spec(MACHINE, true)] }));
                s.end_turn();
                assert_eq!(
                    drawn_by(s.last_events(), PlayerId::P1).iter().map(|event| event["defId"].clone()).collect::<Vec<Value>>(),
                    vec![json!(MENACE)],
                );
                assert_eq!(
                    s.last_events()
                        .iter()
                        .map(js)
                        .filter(|event| event["type"] == "drawLimited" && event["player"] == "p1")
                        .count(),
                    1,
                );
                assert_eq!(s.pile(PlayerId::P1, "library").len(), 2);
            }

            #[test]
            fn an_empty_enemy_deck_gives_nothing_and_nobody_takes_fatigue() {
                crate::register_all();
                let mut s = waiting(json!({ "p2Library": [] }));
                s.end_turn();
                assert_eq!(s.state().players.p1.fatigue_count, 0);
                assert_eq!(s.state().players.p2.fatigue_count, 0);
                assert_eq!(
                    drawn_by(s.last_events(), PlayerId::P1).iter().map(|event| event["defId"].clone()).collect::<Vec<Value>>(),
                    vec![json!(STOCKPILE)],
                );
            }

            #[test]
            fn r97_the_opponents_view_never_names_the_card_and_no_event_carries_a_deck_position() {
                crate::register_all();
                let mut s = waiting(json!({}));
                let bottom = s.card(MENACE).id.clone();
                s.end_turn();
                let theirs = s.view(PlayerId::P2);
                assert_eq!(js(&theirs.opponent.hand), json!({ "count": s.hand(PlayerId::P1).len() }));
                for event in theirs.events.iter().map(js).filter(|e| e["type"] == "drawn" || e["type"] == "stolen") {
                    assert!(!event.to_string().contains(&bottom));
                    assert!(!event.to_string().contains(MENACE));
                }
                for viewer in [PlayerId::P1, PlayerId::P2] {
                    for event in s.view(viewer).events.iter().map(js) {
                        assert!(!event["position"].is_number());
                    }
                }
                assert!(js(&s.view(PlayerId::P1).you.hand).to_string().contains(&bottom));
            }

            #[test]
            fn r386_its_count_is_the_declared_number_an_upgrades_step_draws_2_from_the_bottom_bottom_first() {
                crate::register_all();
                let mut s = waiting(json!({ "p2Library": [STOCKPILE, VANILLA, MENACE] }));
                step_param(s.card_mut(RESOURCES), "cards", 1);
                s.end_turn();
                assert_eq!(
                    drawn_by(s.last_events(), PlayerId::P1).iter().map(|event| event["defId"].clone()).collect::<Vec<Value>>(),
                    vec![json!(MENACE), json!(VANILLA), json!(STOCKPILE)],
                );
                assert_eq!(
                    def_ids(&s.pile(PlayerId::P2, "library")),
                    vec![STOCKPILE],
                );
            }
        }

        mod radiant {
            use super::*;

            #[test]
            fn draws_from_the_bottom_of_the_opponents_deck_at_the_start_of_your_turn_and_at_its_end() {
                crate::register_all();
                let mut s = waiting(json!({ "radiant": true, "p2Library": [STOCKPILE, VANILLA, MENACE] }));
                s.end_turn();
                assert_eq!(
                    drawn_by(s.last_events(), PlayerId::P1).iter().map(|event| event["defId"].clone()).collect::<Vec<Value>>(),
                    vec![json!(MENACE), json!(STOCKPILE)],
                );
                s.end_turn();
                let end_draws: Vec<Value> =
                    drawn_by(s.last_events(), PlayerId::P1).iter().map(|event| event["defId"].clone()).collect();
                assert_eq!(end_draws, vec![json!(VANILLA)]);
                assert_eq!(js(&s.card(VANILLA).owner), "p1");
            }

            #[test]
            fn r386_its_declared_count_steps_for_both_an_upgrade_draws_2_at_each_end() {
                crate::register_all();
                let mut s = waiting(json!({ "radiant": true, "p2Library": [VANILLA, VANILLA, MENACE, MENACE] }));
                step_param(s.card_mut(RESOURCES), "cards", 1);
                s.end_turn();
                assert_eq!(drawn_by(s.last_events(), PlayerId::P1).iter().filter(|event| event["defId"] == MENACE).count(), 2);
                s.end_turn();
                assert_eq!(drawn_by(s.last_events(), PlayerId::P1).iter().filter(|event| event["defId"] == VANILLA).count(), 2);
            }

            #[test]
            fn an_empty_enemy_deck_at_the_end_of_the_turn_gives_nothing_and_no_fatigue() {
                crate::register_all();
                let mut s = waiting(json!({ "radiant": true, "p2Library": [MENACE] }));
                s.end_turn();
                assert_eq!(s.pile(PlayerId::P2, "library").len(), 0);
                s.end_turn();
                // Up to p2's start of turn (its own draw from an empty deck is its fatigue, §2.4), p1's end of
                // turn drew nothing and hit nobody.
                let events: Vec<Value> = s.last_events().iter().map(js).collect();
                let p2_starts = events.iter().position(|event| event["type"] == "turnStarted");
                let before = &events[..p2_starts.unwrap_or(events.len())];
                assert!(!before.iter().any(|event| event["type"] == "drawn" || event["type"] == "fatigue"));
                assert_eq!(s.state().players.p1.fatigue_count, 0);
            }
        }
    }
}
